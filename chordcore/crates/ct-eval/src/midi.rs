//! Chord labels derived from MIDI note content.
//!
//! The evaluation corpus is rendered from MIDI (Lakh MIDI, CC BY 4.0), so the
//! reference harmony has to come from the notes themselves. This module reads a
//! `.mid`, works out which pitches sound at each instant, and names the chord
//! whose template explains them with the fewest unexplained notes.
//!
//! It is a labelling heuristic, not a transcription: the doc comment on
//! [`classify`] states the rules. Two consequences are deliberate:
//!
//! * a moment with fewer than two sounding pitches is *unlabelled*, so a drum
//!   fill or a single held note cannot be scored as a wrong chord;
//! * an inversion keeps its bass, because the lowest sounding note is part of
//!   what the model is asked to predict.
//!
//! The result is written in the same `.lab` timeline the harness reads for
//! hand-written references, so both sources take one code path.

use crate::chord::Chord;
use crate::lab::Span;
use midly::{MidiMessage, Smf, Timing, TrackEventKind};

/// Errors from reading a MIDI file.
#[derive(Debug)]
pub enum MidiError {
    Io(std::io::Error),
    Parse(midly::Error),
    Empty,
}

impl std::fmt::Display for MidiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MidiError::Io(e) => write!(f, "{e}"),
            MidiError::Parse(e) => write!(f, "midi: {e}"),
            MidiError::Empty => write!(f, "midi file has no notes"),
        }
    }
}

impl std::error::Error for MidiError {}

impl From<std::io::Error> for MidiError {
    fn from(value: std::io::Error) -> Self {
        MidiError::Io(value)
    }
}

impl From<midly::Error> for MidiError {
    fn from(value: midly::Error) -> Self {
        MidiError::Parse(value)
    }
}

/// Sampling step when reading the note stream, in seconds.
pub const STEP: f64 = 0.05;

/// Half-width of the majority vote that names a chord, in seconds. Long enough
/// to swallow a walking bass note (anything a quarter-second wide or less loses
/// the vote), short enough to keep a chord that really changes on a half note.
pub const MAJORITY_WINDOW: f64 = 0.25;

/// Runs shorter than this are absorbed into the previous span, in seconds.
/// It sits well above one analysis frame so a passing harmony cannot become a
/// chord, and the final run of a clip is exempt: the audio window ends there,
/// so there is no longer neighbour for it to be "less real" than.
pub const MIN_SPAN: f64 = 0.5;

/// Read a MIDI file into a chord timeline.
pub fn read_midi(path: impl AsRef<std::path::Path>) -> Result<Vec<Span>, MidiError> {
    let bytes = std::fs::read(path)?;
    from_bytes(&bytes)
}

/// Turn MIDI bytes into a chord timeline.
pub fn from_bytes(bytes: &[u8]) -> Result<Vec<Span>, MidiError> {
    let smf = Smf::parse(bytes)?;

    let map = match smf.header.timing {
        Timing::Metrical(t) => SecondsMap::build(&smf, t.as_int().max(1) as f64),
        Timing::Timecode(fps, sub) => SecondsMap::Smpte {
            // SMPTE: ticks per second is fps * subframe, independent of tempo.
            ticks_per_second: fps.as_f32() as f64 * sub.max(1) as f64,
        },
    };

    from_events(&smf, map).ok_or(MidiError::Empty)
}

/// Converting ticks to seconds, honouring tempo changes.
#[derive(Debug, Clone)]
enum SecondsMap {
    Metrical {
        ticks_per_quarter: f64,
        /// `(tick, seconds at that tick, microseconds per quarter)`.
        changes: Vec<(f64, f64, f64)>,
    },
    Smpte {
        ticks_per_second: f64,
    },
}

