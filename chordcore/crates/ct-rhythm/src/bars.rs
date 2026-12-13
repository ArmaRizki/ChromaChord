//! Bar construction: turn a grid plus chord segments into per-bar chords.
//!
//! Bars tile the audio from zero to the end. A bar that starts before zero
//! (the song begins part-way into a bar) is clipped, and the final bar is
//! clipped to the audio length, so `bars[0].start == 0` and
//! `bars.last().end == duration` hold for any non-empty result.

use crate::estimate::Grid;
use crate::{Bar, BarChord, next_line, snap_time};

/// Hard ceiling on generated bars, so a bogus duration cannot exhaust memory.
const MAX_BARS: usize = 1_000_000;

/// A remainder smaller than this fraction of a bar is absorbed by the last
/// full bar instead of becoming a sliver bar of its own.
const MIN_TAIL_SHARE: f64 = 0.25;

pub(crate) fn build(changes: &[(f64, &str)], duration: f64, grid: &Grid) -> Vec<Bar> {
    if duration <= 0.0 {
        return Vec::new();
    }

    let bar = grid.bar_seconds;
    if !bar.is_finite() || bar <= 0.0 {
        return Vec::new();
    }
    let beats = grid.meter.beats_per_bar() as usize;

    // Notation rounds a change to the nearest beat line when it is close, so a
    // chord change 30 ms before a downbeat still owns the whole bar.
    let mut starts: Vec<(f64, &str)> = Vec::with_capacity(changes.len());
    for (start, name) in changes {
        let chosen = match starts.last() {
            // Two changes cannot share a line. Keep the later raw time, and
            // push it to the next line if it would not even advance.
            Some((previous, _)) => {
                let snapped = snap_time(*start, grid.beat_seconds, grid.grid_start);
                if snapped > previous + 1e-9 {
                    snapped
                } else {
                    let beat = grid.beat_seconds;
                    let next = next_line(*previous, beat, grid.grid_start);
                    (*start).max(next)
                }
            }
            None => snap_time(*start, grid.beat_seconds, grid.grid_start),
        };
        if chosen <= duration + 1e-9 {
            starts.push((chosen.max(0.0), name));
        }
    }

    // Each change owns the time until the next one; the last owns the tail.
    let mut segments: Vec<(f64, f64, &str)> = Vec::with_capacity(starts.len());
    for (index, (start, name)) in starts.iter().enumerate() {
        let end = starts
            .get(index + 1)
            .map(|(next, _)| *next)
            .unwrap_or(duration)
            .min(duration);
        if end > *start + 1e-9 {
            segments.push((*start, end, name));
        }
    }

    let span = duration - grid.grid_start;
    if !span.is_finite() || span <= 0.0 {
        return Vec::new();
    }

    // The last bar absorbs the leftover of a constant-period grid. Without
    // this, a period 0.001 % short of the true one leaves a two-millisecond
    // stub bar at the end of a five-minute song.
    let full = (span / bar).floor();
    let tail = span - full * bar;
    let slots = if full >= 1.0 && tail < MIN_TAIL_SHARE * bar {
        full
    } else {
        full + 1.0
    };
    let slots = (slots as usize).min(MAX_BARS);
    let capped = (slots as f64) < full;

    // Bar lines come from the beat grid, not from `slot * bar_seconds`. A
    // change snapped to a downbeat lands on `grid_start + k * beat`, and with
    // `beat = bar / 4` the two products can differ in the last bit. Using one
    // expression for both makes every bar line bit-identical to the change that
    // sits on it, so bars tile exactly and no bar holds a zero-length fragment
    // of the chord that starts on its next line.
    let line = |slot: usize| grid.grid_start + (slot * beats) as f64 * grid.beat_seconds;

    let mut bars = Vec::with_capacity(slots);
    let mut cursor = 0usize;

    for slot in 0..slots {
        let raw_start = line(slot);
        let start = raw_start.max(0.0);
        // The final bar runs to the end of the audio, absorbing the remainder.
        let end = if slot + 1 == slots && !capped {
            duration
        } else {
            line(slot + 1).min(duration)
        };
        if end - start <= 1e-9 {
            continue;
        }

        // Skip segments that finished before this bar. The cursor never
        // rewinds, so the scan is linear over the whole song.
        while cursor < segments.len() && segments[cursor].1 <= start + 1e-9 {
            cursor += 1;
        }

        let mut chords = Vec::new();
        let mut index = cursor;
        while index < segments.len() && segments[index].0 < end - 1e-9 {
            let (seg_start, seg_end, name) = segments[index];
            let from = seg_start.max(start);
            let to = seg_end.min(end);
            if to > from + 1e-9 {
                chords.push(BarChord {
                    name: name.to_string(),
                    start_seconds: from,
                    end_seconds: to,
                    share: (to - from) / (end - start),
                });
            }
            index += 1;
        }

        let primary = {
            let mut primary: Option<&str> = None;
            let mut best = f64::NEG_INFINITY;
            for chord in &chords {
                if chord.share > best {
                    best = chord.share;
                    primary = Some(chord.name.as_str());
                }
            }
            primary.map(str::to_owned)
        };

        bars.push(Bar {
            index: bars.len(),
            start_seconds: start,
            end_seconds: end,
            chords,
            primary,
        });
    }

    bars
}
