//! Finding the evaluation corpus on disk.
//!
//! One directory per song, so a missing label or a stray file is visible in a
//! file listing rather than buried in a manifest. Nothing here reads audio: a
//! track is discovered from its file names and its reference timeline.

use crate::lab::{parse_lab, Span};
use crate::midi;
use std::path::{Path, PathBuf};

/// One song to score.
#[derive(Debug, Clone)]
pub struct Track {
    /// Directory name, used in the report.
    pub id: String,
    /// Audio file inside the track directory.
    pub audio: PathBuf,
    /// Reference timeline, already parsed.
    pub reference: Vec<Span>,
    /// `"lab"` or `"midi"`, recorded so a report says where the truth came from.
    pub reference_source: &'static str,
}

/// Why a corpus could not be read.
#[derive(Debug)]
pub enum CorpusError {
    Io { path: PathBuf, source: std::io::Error },
    Midi { path: PathBuf, source: midi::MidiError },
    Empty(PathBuf),
}

impl std::fmt::Display for CorpusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CorpusError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            CorpusError::Midi { path, source } => write!(f, "{}: {source}", path.display()),
            CorpusError::Empty(path) => {
                write!(f, "{}: no track directories with audio and labels", path.display())
            }
        }
    }
}

impl std::error::Error for CorpusError {}

const AUDIO_EXTENSIONS: [&str; 6] = ["wav", "flac", "mp3", "ogg", "m4a", "aac"];
const LABEL_FILES: [&str; 3] = ["labels.lab", "chords.lab", "annotations.lab"];
const MIDI_FILES: [&str; 3] = ["chords.mid", "labels.mid", "labels.midi"];

/// Discover every track directory under `root`.
///
/// A directory is a track when it holds one audio file and one reference
/// timeline. Directories that hold neither are skipped silently (that is where
/// a corpus keeps its notes), one of the two is an error worth reporting.
pub fn discover(root: impl AsRef<Path>) -> Result<Vec<Track>, CorpusError> {
    let root = root.as_ref();
    let entries = std::fs::read_dir(root).map_err(|source| CorpusError::Io {
        path: root.to_path_buf(),
        source,
    })?;

    let mut tracks = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| CorpusError::Io {
            path: root.to_path_buf(),
            source,
        })?;
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            dirs.push(entry.path());
        }
    }
    dirs.sort();

    for dir in dirs {
        let id = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| dir.display().to_string());

        let audio = AUDIO_EXTENSIONS
            .iter()
            .map(|ext| dir.join(format!("audio.{ext}")))
            .find(|path| path.exists());
        let lab = LABEL_FILES.iter().map(|name| dir.join(name)).find(|path| path.exists());
        let mid = MIDI_FILES.iter().map(|name| dir.join(name)).find(|path| path.exists());

        let (audio, reference, reference_source) = match (audio, lab, mid) {
            (Some(audio), Some(lab), _) => {
                let text = std::fs::read_to_string(&lab).map_err(|source| CorpusError::Io {
                    path: lab.clone(),
                    source,
                })?;
                (audio, parse_lab(&text), "lab")
            }
            (Some(audio), None, Some(mid)) => {
                let reference = midi::read_midi(&mid).map_err(|source| CorpusError::Midi {
                    path: mid.clone(),
                    source,
                })?;
                (audio, reference, "midi")
            }
            (None, None, None) => continue,
            (None, _, _) => {
                return Err(CorpusError::Io {
                    path: dir,
                    source: std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "labels exist but no audio.(wav|flac|mp3|ogg|m4a|aac)",
                    ),
                })
            }
            (Some(_), None, None) => {
                return Err(CorpusError::Io {
                    path: dir,
                    source: std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "audio exists but no labels.lab or chords.mid",
                    ),
                })
            }
        };

        tracks.push(Track {
            id,
            audio,
            reference,
            reference_source,
        });
    }

    if tracks.is_empty() {
        return Err(CorpusError::Empty(root.to_path_buf()));
    }
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_reads_lab_tracks_and_names_them_by_directory() {
        let root = std::env::temp_dir().join(format!("ct-eval-corpus-{}", std::process::id()));
        let track = root.join("song-a");
        std::fs::create_dir_all(&track).unwrap();
        std::fs::write(track.join("audio.wav"), b"not really audio").unwrap();
        std::fs::write(track.join("labels.lab"), "0 1 C:maj\n").unwrap();
        // A directory with no audio or labels is corpus housekeeping.
        std::fs::create_dir_all(root.join("notes")).unwrap();

        let tracks = discover(&root).expect("corpus reads");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "song-a");
        assert_eq!(tracks[0].reference.len(), 1);
        assert_eq!(tracks[0].reference_source, "lab");

        std::fs::remove_dir_all(&root).ok();
    }
}
