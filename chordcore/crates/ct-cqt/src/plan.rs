//! Loader for the LV-Chordia hybrid-CQT plan tables.
//!
//! A plan is two files:
//!
//! * `plan-NN.json` — branch descriptors and byte offsets into the payload,
//! * `plan-NN.bin`  — the raw little-endian CSR payload.
//!
//! Each branch is one decimation stage of the librosa hybrid CQT: an FFT at
//! `n_fft`, optionally Hann-windowed, followed by a sparse complex matmul that
//! maps FFT bins onto `rows` CQT bins starting at `start_bin`.
//!
//! The tables are algorithmic DSP coefficients generated from librosa 0.11.0
//! (ISC), not fixture data, which is why porting them is cheaper and more
//! faithful than reimplementing the CQT construction.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Errors produced while loading plan tables.
#[derive(Debug)]
pub enum PlanError {
    Io { path: PathBuf, source: std::io::Error },
    Json { path: PathBuf, source: serde_json::Error },
    Format(String),
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlanError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            PlanError::Json { path, source } => write!(f, "{}: {source}", path.display()),
            PlanError::Format(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for PlanError {}

type Result<T> = std::result::Result<T, PlanError>;

/// The `manifest.json` index shipped beside the plan files.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    #[serde(rename = "tuningEdges")]
    pub tuning_edges: Vec<f64>,
    pub entries: Vec<ManifestEntry>,
    #[serde(rename = "totalDataBytes")]
    pub total_data_bytes: u64,
    #[serde(rename = "totalMetadataBytes")]
    pub total_metadata_bytes: u64,
}

/// One entry of [`Manifest::entries`].
#[derive(Debug, Clone, Deserialize)]
pub struct ManifestEntry {
    pub index: u32,
    pub tuning: f64,
    pub file: String,
    #[serde(rename = "metadataBytes")]
    pub metadata_bytes: u64,
    #[serde(rename = "dataBytes")]
    pub data_bytes: u64,
    #[serde(rename = "fullBins")]
    pub full_bins: u32,
    #[serde(rename = "pseudoBins")]
    pub pseudo_bins: u32,
    pub sha256: String,
    #[serde(rename = "metadataSha256")]
    pub metadata_sha256: String,
}

/// A `plan-NN.json` document.
#[derive(Debug, Clone, Deserialize)]
pub struct PlanMeta {
    pub schema: u32,
    pub tuning: f64,
    #[serde(rename = "binIndex")]
    pub bin_index: u32,
    #[serde(rename = "sampleRate")]
    pub sample_rate: u32,
    pub hop: u32,
    pub bins: u32,
    #[serde(rename = "fullBins")]
    pub full_bins: u32,
    #[serde(rename = "pseudoBins")]
    pub pseudo_bins: u32,
    #[serde(rename = "earlyDownsamples")]
    pub early_downsamples: u32,
    pub branches: Vec<BranchMeta>,
    #[serde(rename = "dataFile")]
    pub data_file: String,
    #[serde(rename = "dataBytes")]
    pub data_bytes: u64,
    #[serde(rename = "dataSha256")]
    pub data_sha256: String,
}

/// Where one array lives inside the payload file.
#[derive(Debug, Clone, Deserialize)]
pub struct ArrayMeta {
    pub offset: usize,
    pub length: usize,
    pub dtype: String,
}

/// Branch description as written in the plan JSON.
#[derive(Debug, Clone, Deserialize)]
pub struct BranchMeta {
    #[serde(rename = "n_fft")]
    pub n_fft: usize,
    pub hop: usize,
    pub window: String,
    pub phase: bool,
    pub stage: usize,
    #[serde(rename = "startBin")]
    pub start_bin: usize,
    pub rows: usize,
    pub indices: ArrayMeta,
    pub indptr: ArrayMeta,
    pub real: ArrayMeta,
    pub imag: ArrayMeta,
    pub denominator: ArrayMeta,
}

/// How a branch window is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    /// No window: the samples are used as-is.
    None,
    /// Periodic Hann window.
    Hann,
}

/// A fully hydrated plan: metadata plus typed CSR arrays.
#[derive(Debug, Clone)]
pub struct Plan {
    pub bin_index: u32,
    pub tuning: f64,
    pub sample_rate: u32,
    pub hop: u32,
    pub bins: usize,
    pub branches: Vec<Branch>,
}

/// One decimation stage with its CSR kernel.
#[derive(Debug, Clone)]
pub struct Branch {
    pub n_fft: usize,
    pub hop: usize,
    pub window: WindowKind,
    pub phase: bool,
    pub stage: usize,
    pub start_bin: usize,
    pub rows: usize,
    /// FFT bin index per non-zero, length `nnz`.
    pub indices: Vec<u16>,
    /// Row boundaries into `indices`/`real`/`imag`, length `rows + 1`.
    pub indptr: Vec<u32>,
    /// Real coefficients, length `nnz`.
    pub real: Vec<f32>,
    /// Imaginary coefficients, length `nnz`.
    pub imag: Vec<f32>,
    /// Per-row divisor, length `rows`.
    pub denominator: Vec<f64>,
}

