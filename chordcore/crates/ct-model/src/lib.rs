//! ONNX session around the LV-Chordia chord model.
//!
//! The graph takes one `float32` tensor named `cqt` with shape
//! `[frames, 288]` and returns six independent probability heads in a fixed
//! order. The wrapper enforces that contract on load and on every run, because
//! a silently mis-ordered head list would produce plausible-looking but wrong
//! chords.
//!
//! Nothing here knows about chords or time: it maps CQT frames to head
//! probabilities, and `ct-decode` turns those into a chord sequence.

use ct_cqt::Cqt;
use ct_decode::{HeadProbabilities, HEAD_NAMES, HEAD_WIDTHS};
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// Input tensor name expected by the graph.
pub const INPUT_NAME: &str = "cqt";

/// Errors from loading or running the model.
#[derive(Debug)]
pub enum ModelError {
    /// ONNX Runtime reported a failure.
    Ort(ort::Error),
    /// The ONNX Runtime shared library could not be loaded.
    Runtime(String),
    /// The graph does not match the LV-Chordia tensor contract.
    Contract(String),
    /// The CQT matrix handed to [`ChordModel::run`] is unusable.
    Input(String),
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModelError::Ort(e) => write!(f, "onnx runtime: {e}"),
            ModelError::Runtime(msg) => write!(f, "onnx runtime library: {msg}"),
            ModelError::Contract(msg) => write!(f, "model contract: {msg}"),
            ModelError::Input(msg) => write!(f, "model input: {msg}"),
        }
    }
}

impl std::error::Error for ModelError {}

impl From<ort::Error> for ModelError {
    fn from(value: ort::Error) -> Self {
        ModelError::Ort(value)
    }
}

type Result<T> = std::result::Result<T, ModelError>;

/// Default location of the ONNX Runtime shared library for desktop builds.
///
/// Android ships `libonnxruntime.so` inside the APK, where it is resolved by
/// name instead, so this path only matters for `cargo run` and tests.
pub fn default_runtime_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../runtime")
        .join(format!(
            "{}onnxruntime{}",
            std::env::consts::DLL_PREFIX,
            std::env::consts::DLL_SUFFIX
        ))
}

/// ONNX Runtime allows exactly one environment per process, so it is shared by
/// every model instance. The mutex also serialises the first-time build, which
/// would otherwise fail when tests load models concurrently.
fn environment() -> Result<ort::environment::Environment> {
    static ENVIRONMENT: OnceLock<Mutex<Option<ort::environment::Environment>>> = OnceLock::new();
    let cell = ENVIRONMENT.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().expect("environment mutex poisoned");

    if let Some(env) = guard.as_ref() {
        return Ok(env.clone());
    }

    // `ORT_DYLIB_PATH` wins, matching what ONNX Runtime's own tooling expects;
    // otherwise fall back to the desktop copy beside the workspace.
    let explicit = std::env::var_os("ORT_DYLIB_PATH")
        .map(std::path::PathBuf::from)
        .filter(|p| p.exists())
        .or_else(|| {
            let fallback = default_runtime_path();
            fallback.exists().then_some(fallback)
        });

    let builder = match explicit {
        Some(path) => ort::init_from(&path)
            .map_err(|e| ModelError::Runtime(format!("{}: {e}", path.display())))?,
        None => ort::init(),
    };

    let env = builder.with_name("ct-chord").build()?;
    *guard = Some(env.clone());
    Ok(env)
}

/// A loaded chord model, reusable across analyses.
pub struct ChordModel {
    session: Session,
}

