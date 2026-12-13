//! The LV-Chordia `submission` chord dictionary (`chords.json`).
//!
//! 301 entries: one "no chord" plus 25 chord qualities across 12 roots. A chord
//! is stored as six head indices, so the same entry doubles as the model's label
//! and as the observation lookup used by the decoder.

use crate::viterbi::HEAD_WIDTHS;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Errors produced while loading the dictionary.
#[derive(Debug)]
pub enum DictError {
    Io { path: PathBuf, source: std::io::Error },
    Json { path: Option<PathBuf>, source: serde_json::Error },
    Shape(String),
}

impl std::fmt::Display for DictError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DictError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            DictError::Json { path, source } => match path {
                Some(p) => write!(f, "{}: {source}", p.display()),
                None => write!(f, "{source}"),
            },
            DictError::Shape(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for DictError {}

type Result<T> = std::result::Result<T, DictError>;

#[derive(Deserialize)]
struct RawEntry {
    array: Vec<i32>,
    name: String,
}

/// One dictionary entry.
#[derive(Debug, Clone)]
pub struct ChordEntry {
    /// Head indices, in `HEAD_WIDTHS` order.
    pub indices: [i32; 6],
    /// Label as written by the model, e.g. `C:min7` or `N`.
    pub name: String,
    /// Pitch class of the root, or `None` for "no chord".
    pub root: Option<u8>,
    /// Quality group: 0 major, 1 minor, 2 sus4, 3 sus2, 4 diminished, 5 augmented.
    pub quality: u8,
    /// Seventh component flag (`-1` absent).
    pub seventh: i8,
    /// Ninth component flag (`-1` absent).
    pub ninth: i8,
    /// Eleventh component flag (`-1` absent).
    pub eleventh: i8,
    /// Thirteenth component flag (`-1` absent).
    pub thirteenth: i8,
    /// Slash bass pitch class, or `None` when absent or equal to the root.
    pub bass: Option<u8>,
}

impl ChordEntry {
    /// True when every head index fits the head width the model actually emits.
    pub fn is_valid(&self) -> bool {
        self.indices
            .iter()
            .zip(HEAD_WIDTHS.iter())
            .all(|(v, w)| *v >= -1 && *v < *w as i32)
    }

    /// True for the "no chord" sentinel.
    pub fn is_no_chord(&self) -> bool {
        self.root.is_none()
    }
}

/// The loaded dictionary.
#[derive(Debug, Clone)]
pub struct Dictionary {
    pub entries: Vec<ChordEntry>,
}

impl Dictionary {
    /// Read `chords.json` from disk.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let text = std::fs::read_to_string(&path).map_err(|source| DictError::Io {
            path: path.clone(),
            source,
        })?;
        Self::from_json(&text).map_err(|e| match e {
            DictError::Json { source, .. } => DictError::Json {
                path: Some(path),
                source,
            },
            other => other,
        })
    }

    /// Parse the dictionary from JSON text.
    pub fn from_json(text: &str) -> Result<Self> {
        let raw: Vec<RawEntry> = serde_json::from_str(text).map_err(|source| DictError::Json {
            path: None,
            source,
        })?;
        Self::from_raw(raw)
    }

    fn from_raw(raw: Vec<RawEntry>) -> Result<Self> {
        if raw.is_empty() {
            return Err(DictError::Shape("dictionary is empty".into()));
        }

        let mut entries = Vec::with_capacity(raw.len());
        for (i, r) in raw.into_iter().enumerate() {
            if r.array.len() != 6 {
                return Err(DictError::Shape(format!(
                    "entry {i} ({}) has {} head indices, expected 6",
                    r.name,
                    r.array.len()
                )));
            }
            let mut indices = [0i32; 6];
            indices.copy_from_slice(&r.array);
            entries.push(decode_entry(indices, r.name)?);
        }

        // The first entry is the "no chord" sentinel and the decoder relies on
        // it being the initial state.
        if !entries[0].is_no_chord() {
            return Err(DictError::Shape(
                "first dictionary entry must be the no-chord sentinel".into(),
            ));
        }

        Ok(Self { entries })
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Dictionary indices that the model can actually emit.
    pub fn valid_indices(&self) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.is_valid())
            .map(|(i, _)| i)
            .collect()
    }

    /// Look an entry up by its label.
    pub fn find(&self, name: &str) -> Option<&ChordEntry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