impl Plan {
    /// Number of decimation stages the plan needs, i.e. the highest `stage`.
    pub fn last_stage(&self) -> usize {
        self.branches.iter().map(|b| b.stage).max().unwrap_or(0)
    }
}

/// Reads plan files from a directory.
pub struct PlanStore {
    dir: PathBuf,
    manifest: Manifest,
}

impl PlanStore {
    /// Open the directory that holds `manifest.json` and the plan files.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        let path = dir.join("manifest.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|source| PlanError::Io { path: path.clone(), source })?;
        let manifest: Manifest = serde_json::from_str(&text)
            .map_err(|source| PlanError::Json { path, source })?;

        if manifest.schema != 1 {
            return Err(PlanError::Format(format!(
                "unsupported manifest schema {}",
                manifest.schema
            )));
        }
        if manifest.entries.len() != 100 {
            return Err(PlanError::Format(format!(
                "expected 100 plan entries, found {}",
                manifest.entries.len()
            )));
        }
        if manifest.tuning_edges.len() != 101 {
            return Err(PlanError::Format(format!(
                "expected 101 tuning edges, found {}",
                manifest.tuning_edges.len()
            )));
        }

        Ok(Self { dir, manifest })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Load the plan selected by a tuning bin, as `tuning.js` does.
    pub fn load_by_bin(&self, bin_index: usize) -> Result<Plan> {
        let entry = self
            .manifest
            .entries
            .get(bin_index)
            .ok_or_else(|| PlanError::Format(format!("tuning bin {bin_index} out of range")))?;
        self.load_entry(entry)
    }

    /// Load every plan. Used by tests and by integrity checks.
    pub fn load_all(&self) -> Result<Vec<Plan>> {
        self.manifest.entries.iter().map(|e| self.load_entry(e)).collect()
    }

    fn load_entry(&self, entry: &ManifestEntry) -> Result<Plan> {
        let meta_path = self.dir.join(&entry.file);
        let meta_text = std::fs::read_to_string(&meta_path)
            .map_err(|source| PlanError::Io { path: meta_path.clone(), source })?;
        let meta: PlanMeta = serde_json::from_str(&meta_text)
            .map_err(|source| PlanError::Json { path: meta_path, source })?;

        let data_path = self.dir.join(&meta.data_file);
        let bytes = std::fs::read(&data_path)
            .map_err(|source| PlanError::Io { path: data_path.clone(), source })?;

        if bytes.len() as u64 != meta.data_bytes {
            return Err(PlanError::Format(format!(
                "{}: expected {} payload bytes, found {}",
                data_path.display(),
                meta.data_bytes,
                bytes.len()
            )));
        }
        if meta.sample_rate != crate::SAMPLE_RATE || meta.hop as usize != crate::HOP {
            return Err(PlanError::Format(format!(
                "{}: plan grid is {}/{} but the frontend requires {}/{}",
                data_path.display(),
                meta.sample_rate,
                meta.hop,
                crate::SAMPLE_RATE,
                crate::HOP
            )));
        }

        let mut branches = Vec::with_capacity(meta.branches.len());
        for (i, bm) in meta.branches.iter().enumerate() {
            branches.push(hydrate_branch(&bytes, bm, i)?);
        }

        Ok(Plan {
            bin_index: meta.bin_index,
            tuning: meta.tuning,
            sample_rate: meta.sample_rate,
            hop: meta.hop,
            bins: meta.bins as usize,
            branches,
        })
    }
}