/// How the ONNX session is built.
///
/// The graph is 50 `Conv` layers (parallel over frames, so threads help) in
/// front of five `LSTM` layers (sequential over time, so they do not). That
/// makes the intra-op thread count the one setting that matters, and it is
/// measured rather than inherited: see `chordcore/README.md`, "Inference
/// tuning".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionConfig {
    /// Worker threads inside one operator. `None` leaves it to ONNX Runtime.
    pub intra_threads: Option<usize>,
    /// Whether to build the graph-optimised model in memory.
    pub optimize: bool,
    /// Reuse activation buffers between runs instead of allocating per run.
    pub memory_pattern: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            // Four sits on the plateau the graph reaches: its 50 `Conv` layers
            // parallelise, its five `LSTM` layers do not. On a 6-core/12-thread
            // desktop four, six and ONNX Runtime's own count are within the
            // measurement noise of each other; on the 6-vCPU Android emulator
            // every explicit count from four up is within 3 %, but letting ONNX
            // Runtime choose is 9 % slower than any of them. Four is the
            // smallest count that gets there, and `builder` clamps it to the
            // core count, so a two-core device is not asked for four.
            intra_threads: Some(4),
            optimize: true,
            memory_pattern: true,
        }
    }
}

impl ChordModel {
    /// Load the model from a `.onnx` file with the default session settings.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        Self::load_with(path, SessionConfig::default())
    }

    /// Load the model from a `.onnx` file with explicit session settings.
    pub fn load_with(path: impl AsRef<Path>, config: SessionConfig) -> Result<Self> {
        let env = environment()?;
        let session = Self::builder(&env, config)?.commit_from_file(path)?;
        Self::from_session(session)
    }

    /// Load the model from memory, e.g. an Android asset.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::from_bytes_with(bytes, SessionConfig::default())
    }

    /// Load the model from memory with explicit session settings.
    pub fn from_bytes_with(bytes: &[u8], config: SessionConfig) -> Result<Self> {
        let env = environment()?;
        let session = Self::builder(&env, config)?.commit_from_memory(bytes)?;
        Self::from_session(session)
    }

    fn builder(
        env: &ort::environment::Environment,
        config: SessionConfig,
    ) -> Result<ort::session::builder::SessionBuilder> {
        use ort::session::builder::{GraphOptimizationLevel, SessionBuilder};

        // The option setters return the builder on failure so the caller can
        // keep going; that makes their error `Error<SessionBuilder>`, which
        // `?` cannot convert. Flatten it to a plain `ort::Error` first.
        let fail = |e: ort::Error<SessionBuilder>| ModelError::Ort(e.into());

        let mut builder = Session::builder(env)?;
        // Never start more workers than the device has cores: on a big.LITTLE
        // phone the extra threads land on little cores and only add contention,
        // and on a two-core emulator they do nothing but spin.
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        if let Some(threads) = config.intra_threads.filter(|n| *n > 0) {
            builder = builder
                .with_intra_threads(threads.min(cores))
                .map_err(fail)?;
        }
        // `All` is constant folding, operator fusion and the layout pass; the
        // graph is static, so there is nothing to lose by it.
        let level = if config.optimize {
            GraphOptimizationLevel::All
        } else {
            GraphOptimizationLevel::Disable
        };
        builder = builder.with_optimization_level(level).map_err(fail)?;
        builder = builder
            .with_memory_pattern(config.memory_pattern)
            .map_err(fail)?;
        Ok(builder)
    }

    fn from_session(session: Session) -> Result<Self> {
        let inputs: Vec<&str> = session.inputs().iter().map(|o| o.name()).collect();
        if inputs != [INPUT_NAME] {
            return Err(ModelError::Contract(format!(
                "expected exactly one input named {INPUT_NAME:?}, found {inputs:?}"
            )));
        }

        let outputs: Vec<&str> = session.outputs().iter().map(|o| o.name()).collect();
        if outputs != HEAD_NAMES {
            return Err(ModelError::Contract(format!(
                "expected outputs {HEAD_NAMES:?} in order, found {outputs:?}"
            )));
        }

        Ok(Self { session })
    }

    /// Number of CQT frames the graph expects per row.
    pub const fn bins() -> usize {
        ct_cqt::BINS
    }

    /// Run inference over a CQT matrix and return the six head matrices.
    pub fn run(&mut self, cqt: &Cqt) -> Result<HeadProbabilities> {
        if cqt.frames == 0 {
            return Err(ModelError::Input("CQT has no frames".into()));
        }
        if cqt.bins != ct_cqt::BINS {
            return Err(ModelError::Input(format!(
                "CQT has {} bins, expected {}",
                cqt.bins,
                ct_cqt::BINS
            )));
        }
        if cqt.data.len() != cqt.frames * cqt.bins {
            return Err(ModelError::Input(format!(
                "CQT holds {} values but {} frames x {} bins needs {}",
                cqt.data.len(),
                cqt.frames,
                cqt.bins,
                cqt.frames * cqt.bins
            )));
        }

        let frames = cqt.frames;
        let input = Tensor::from_array(([frames, ct_cqt::BINS], cqt.data.clone()))?;
        let outputs = self.session.run(ort::inputs![INPUT_NAME => input])?;

        let mut heads: [Vec<f32>; 6] = std::array::from_fn(|_| Vec::new());
        for (head, name) in HEAD_NAMES.iter().enumerate() {
            let width = HEAD_WIDTHS[head];
            let value = outputs
                .get(*name)
                .ok_or_else(|| ModelError::Contract(format!("missing output {name:?}")))?;

            let (shape, data) = value.try_extract_tensor::<f32>().map_err(|e| {
                ModelError::Contract(format!("output {name:?} is not a float32 tensor: {e}"))
            })?;

            let dims: &[i64] = shape;
            if dims != [frames as i64, width as i64] {
                return Err(ModelError::Contract(format!(
                    "output {name:?} has shape {dims:?}, expected [{frames}, {width}]"
                )));
            }

            if let Some(bad) = data
                .iter()
                .find(|v| !v.is_finite() || **v < 0.0 || **v > 1.0)
            {
                return Err(ModelError::Contract(format!(
                    "output {name:?} contains {bad}, outside the probability range"
                )));
            }

            heads[head] = data.to_vec();
        }

        HeadProbabilities::from_heads(heads).map_err(ModelError::Contract)
    }
}

