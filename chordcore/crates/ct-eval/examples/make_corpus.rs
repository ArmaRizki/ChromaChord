//! Build evaluation clips from a rendered multitrack dataset.
//!
//! Slakh-style datasets ship one directory per song with a mixed audio file and
//! the source MIDI. This turns that into the harness layout:
//!
//! ```text
//! out/<track>/audio.wav   22.05 kHz mono, `--seconds` long, faded at both ends
//! out/<track>/labels.lab  reference timeline, cropped to the same window
//! ```
//!
//! Usage:
//! ```text
//! cargo run --release -p ct-eval --example make_corpus -- \
//!     --dataset <dir with TrackXXXXX/> --out <corpus dir> [--limit 24] [--seconds 45]
//! ```
//!
//! Everything stays out of git: the dataset is CC BY 4.0 but large, and the
//! clips are derived from it.

use ct_eval::lab::{Span, write_lab};
use ct_eval::midi;
use std::path::{Path, PathBuf};

struct Args {
    dataset: PathBuf,
    out: PathBuf,
    limit: usize,
    seconds: f64,
    offset: f64,
}

fn main() -> Result<(), String> {
    let args = parse_args()?;
    std::fs::create_dir_all(&args.out).map_err(|e| e.to_string())?;

    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&args.dataset)
        .map_err(|e| format!("{}: {e}", args.dataset.display()))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|entry| entry.path())
        .collect();
    dirs.sort();

    let mut made = 0usize;
    let mut skipped = 0usize;
    for dir in dirs {
        if made >= args.limit {
            break;
        }
        let Some(audio) = find_audio(&dir) else {
            skipped += 1;
            continue;
        };
        let Some(mid) = find_midi(&dir) else {
            skipped += 1;
            continue;
        };

        let spans = match midi::read_midi(&mid) {
            Ok(spans) => spans,
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                skipped += 1;
                continue;
            }
        };
        let cropped = crop(&spans, args.offset, args.offset + args.seconds);
        let labelled: f64 = cropped
            .iter()
            .filter(|s| s.chord.is_some() && s.chord != Some(ct_eval::Chord::NONE))
            .map(|s| s.duration())
            .sum();
        if labelled < args.seconds * 0.6 {
            skipped += 1;
            continue;
        }

        let file = match ct_audio::decode_file(&audio) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                skipped += 1;
                continue;
            }
        };
        let canonical = file.canonical();
        let rate = ct_cqt::SAMPLE_RATE as f64;
        let start = (args.offset * rate).round() as usize;
        let end = ((args.offset + args.seconds) * rate).round() as usize;
        if end > canonical.len() {
            skipped += 1;
            continue;
        }
        let mut pcm = canonical[start..end].to_vec();
        fade(&mut pcm, rate);

        let id = dir.file_name().unwrap().to_string_lossy().to_string();
        let out = args.out.join(&id);
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        write_wav(&out.join("audio.wav"), &pcm, ct_cqt::SAMPLE_RATE)?;
        std::fs::write(out.join("labels.lab"), write_lab(&cropped))
            .map_err(|e| e.to_string())?;

        made += 1;
        println!(
            "{id}  {:.2} s, {} spans, {:.0}% labelled",
            pcm.len() as f64 / rate,
            cropped.len(),
            labelled / args.seconds * 100.0
        );
    }

    println!("\n{made} clips written, {skipped} directories skipped");
    Ok(())
}

fn find_audio(dir: &Path) -> Option<PathBuf> {
    for name in ["mix.flac", "mix.wav", "audio.wav", "audio.flac"] {
        let path = dir.join(name);
        if path.exists() {
            return Some(path);
        }
    }
    None
}

fn find_midi(dir: &Path) -> Option<PathBuf> {
    for name in ["all_src.mid", "chords.mid", "labels.mid"] {
        let path = dir.join(name);
        if path.exists() {
            return Some(path);
        }
    }
    None
}

fn crop(spans: &[Span], start: f64, end: f64) -> Vec<Span> {
    spans
        .iter()
        .filter_map(|span| {
            let from = span.start.max(start);
            let to = span.end.min(end);
            if to - from <= 1e-6 {
                None
            } else {
                Some(Span {
                    start: from - start,
                    end: to - start,
                    chord: span.chord,
                })
            }
        })
        .collect()
}

/// 10 ms fade in, 50 ms fade out: a hard cut would add a broadband click that
/// the CQT would happily report as a chord change.
fn fade(pcm: &mut [f32], rate: f64) {
    let fade_in = (rate * 0.01) as usize;
    let fade_out = (rate * 0.05) as usize;
    for i in 0..fade_in.min(pcm.len()) {
        pcm[i] *= i as f32 / fade_in.max(1) as f32;
    }
    for i in 0..fade_out.min(pcm.len()) {
        let idx = pcm.len() - 1 - i;
        pcm[idx] *= i as f32 / fade_out.max(1) as f32;
    }
}

fn write_wav(path: &Path, pcm: &[f32], rate: u32) -> Result<(), String> {
    let data_len = (pcm.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in pcm {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_args() -> Result<Args, String> {    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut dataset = None;
    let mut out = None;
    let mut limit = 24usize;
    let mut seconds = 45.0;
    let mut offset = 0.0;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dataset" => dataset = Some(PathBuf::from(take(&args, &mut i, "--dataset")?)),
            "--out" => out = Some(PathBuf::from(take(&args, &mut i, "--out")?)),
            "--limit" => {
                limit = take(&args, &mut i, "--limit")?
                    .parse()
                    .map_err(|_| "--limit wants a number")?
            }
            "--seconds" => {
                seconds = take(&args, &mut i, "--seconds")?
                    .parse()
                    .map_err(|_| "--seconds wants a number")?
            }
            "--offset" => {
                offset = take(&args, &mut i, "--offset")?
                    .parse()
                    .map_err(|_| "--offset wants a number")?
            }
            other => return Err(format!("unknown option {other:?}")),
        }
        i += 1;
    }

    Ok(Args {
        dataset: dataset.ok_or("--dataset is required")?,
        out: out.ok_or("--out is required")?,
        limit,
        seconds,
        offset,
    })
}

fn take(args: &[String], i: &mut usize, name: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{name} needs a value"))
}
