//! Where predicted chord names go wrong, frame by frame.
//!
//! Reads a corpus and the `.lab` files `ct-cli eval --dump-labels` wrote for the
//! same tracks, so the model does not run again. The point is to tell the
//! failure modes apart: a wrong root, a right root with the wrong third, or a
//! chord that is named after one of its own upper notes.
//!
//! Usage:
//! ```text
//! cargo run --release -p ct-eval --example frame_confusion -- \
//!     --corpus eval/corpus --dump eval/dump
//! ```

use ct_eval::chord::Chord;
use ct_eval::lab::{parse_lab, Span};
use ct_eval::metrics::{chord_at, FRAME_STEP};
use std::collections::HashMap;
use std::path::PathBuf;

struct Args {
    corpus: PathBuf,
    dump: PathBuf,
    top: usize,
}

fn main() -> Result<(), String> {
    let args = parse_args()?;
    let mut tally = Tally::default();

    let mut tracks: Vec<PathBuf> = std::fs::read_dir(&args.corpus)
        .map_err(|e| format!("{}: {e}", args.corpus.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.join("labels.lab").exists())
        .collect();
    tracks.sort();

    for dir in &tracks {
        let id = dir.file_name().unwrap().to_string_lossy().to_string();
        let reference = parse_lab(
            &std::fs::read_to_string(dir.join("labels.lab")).map_err(|e| e.to_string())?,
        );
        let dump_path = args.dump.join(format!("{id}.lab"));
        let predicted_text = std::fs::read_to_string(&dump_path)
            .map_err(|e| format!("{}: {e}", dump_path.display()))?;
        let predicted = parse_lab(&predicted_text);
        tally.track(&reference, &predicted);
    }

    tally.print(&args);
    Ok(())
}

#[derive(Default)]
struct Tally {
    labelled: u64,
    correct: u64,
    wrong: u64,
    /// Right root, wrong third: the extension was misread.
    same_root_quality: u64,
    /// Identical pitch classes, different root: an inversion named as a chord.
    same_notes: u64,
    /// Root moved to another note of the reference chord.
    root_is_ref_note: u64,
    /// Everything else.
    other: u64,
    /// For the two root-moved bins: the interval of the predicted root above
    /// the reference root, modulo an octave.
    moved_by: [u64; 12],
    pairs: HashMap<(String, String), u64>,
}

impl Tally {
    fn track(&mut self, reference: &[Span], predicted: &[Span]) {
        let seconds = reference
            .last()
            .map(|span| span.end)
            .unwrap_or(0.0)
            .max(predicted.last().map(|span| span.end).unwrap_or(0.0));
        let grid = (seconds / FRAME_STEP).ceil() as usize;
        for i in 0..grid {
            let t = (i as f64 + 0.5) * FRAME_STEP;
            let Some(want) = chord_at(reference, t) else {
                continue;
            };
            let got = chord_at(predicted, t).unwrap_or(Chord::NONE);
            self.labelled += 1;
            if want.agrees_with(&got, ct_eval::Granularity::MajMin) {
                self.correct += 1;
                continue;
            }
            self.wrong += 1;

            let want_pcs = pitch_classes(&want);
            let got_pcs = pitch_classes(&got);
            let (Some(want_root), Some(got_root)) = (want.root, got.root) else {
                self.other += 1;
                continue;
            };

            if want_pcs == got_pcs {
                self.same_notes += 1;
                self.moved_by[(got_root + 12 - want_root) as usize % 12] += 1;
            } else if got_root == want_root {
                self.same_root_quality += 1;
            } else if want_pcs.contains(&got_root) {
                self.root_is_ref_note += 1;
                self.moved_by[(got_root + 12 - want_root) as usize % 12] += 1;
            } else {
                self.other += 1;
            }

            let key = (label(want), label(got));
            if self.pairs.len() < 200_000 {
                *self.pairs.entry(key).or_insert(0) += 1;
            }
        }
    }

    fn print(&mut self, args: &Args) {
        let share = |n: u64| {
            if self.wrong == 0 {
                0.0
            } else {
                n as f64 * 100.0 / self.wrong as f64
            }
        };
        println!(
            "{:.1}% majmin on {} labelled frames ({} wrong)",
            self.correct as f64 * 100.0 / self.labelled.max(1) as f64,
            self.labelled,
            self.wrong
        );
        println!("wrong-frame shape");
        println!(
            "  same root, other third         {:>7} {:5.1}%",
            self.same_root_quality,
            share(self.same_root_quality)
        );
        println!(
            "  same notes, other root name    {:>7} {:5.1}%",
            self.same_notes,
            share(self.same_notes)
        );
        println!(
            "  root is one of ref's notes     {:>7} {:5.1}%",
            self.root_is_ref_note,
            share(self.root_is_ref_note)
        );
        println!(
            "  elsewhere                      {:>7} {:5.1}%",
            self.other,
            share(self.other)
        );

        let moved: u64 = self.moved_by.iter().sum();
        if moved > 0 {
            println!("root moved by (semitones above reference root, {} frames)", moved);
            for (step, count) in self.moved_by.iter().enumerate() {
                if *count > 0 {
                    println!(
                        "  {step:>2} {:<14} {:>6} {:5.1}%",
                        interval_name(step as u8),
                        count,
                        *count as f64 * 100.0 / moved as f64
                    );
                }
            }
        }

        let mut pairs: Vec<((String, String), u64)> =
            std::mem::take(&mut self.pairs).into_iter().collect();
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        println!("top confusions (reference -> predicted)");
        for ((want, got), count) in pairs.into_iter().take(args.top) {
            println!("  {want:<12} -> {got:<12} {count:>6}");
        }
    }
}

/// Absolute pitch classes the chord sounds, root included.
fn pitch_classes(chord: &Chord) -> Vec<u8> {
    let Some(root) = chord.root else {
        return Vec::new();
    };
    (0..12)
        .filter(|step| chord.intervals & (1 << step) != 0)
        .map(|step| (root + step) % 12)
        .collect()
}

fn pc_name(pc: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES[(pc % 12) as usize]
}

fn interval_name(step: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "unison", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7",
    ];
    NAMES[(step % 12) as usize]
}