impl SecondsMap {
    fn build(smf: &Smf, ticks_per_quarter: f64) -> Self {
        let mut changes: Vec<(f64, f64)> = Vec::new();
        for track in &smf.tracks {
            let mut tick = 0u64;
            for event in track {
                tick += event.delta.as_int() as u64;
                if let TrackEventKind::Meta(midly::MetaMessage::Tempo(tempo)) = event.kind {
                    changes.push((tick as f64, tempo.as_int() as f64));
                }
            }
        }
        changes.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        // Walk the tempo changes once, accumulating elapsed seconds.
        let mut resolved: Vec<(f64, f64, f64)> = Vec::new();
        let mut seconds = 0.0;
        let mut last_tick = 0.0;
        let mut last_tempo = 500_000.0;
        resolved.push((0.0, 0.0, last_tempo));
        for (tick, tempo) in changes {
            if tick <= last_tick {
                last_tempo = tempo;
                if let Some(last) = resolved.last_mut() {
                    last.2 = tempo;
                }
                continue;
            }
            seconds += (tick - last_tick) / ticks_per_quarter * (last_tempo / 1_000_000.0);
            last_tick = tick;
            last_tempo = tempo;
            resolved.push((tick, seconds, tempo));
        }

        SecondsMap::Metrical {
            ticks_per_quarter,
            changes: resolved,
        }
    }

    fn seconds(&self, tick: f64) -> f64 {
        match self {
            SecondsMap::Smpte { ticks_per_second } => tick / ticks_per_second.max(1e-9),
            SecondsMap::Metrical {
                ticks_per_quarter,
                changes,
            } => {
                let idx = changes.partition_point(|(t, _, _)| *t <= tick).max(1) - 1;
                let (start_tick, start_seconds, tempo) = changes[idx];
                start_seconds
                    + (tick - start_tick) / ticks_per_quarter.max(1e-9) * (tempo / 1_000_000.0)
            }
        }
    }
}

/// One sounding note.
#[derive(Debug, Clone, Copy)]
struct Note {
    start: f64,
    end: f64,
    key: u8,
}

fn from_events(smf: &Smf, map: SecondsMap) -> Option<Vec<Span>> {
    let mut notes: Vec<Note> = Vec::new();
    for track in &smf.tracks {
        let mut tick = 0u64;
        // Open notes, keyed by (channel, key) so overlapping repeats pair up.
        let mut open: Vec<(u8, u8, f64)> = Vec::new();
        for event in track {
            tick += event.delta.as_int() as u64;
            let TrackEventKind::Midi { channel, message } = event.kind else {
                continue;
            };
            let channel = channel.as_int();
            if channel == 9 {
                continue; // percussion carries no harmony
            }
            match message {
                MidiMessage::NoteOn { key, vel } => {
                    let key = key.as_int();
                    if vel.as_int() == 0 {
                        close_note(&mut open, &mut notes, channel, key, map.seconds(tick as f64));
                    } else {
                        open.push((channel, key, map.seconds(tick as f64)));
                    }
                }
                MidiMessage::NoteOff { key, .. } => {
                    close_note(&mut open, &mut notes, channel, key.as_int(), map.seconds(tick as f64));
                }
                _ => {}
            }
        }
        // Notes left hanging end with the last event.
        let end = map.seconds(tick as f64);
        for (_, key, start) in open {
            if end > start {
                notes.push(Note { start, end, key });
            }
        }
    }

    if notes.is_empty() {
        return None;
    }
    notes.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));

    let total = notes.iter().map(|n| n.end).fold(0.0f64, f64::max);
    let mut samples = Vec::with_capacity((total / STEP) as usize + 1);
    let mut sounding: Vec<&Note> = Vec::new();
    let mut next_note = 0usize;
    let mut t = 0.0;
    while t < total {
        while next_note < notes.len() && notes[next_note].start <= t {
            sounding.push(&notes[next_note]);
            next_note += 1;
        }
        sounding.retain(|n| n.end > t);
        samples.push((t, classify(&sounding)));
        t += STEP;
    }

    Some(spans_from_samples(&samples, total))
}