fn hydrate_branch(bytes: &[u8], meta: &BranchMeta, position: usize) -> Result<Branch> {
    let window = match meta.window.as_str() {
        "hann" => WindowKind::Hann,
        "ones" => WindowKind::None,
        other => {
            return Err(PlanError::Format(format!(
                "branch {position}: unsupported window {other:?}"
            )))
        }
    };

    let indices = read_u16(bytes, &meta.indices, position, "indices")?;
    let indptr = read_u32(bytes, &meta.indptr, position, "indptr")?;
    let real = read_f32(bytes, &meta.real, position, "real")?;
    let imag = read_f32(bytes, &meta.imag, position, "imag")?;
    let denominator = read_f64(bytes, &meta.denominator, position, "denominator")?;

    let nnz = indices.len();
    if real.len() != nnz || imag.len() != nnz {
        return Err(PlanError::Format(format!(
            "branch {position}: kernel arrays disagree in length ({nnz}, {}, {})",
            real.len(),
            imag.len()
        )));
    }
    if indptr.len() != meta.rows + 1 {
        return Err(PlanError::Format(format!(
            "branch {position}: indptr has {} entries for {} rows",
            indptr.len(),
            meta.rows
        )));
    }
    if denominator.len() != meta.rows {
        return Err(PlanError::Format(format!(
            "branch {position}: denominator has {} entries for {} rows",
            denominator.len(),
            meta.rows
        )));
    }
    if indptr[0] != 0 || *indptr.last().unwrap() as usize != nnz {
        return Err(PlanError::Format(format!(
            "branch {position}: indptr does not span the kernel"
        )));
    }
    if indptr.windows(2).any(|w| w[0] > w[1]) {
        return Err(PlanError::Format(format!(
            "branch {position}: indptr is not monotonic"
        )));
    }
    if !meta.n_fft.is_power_of_two() {
        return Err(PlanError::Format(format!(
            "branch {position}: n_fft {} is not a power of two",
            meta.n_fft
        )));
    }
    let fft_bins = meta.n_fft / 2 + 1;
    if let Some(&worst) = indices.iter().max() {
        if worst as usize >= fft_bins {
            return Err(PlanError::Format(format!(
                "branch {position}: index {worst} exceeds the {fft_bins} available FFT bins"
            )));
        }
    }
    if meta.start_bin + meta.rows > crate::BINS {
        return Err(PlanError::Format(format!(
            "branch {position}: bins {}..{} exceed the 288-bin frame",
            meta.start_bin,
            meta.start_bin + meta.rows
        )));
    }

    Ok(Branch {
        n_fft: meta.n_fft,
        hop: meta.hop,
        window,
        phase: meta.phase,
        stage: meta.stage,
        start_bin: meta.start_bin,
        rows: meta.rows,
        indices,
        indptr,
        real,
        imag,
        denominator,
    })
}

fn slice<'a>(
    bytes: &'a [u8],
    meta: &ArrayMeta,
    position: usize,
    name: &str,
    element_size: usize,
) -> Result<&'a [u8]> {
    // `length` is an element count; `offset` is a byte offset.
    let byte_len = meta.length.checked_mul(element_size).ok_or_else(|| {
        PlanError::Format(format!("branch {position}: {name} length overflows"))
    })?;
    let end = meta.offset.checked_add(byte_len).ok_or_else(|| {
        PlanError::Format(format!("branch {position}: {name} offset overflows"))
    })?;
    if end > bytes.len() {
        return Err(PlanError::Format(format!(
            "branch {position}: {name} spans {end} bytes but the payload is {}",
            bytes.len()
        )));
    }
    Ok(&bytes[meta.offset..end])
}

fn expect_dtype(meta: &ArrayMeta, want: &str, position: usize, name: &str) -> Result<()> {
    if meta.dtype != want {
        return Err(PlanError::Format(format!(
            "branch {position}: {name} has dtype {} but {want} was expected",
            meta.dtype
        )));
    }
    Ok(())
}

fn read_u16(bytes: &[u8], meta: &ArrayMeta, position: usize, name: &str) -> Result<Vec<u16>> {
    expect_dtype(meta, "<u2", position, name)?;
    let raw = slice(bytes, meta, position, name, 2)?;
    Ok(raw
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect())
}

fn read_u32(bytes: &[u8], meta: &ArrayMeta, position: usize, name: &str) -> Result<Vec<u32>> {
    expect_dtype(meta, "<u4", position, name)?;
    let raw = slice(bytes, meta, position, name, 4)?;
    Ok(raw
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

fn read_f32(bytes: &[u8], meta: &ArrayMeta, position: usize, name: &str) -> Result<Vec<f32>> {
    expect_dtype(meta, "<f4", position, name)?;
    let raw = slice(bytes, meta, position, name, 4)?;
    Ok(raw
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

fn read_f64(bytes: &[u8], meta: &ArrayMeta, position: usize, name: &str) -> Result<Vec<f64>> {
    expect_dtype(meta, "<f8", position, name)?;
    let raw = slice(bytes, meta, position, name, 8)?;
    Ok(raw
        .chunks_exact(8)
        .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
        .collect())
}

/// Summary of a plan used by diagnostics and the CLI.
#[derive(Debug, Clone)]
pub struct PlanSummary {
    pub bin_index: u32,
    pub tuning: f64,
    pub branches: usize,
    pub last_stage: usize,
    pub nnz: usize,
    pub total_rows: usize,
}

impl Plan {
    pub fn summary(&self) -> PlanSummary {
        let mut total_rows = 0usize;
        let mut per_bin: BTreeMap<usize, usize> = BTreeMap::new();
        for b in &self.branches {
            total_rows += b.rows;
            *per_bin.entry(b.start_bin).or_default() += b.rows;
        }
        PlanSummary {
            bin_index: self.bin_index,
            tuning: self.tuning,
            branches: self.branches.len(),
            last_stage: self.last_stage(),
            nnz: self.branches.iter().map(|b| b.indices.len()).sum(),
            total_rows,
        }
    }
}

/// Path to the bundled assets, resolved relative to this crate.
pub fn default_asset_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/dsp")
        .canonicalize()
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/dsp"))
}