/// Readable spelling of a parsed chord; only for the report, so it favours the
/// common triads and falls back to a pitch-class list.
fn label(chord: Chord) -> String {
    let Some(root) = chord.root else {
        return "N".to_string();
    };
    let steps: Vec<u8> = (0..12)
        .filter(|step| chord.intervals & (1 << step) != 0)
        .collect();
    let quality = match steps.as_slice() {
        [0, 4, 7] => "maj".to_string(),
        [0, 3, 7] => "min".to_string(),
        [0, 3, 6] => "dim".to_string(),
        [0, 4, 8] => "aug".to_string(),
        [0, 5, 7] => "sus4".to_string(),
        [0, 2, 7] => "sus2".to_string(),
        [0, 4, 7, 10] => "7".to_string(),
        [0, 4, 7, 11] => "maj7".to_string(),
        [0, 3, 7, 10] => "min7".to_string(),
        [0, 3, 6, 10] => "m7b5".to_string(),
        [0, 3, 6, 9] => "dim7".to_string(),
        [0, 3, 7, 11] => "mMaj7".to_string(),
        [0, 5, 7, 10] => "7sus4".to_string(),
        other => {
            let list: Vec<String> = other.iter().map(|step| step.to_string()).collect();
            format!("pc({})", list.join(","))
        }
    };
    format!("{}{quality}", pc_name(root))
}

fn parse_args() -> Result<Args, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut corpus = None;
    let mut dump = None;
    let mut top = 20usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--corpus" => corpus = Some(PathBuf::from(take(&args, &mut i, "--corpus")?)),
            "--dump" => dump = Some(PathBuf::from(take(&args, &mut i, "--dump")?)),
            "--top" => {
                top = take(&args, &mut i, "--top")?
                    .parse()
                    .map_err(|_| "--top wants a number")?
            }
            other => return Err(format!("unknown option {other:?}")),
        }
        i += 1;
    }
    Ok(Args {
        corpus: corpus.ok_or("--corpus is required")?,
        dump: dump.ok_or("--dump is required")?,
        top,
    })
}

fn take(args: &[String], i: &mut usize, name: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{name} needs a value"))
}