fn decode_entry(indices: [i32; 6], name: String) -> Result<ChordEntry> {
    let triad = indices[0];

    let (root, quality) = if triad == 0 {
        (None, 0)
    } else {
        let t = triad - 1;
        let root = (t % 12) as u8;
        let quality = (t / 12) as u8;
        if quality > 5 {
            return Err(DictError::Shape(format!(
                "{name}: quality group {quality} is outside 0..5"
            )));
        }
        (Some(root), quality)
    };

    let bass = match indices[1] {
        -1 => None,
        pc @ 0..=11 => {
            let pc = pc as u8;
            if Some(pc) == root {
                None
            } else {
                Some(pc)
            }
        }
        other => {
            return Err(DictError::Shape(format!(
                "{name}: bass index {other} is outside -1..11"
            )))
        }
    };

    let flag = |v: i32, head: &str| -> Result<i8> {
        if (-1..=3).contains(&v) {
            Ok(v as i8)
        } else {
            Err(DictError::Shape(format!("{name}: {head} flag {v} is out of range")))
        }
    };

    let seventh = flag(indices[2], "seventh")?;
    let ninth = flag(indices[3], "ninth")?;
    let eleventh = flag(indices[4], "eleventh")?;
    let thirteenth = flag(indices[5], "thirteenth")?;

    Ok(ChordEntry {
        indices,
        name,
        root,
        quality,
        seventh,
        ninth,
        eleventh,
        thirteenth,
        bass,
    })
}

/// Path to the bundled dictionary, resolved relative to this crate.
pub fn default_asset_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/chords.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict() -> Dictionary {
        let path = default_asset_path();
        assert!(path.exists(), "missing {}", path.display());
        Dictionary::load(path).expect("dictionary loads")
    }

    #[test]
    fn dictionary_has_the_expected_shape() {
        let d = dict();
        assert_eq!(d.len(), 301);
        assert_eq!(d.valid_indices().len(), 301);
        assert!(d.entries[0].is_no_chord());
        assert_eq!(d.entries[0].name, "N");
    }

    #[test]
    fn every_entry_parses_consistently() {
        let d = dict();
        for e in &d.entries {
            if e.is_no_chord() {
                continue;
            }
            // The label's root prefix must agree with the triad head.
            let expected_root = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
            let prefix = e.name.split(':').next().unwrap();
            assert_eq!(
                prefix,
                expected_root[e.root.unwrap() as usize],
                "{}",
                e.name
            );
        }
    }

    #[test]
    fn slash_chords_carry_a_distinct_bass() {
        let d = dict();
        let maj = d.find("C:maj").unwrap();
        assert_eq!(maj.root, Some(0));
        assert_eq!(maj.bass, None, "root bass must not become a slash");

        let first_inversion = d.find("C:maj/3").unwrap();
        assert_eq!(first_inversion.bass, Some(4));

        let second_inversion = d.find("C:maj/5").unwrap();
        assert_eq!(second_inversion.bass, Some(7));

        let minor_seventh_bass = d.find("C:min/b7").unwrap();
        assert_eq!(minor_seventh_bass.bass, Some(10));
        assert_eq!(minor_seventh_bass.quality, 1);
    }

    #[test]
    fn quality_groups_match_the_labels() {
        let d = dict();
        let q = |name: &str| d.find(name).unwrap().quality;
        assert_eq!(q("C:maj"), 0);
        assert_eq!(q("C:maj7"), 0);
        assert_eq!(q("C:13"), 0);
        assert_eq!(q("C:min"), 1);
        assert_eq!(q("C:min9"), 1);
        assert_eq!(q("C:sus4"), 2);
        assert_eq!(q("C:sus4(b7)"), 2);
        assert_eq!(q("C:sus2"), 3);
        assert_eq!(q("C:dim"), 4);
        assert_eq!(q("C:hdim7"), 4);
        assert_eq!(q("C:dim7"), 4);
        assert_eq!(q("C:aug"), 5);
    }

    #[test]
    fn component_flags_distinguish_the_sevenths() {
        let d = dict();
        assert_eq!(d.find("C:maj").unwrap().seventh, 0);
        assert_eq!(d.find("C:maj7").unwrap().seventh, 1);
        assert_eq!(d.find("C:7").unwrap().seventh, 2);
        assert_eq!(d.find("C:hdim7").unwrap().seventh, 2);
        assert_eq!(d.find("C:dim7").unwrap().seventh, 3);

        let thirteen = d.find("C:13").unwrap();
        assert_eq!(thirteen.seventh, 2);
        assert_eq!(thirteen.ninth, 1);
        assert_eq!(thirteen.eleventh, 1);
        assert_eq!(thirteen.thirteenth, 1);
    }

    #[test]
    fn seventeen_quality_shapes_exist() {
        use std::collections::BTreeSet;
        let d = dict();
        let shapes: BTreeSet<(u8, i8, i8, i8, i8)> = d
            .entries
            .iter()
            .filter(|e| !e.is_no_chord())
            .map(|e| (e.quality, e.seventh, e.ninth, e.eleventh, e.thirteenth))
            .collect();

        // Six quality groups, but 17 distinct component combinations: major
        // alone covers seven of them (triad, maj7, maj9, 7, 9, 11, 13).
        assert_eq!(shapes.len(), 17, "unexpected quality shapes: {shapes:?}");

        // Every root must offer the same shape set, otherwise some chords
        // would be undecodable for particular keys.
        for root in 0u8..12 {
            let per_root: BTreeSet<_> = d
                .entries
                .iter()
                .filter(|e| e.root == Some(root))
                .map(|e| (e.quality, e.seventh, e.ninth, e.eleventh, e.thirteenth))
                .collect();
            assert_eq!(per_root, shapes, "root {root} has a different shape set");
        }
    }
}
