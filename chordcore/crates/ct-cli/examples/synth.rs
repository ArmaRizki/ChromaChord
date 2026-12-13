//! Generates a test song: a repeating four-chord progression on a simple
//! additive synth.
//!
//! ```text
//! cargo run --release --example synth -- song.wav 300 [chord-seconds]
//! ```
//!
//! `chord-seconds` defaults to 2 s, which at the synth's 120 BPM is one chord
//! per 4/4 bar. Pass `1.5` for one chord per 3/4 bar, or `1.0` for two chords
//! per 4/4 bar.
//!
//! This exists so the pipeline can be measured and sanity-checked on audio with
//! a known answer, without shipping a copyrighted recording.

use std::f64::consts::PI;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

const RATE: u32 = 44_100;

/// Root pitch class and intervals, in semitones from the root.
struct Chord {
    name: &'static str,
    root: i32,
    intervals: &'static [i32],
}

const PROGRESSION: [Chord; 4] = [
    Chord { name: "C:maj", root: 0, intervals: &[0, 4, 7] },
    Chord { name: "G:maj", root: 7, intervals: &[0, 4, 7] },
    Chord { name: "A:min", root: 9, intervals: &[0, 3, 7] },
    Chord { name: "F:maj", root: 5, intervals: &[0, 4, 7] },
];

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "song.wav".into()));
    let seconds: f64 = args
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300.0);

    let chord_seconds: f64 = args
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.0);
    if !chord_seconds.is_finite() || chord_seconds < 0.25 {
        eprintln!("chord-seconds must be a number of at least 0.25");
        std::process::exit(2);
    }

    let total = (seconds * RATE as f64) as usize;
    let mut pcm = vec![0.0f64; total];

    eprintln!(
        "progression {} at {chord_seconds:.2}s per chord",
        PROGRESSION
            .iter()
            .map(|chord| chord.name)
            .collect::<Vec<_>>()
            .join(" ")
    );

    // Middle C is MIDI 60; A4 = 440 Hz is MIDI 69.
    let hz = |midi: f64| 440.0 * 2f64.powf((midi - 69.0) / 12.0);

    let chord_len = (chord_seconds * RATE as f64) as usize;
    let mut offset = 0usize;
    let mut index = 0usize;

    while offset < total {
        let chord = &PROGRESSION[index % PROGRESSION.len()];
        let end = (offset + chord_len).min(total);

        for &interval in chord.intervals {
            // Keep the voicing near middle C so the fundamentals are in the
            // range the CQT plans resolve cleanly.
            let midi = 60.0 + chord.root as f64 + interval as f64;
            let freq = hz(midi);

            for n in offset..end {
                let t = (n - offset) as f64 / RATE as f64;
                // Percussive envelope: fast attack, exponential decay, so the
                // chord has clear onsets to align to.
                let env = (t / 0.01).min(1.0) * (-2.2 * t).exp();

                let mut sample = 0.0;
                for (h, amp) in [(1.0, 1.0), (2.0, 0.35), (3.0, 0.15)] {
                    sample += amp * (2.0 * PI * freq * h * t).sin();
                }
                pcm[n] += 0.12 * env * sample;
            }
        }

        // A quiet metronome on the chord change, to give the decoder an onset.
        let click_len = (0.02 * RATE as f64) as usize;
        for n in 0..click_len.min(total - offset) {
            let t = n as f64 / RATE as f64;
            let env = (-60.0 * t).exp();
            pcm[offset + n] += 0.25 * env * (2.0 * PI * 1800.0 * t).sin();
        }

        offset = end;
        index += 1;
        if index % PROGRESSION.len() == 0 {
            eprintln!("rendered {:.0}s / {:.0}s", offset as f64 / RATE as f64, seconds);
        }
    }

    // Normalise to -3 dBFS so the level is representative of real music.
    let peak = pcm.iter().fold(0.0f64, |acc, v| acc.max(v.abs()));
    if peak > 0.0 {
        let gain = 0.707 / peak;
        for v in pcm.iter_mut() {
            *v *= gain;
        }
    }

    let frames: Vec<i16> = pcm
        .iter()
        .map(|v| (v.clamp(-1.0, 1.0) * i16::MAX as f64) as i16)
        .collect();

    let mut file = File::create(&out).expect("create output");
    let data_len = (frames.len() * 2) as u32;
    let mut header = Vec::new();
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&(36 + data_len).to_le_bytes());
    header.extend_from_slice(b"WAVEfmt ");
    header.extend_from_slice(&16u32.to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&RATE.to_le_bytes());
    header.extend_from_slice(&(RATE * 2).to_le_bytes());
    header.extend_from_slice(&2u16.to_le_bytes());
    header.extend_from_slice(&16u16.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&data_len.to_le_bytes());
    file.write_all(&header).expect("write header");

    let bytes: Vec<u8> = frames.iter().flat_map(|s| s.to_le_bytes()).collect();
    file.write_all(&bytes).expect("write samples");

    eprintln!("wrote {} ({:.1} MB)", out.display(), (data_len as f64) / 1e6);
}
