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
//! `--without Bass` builds the clip from the individual stems instead of
//! `mix.wav`, leaving out every stem of the named instrument classes. That is
//! how a "what if this mix had no bass" corpus is made: same song, same
//! reference labels, one instrument gone. Instrument classes come from each
//! track's `metadata.yaml`.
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
    /// Instrument classes to leave out; empty means use `mix.wav` as delivered.
    without: Vec<String>,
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

        let (canonical, residual) = match load_audio(&dir, &args.without) {
            Ok(pair) => pair,
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                skipped += 1;
                continue;
            }
        };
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
        let fidelity = match residual {
            Some(db) => format!(", stems match mix at {db:.1} dB"),
            None => String::new(),
        };
        println!(
            "{id}  {:.2} s, {} spans, {:.0}% labelled{fidelity}",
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

/// The audio to clip from, and how far summing the stems is from the delivered
/// mix.
///
/// With nothing left out this is just `mix.wav` and the second value is `None`.
/// Otherwise the stems of the excluded classes are skipped and the rest are
/// added: the reference labels stay those of the full arrangement, so the clip
/// is the same harmony minus one instrument.
///
/// The residual is measured against *all* stems, not only the kept ones: it
/// answers "do these renders reproduce the mix at all", which is what has to
/// hold before a stem-built twin can be trusted to differ only by what was
/// removed.
fn load_audio(dir: &Path, without: &[String]) -> Result<(Vec<f32>, Option<f64>), String> {
    let mix = find_audio(dir).ok_or_else(|| format!("{}: no audio file", dir.display()))?;
    let mix_pcm = ct_audio::decode_file(&mix)
        .map_err(|e| e.to_string())?
        .canonical();

    if without.is_empty() {
        return Ok((mix_pcm, None));
    }

    let classes = stem_classes(&dir.join("metadata.yaml"))?;
    let mut all = vec![0f32; mix_pcm.len()];
    let mut kept = vec![0f32; mix_pcm.len()];
    let mut used = 0usize;
    for (stem, class) in &classes {
        let Some(path) = find_stem(dir, stem) else {
            continue; // a stem listed but never rendered
        };
        let pcm = ct_audio::decode_file(&path)
            .map_err(|e| e.to_string())?
            .canonical();
        if pcm.len() != all.len() {
            return Err(format!(
                "{}: {stem} is {} samples, mix.wav is {}",
                dir.display(),
                pcm.len(),
                all.len()
            ));
        }
        used += 1;
        add_into(&mut all, &pcm);
        if !without.iter().any(|w| w.eq_ignore_ascii_case(class)) {
            add_into(&mut kept, &pcm);
        }
    }
    if used == 0 {
        return Err(format!("{}: no rendered stems to sum", dir.display()));
    }
    Ok((kept, Some(residual_snr(&mix_pcm, &all))))
}

/// `S03` -> `stems/S03.wav`, or `.flac` if that is what was rendered.
fn find_stem(dir: &Path, stem: &str) -> Option<PathBuf> {
    for ext in ["wav", "flac"] {
        let path = dir.join("stems").join(format!("{stem}.{ext}"));
        if path.exists() {
            return Some(path);
        }
    }
    None
}

/// Stem id and instrument class, in file order, from a Slakh `metadata.yaml`.
///
/// Only the two-level `stems:` block matters, so this is a line walk rather
/// than a YAML parser: two-space `Sxx:` opens a stem, deeper
/// `inst_class: ...` names it. Anything else is ignored.
fn stem_classes(path: &Path) -> Result<Vec<(String, String)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut in_stems = false;
    for line in text.lines() {
        if !line.starts_with(' ') {
            in_stems = line.trim_end() == "stems:";
            continue;
        }
        if !in_stems {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let body = line.trim();
        if indent == 2 && body.ends_with(':') {
            out.push((body.trim_end_matches(':').to_string(), String::new()));
        } else if indent >= 4 {
            if let Some(rest) = body.strip_prefix("inst_class:") {
                if let Some(last) = out.last_mut() {
                    last.1 = rest.trim().trim_matches('"').to_string();
                }
            }
        }
    }
    out.retain(|(_, class)| !class.is_empty());
    if out.is_empty() {
        return Err(format!("{}: lists no stems", path.display()));
    }
    Ok(out)
}

fn add_into(dst: &mut [f32], src: &[f32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += *s;
    }
}

/// Signal-to-residual ratio in dB: how much of the mix the sum explains.
fn residual_snr(mix: &[f32], sum: &[f32]) -> f64 {
    let mut signal = 0f64;
    let mut noise = 0f64;
    for (m, s) in mix.iter().zip(sum) {
        let m = *m as f64;
        let d = m - *s as f64;
        signal += m * m;
        noise += d * d;
    }
    10.0 * (signal / noise.max(1e-20)).log10()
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

fn parse_args() -> Result<Args, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut dataset = None;
    let mut out = None;
    let mut limit = 24usize;
    let mut seconds = 45.0;
    let mut offset = 0.0;
    let mut without: Vec<String> = Vec::new();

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
            "--without" => {
                without = take(&args, &mut i, "--without")?
                    .split(',')
                    .map(|class| class.trim().to_string())
                    .filter(|class| !class.is_empty())
                    .collect();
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
        without,
    })
}

fn take(args: &[String], i: &mut usize, name: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{name} needs a value"))
}