/// Path to the bundled model, resolved relative to this crate.
pub fn default_asset_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lv_chordia.onnx")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_cqt::plan::{default_asset_dir, PlanStore};
    use ct_cqt::cqt::hybrid_cqt;

    fn model() -> Option<ChordModel> {
        let path = default_asset_path();
        if !path.exists() {
            eprintln!("model asset missing at {}; skipping", path.display());
            return None;
        }
        Some(ChordModel::load(path).expect("model loads"))
    }

    fn silence(seconds: f64) -> Vec<f32> {
        vec![0.0; (ct_cqt::SAMPLE_RATE as f64 * seconds) as usize]
    }

    #[test]
    fn contract_is_validated_on_load() {
        // The wrapper must reject a model whose head order differs, otherwise
        // a swapped head would silently corrupt every chord.
        let Some(m) = model() else { return };
        let outputs: Vec<&str> = m.session.outputs().iter().map(|o| o.name()).collect();
        assert_eq!(outputs, HEAD_NAMES);
    }

    #[test]
    fn silence_produces_valid_probabilities() {
        let Some(mut m) = model() else { return };
        let dir = default_asset_dir();
        if !dir.join("manifest.json").exists() {
            eprintln!("plan assets missing; skipping");
            return;
        }
        let store = PlanStore::open(dir).unwrap();
        let plan = store.load_by_bin(50).unwrap();
        let cqt = hybrid_cqt(&silence(2.0), &plan);

        let probs = m.run(&cqt).expect("inference succeeds");
        assert_eq!(probs.frames, cqt.frames);
        for head in 0..6 {
            let width = HEAD_WIDTHS[head];
            for t in 0..probs.frames {
                let row = &probs.heads[head][t * width..(t + 1) * width];
                let sum: f32 = row.iter().sum();
                // The heads are softmax outputs, so each row sums to one.
                assert!(
                    (sum - 1.0).abs() < 1e-3,
                    "head {} frame {t} sums to {sum}",
                    HEAD_NAMES[head]
                );
                assert!(row.iter().all(|p| (0.0..=1.0).contains(p)));
            }
        }
    }

    #[test]
    fn empty_input_is_rejected() {
        let Some(mut m) = model() else { return };
        let cqt = Cqt {
            data: Vec::new(),
            frames: 0,
            bins: ct_cqt::BINS,
        };
        assert!(matches!(m.run(&cqt), Err(ModelError::Input(_))));
    }
}