fn close_note(
    open: &mut Vec<(u8, u8, f64)>,
    notes: &mut Vec<Note>,
    channel: u8,
    key: u8,
    end: f64,
) {
    if let Some(idx) = open.iter().position(|(c, k, _)| *c == channel && *k == key) {
        let (_, key, start) = open.remove(idx);
        if end > start {
            notes.push(Note { start, end, key });
        }
    }
}

/// Pitch classes and bass of what is sounding, or `None` when it is too thin to
/// name.
fn classify(sounding: &[&Note]) -> Option<Chord> {
    if sounding.is_empty() {
        return Some(Chord::NONE);
    }
    let mut pitches: Vec<u8> = sounding.iter().map(|n| n.key).collect();
    pitches.sort_unstable();
    let bass = pitches[0] % 12;
    let mut pcs = [false; 12];
    for key in &pitches {
        pcs[(*key % 12) as usize] = true;
    }
    let count = pcs.iter().filter(|p| **p).count();
    if count < 2 {
        return None;
    }
    let set: Vec<u8> = (0..12u8).filter(|i| pcs[*i as usize]).collect();

    let mut best: Option<(usize, usize, usize, u8, &'static [u8])> = None;
    for root in 0..12u8 {
        let relative: Vec<u8> = set.iter().map(|pc| (pc + 12 - root) % 12).collect();
        for (index, template) in TEMPLATES.iter().enumerate() {
            let missing = template
                .intervals
                .iter()
                .filter(|step| !relative.contains(&(**step % 12)))
                .count();
            let extra = relative
                .iter()
                .filter(|pc| !template.intervals.iter().any(|s| s % 12 == **pc))
                .count();
            let cost = 3 * missing + extra;
            let better = match best {
                None => true,
                Some((best_missing, best_extra, best_index, _, _)) => {
                    (cost, index) < (3 * best_missing + best_extra, best_index)
                }
            };
            if better {
                best = Some((missing, extra, index, root, template.intervals));
            }
        }
    }

    let (missing, _extra, _index, root, intervals) = best?;
    if missing > 1 {
        return None;
    }
    Some(Chord::new(root, intervals, Some(bass)))
}

struct Template {
    intervals: &'static [u8],
}

const TEMPLATES: [Template; 19] = [
    Template { intervals: &[0, 3, 7, 10, 2, 5, 9] }, // min13
    Template { intervals: &[0, 4, 7, 10, 2, 5, 9] }, // 13
    Template { intervals: &[0, 3, 7, 10, 2, 5] },    // min11
    Template { intervals: &[0, 4, 7, 10, 2, 5] },    // 11
    Template { intervals: &[0, 3, 7, 10, 2] },       // min9
    Template { intervals: &[0, 4, 7, 11, 2] },       // maj9
    Template { intervals: &[0, 4, 7, 10, 2] },       // 9
    Template { intervals: &[0, 3, 7, 11] },          // min(maj7)
    Template { intervals: &[0, 3, 7, 10] },          // min7
    Template { intervals: &[0, 4, 7, 11] },          // maj7
    Template { intervals: &[0, 4, 7, 10] },          // 7
    Template { intervals: &[0, 3, 6, 10] },          // hdim7
    Template { intervals: &[0, 3, 6, 9] },           // dim7
    Template { intervals: &[0, 3, 7] },              // min
    Template { intervals: &[0, 4, 7] },              // maj
    Template { intervals: &[0, 3, 6] },              // dim
    Template { intervals: &[0, 4, 8] },              // aug
    Template { intervals: &[0, 5, 7] },              // sus4
    Template { intervals: &[0, 2, 7] },              // sus2
];

/// Compress per-sample labels into spans, dropping runs too short to be a
/// chord the listener would hear.
///
/// Two filters do the work, and both exist because a bass line walks:
///
/// * a majority vote over ±[`MAJORITY_WINDOW`] seconds, so a passing tone in
///   the bass cannot rename the chord for a beat;
/// * a merge of anything still shorter than [`MIN_SPAN`] into a neighbour.
fn spans_from_samples(samples: &[(f64, Option<Chord>)], total: f64) -> Vec<Span> {
    if samples.is_empty() {
        return Vec::new();
    }
    let half = (MAJORITY_WINDOW / STEP).round() as usize;
    let mut smoothed: Vec<Option<Chord>> = Vec::with_capacity(samples.len());
    for i in 0..samples.len() {
        let lo = i.saturating_sub(half);
        let hi = (i + half).min(samples.len() - 1);
        let mut best: Option<(usize, Option<Chord>)> = None;
        for candidate in lo..=hi {
            let chord = samples[candidate].1;
            // Duration in samples, which is what "the chord a listener would
            // name" means when the window is clipped at the ends.
            let count = samples[lo..=hi].iter().filter(|(_, c)| *c == chord).count();
            if best.map(|(b, _)| count > b).unwrap_or(true) {
                best = Some((count, chord));
            }
        }
        smoothed.push(best.map(|(_, c)| c).unwrap_or(None));
    }

    // Build runs from the smoothed labels, then merge anything shorter than
    // MIN_SPAN into its neighbour.
    let mut runs: Vec<(f64, f64, Option<Chord>)> = Vec::new();
    for (index, (time, _)) in samples.iter().enumerate() {
        let end = (time + STEP).min(total);
        let chord = smoothed[index];
        match runs.last_mut() {
            Some(last) if last.2 == chord => last.1 = end,
            _ => runs.push((*time, end, chord)),
        }
    }

    let mut merged: Vec<(f64, f64, Option<Chord>)> = Vec::new();
    let runs_len = runs.len();
    for (index, run) in runs.into_iter().enumerate() {
        let is_last = index + 1 == runs_len;
        if !is_last && run.1 - run.0 < MIN_SPAN {
            match merged.last_mut() {
                Some(last) => last.1 = run.1,
                None => merged.push(run),
            }
        } else {
            merged.push(run);
        }
    }

    // Absorbing a short run can leave two neighbours with the same chord.
    let mut coalesced: Vec<(f64, f64, Option<Chord>)> = Vec::new();
    for run in merged {
        match coalesced.last_mut() {
            Some(last) if last.2 == run.2 => last.1 = run.1,
            _ => coalesced.push(run),
        }
    }

    coalesced
        .into_iter()
        .map(|(start, end, chord)| Span { start, end, chord })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(start: f64, end: f64, key: u8) -> Note {
        Note { start, end, key }
    }

    #[test]
    fn a_major_triad_is_named_from_its_notes() {
        // C4 E4 G4
        let sounding = vec![note(0.0, 1.0, 60), note(0.0, 1.0, 64), note(0.0, 1.0, 67)];
        let refs: Vec<&Note> = sounding.iter().collect();
        let chord = classify(&refs).unwrap();
        assert_eq!(chord, Chord::parse("C:maj").unwrap());
        assert_eq!(chord.bass, None, "C in the bass is not a slash chord");
    }

    #[test]
    fn a_first_inversion_keeps_its_bass() {
        // E4 G4 C5 over an E bass.
        let sounding = vec![note(0.0, 1.0, 64), note(0.0, 1.0, 67), note(0.0, 1.0, 72)];
        let refs: Vec<&Note> = sounding.iter().collect();
        let chord = classify(&refs).unwrap();
        assert_eq!(chord.root, Some(0));
        assert_eq!(chord.bass, Some(4), "E");
    }

    #[test]
    fn an_added_ninth_does_not_break_the_seventh() {
        // C E G Bb D = C9
        let sounding = vec![
            note(0.0, 1.0, 60),
            note(0.0, 1.0, 64),
            note(0.0, 1.0, 67),
            note(0.0, 1.0, 70),
            note(0.0, 1.0, 74),
        ];
        let refs: Vec<&Note> = sounding.iter().collect();
        let chord = classify(&refs).unwrap();
        assert_eq!(chord.root, Some(0));
        assert_eq!(chord.seventh(), Some(10));
        assert!(chord.intervals & (1 << 2) != 0, "the ninth is kept");
    }

    #[test]
    fn silence_is_no_chord_but_one_note_is_unknown() {
        assert_eq!(classify(&[]), Some(Chord::NONE));
        let single = vec![note(0.0, 1.0, 60)];
        let refs: Vec<&Note> = single.iter().collect();
        assert_eq!(classify(&refs), None, "one pitch names no chord");
    }

    #[test]
    fn one_passing_note_is_tolerated() {
        // C E G + F passing tone: still C major, F is not a chord tone.
        let sounding = vec![
            note(0.0, 1.0, 60),
            note(0.0, 1.0, 64),
            note(0.0, 1.0, 67),
            note(0.0, 1.0, 65),
        ];
        let refs: Vec<&Note> = sounding.iter().collect();
        let chord = classify(&refs).unwrap();
        assert_eq!(chord.root, Some(0));
        assert_eq!(chord.third(), Some(4));
    }

    #[test]
    fn runs_shorter_than_a_beat_are_absorbed() {
        let samples = vec![
            (0.00, Some(Chord::parse("C:maj").unwrap())),
            (0.05, Some(Chord::parse("C:maj").unwrap())),
            (0.10, Some(Chord::parse("C:maj").unwrap())),
            (0.15, Some(Chord::parse("C:maj").unwrap())),
            (0.20, Some(Chord::parse("G:maj").unwrap())),
            (0.25, Some(Chord::parse("C:maj").unwrap())),
            (0.30, Some(Chord::parse("C:maj").unwrap())),
            (0.35, Some(Chord::parse("C:maj").unwrap())),
        ];
        let spans = spans_from_samples(&samples, 0.4);
        assert_eq!(spans.len(), 1, "{spans:?}");
        assert_eq!(spans[0].chord, Some(Chord::parse("C:maj").unwrap()));
    }

    /// A one-track MIDI file is easy to write by hand, which keeps this test
    /// independent of any downloaded corpus.
    fn tiny_midi() -> Vec<u8> {
        // header: format 0, one track, 96 ticks per quarter
        let mut bytes = vec![
            b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 0, 96,
        ];
        let mut track: Vec<u8> = Vec::new();
        // tempo 500000 us/qn (120 bpm) at tick 0
        track.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]);
        // C major triad at tick 0, one quarter note long (0.5 s)
        for key in [60u8, 64, 67] {
            track.extend_from_slice(&[0x00, 0x90, key, 100]);
        }
        track.extend_from_slice(&[0x60, 0x80, 60, 0]);
        track.extend_from_slice(&[0x00, 0x80, 64, 0]);
        track.extend_from_slice(&[0x00, 0x80, 67, 0]);
        // A minor triad at tick 192 (1.0 s), one quarter note
        track.extend_from_slice(&[0x60, 0x90, 57, 100]);
        track.extend_from_slice(&[0x00, 0x90, 60, 100]);
        track.extend_from_slice(&[0x00, 0x90, 64, 100]);        track.extend_from_slice(&[0x60, 0x80, 57, 0]);
        track.extend_from_slice(&[0x00, 0x80, 60, 0]);
        track.extend_from_slice(&[0x00, 0x80, 64, 0]);
        track.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&track);
        bytes
    }

    #[test]
    fn a_midi_file_becomes_a_lab_timeline() {
        let spans = from_bytes(&tiny_midi()).expect("midi parses");
        assert!(!spans.is_empty(), "{spans:?}");
        let first = spans[0].chord.expect("first chord");
        assert_eq!(first.root, Some(0));
        assert_eq!(first.third(), Some(4));
        let last = spans.last().unwrap().chord.expect("last chord");
        assert_eq!(last.root, Some(9), "A minor at the end");
        assert_eq!(last.third(), Some(3));
    }
}
