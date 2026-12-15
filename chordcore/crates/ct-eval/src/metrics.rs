//! Frame accuracy and segment-boundary metrics.
//!
//! Everything here is a pure function of two timelines, so a wrong number can
//! be reproduced from a five-line test instead of a whole song. The frame grid
//! is deliberately coarse (50 ms by default): chord labels are not meaningful at
//! the CQT hop of 23 ms, and a coarse grid keeps the numbers stable when a
//! decoder moves a boundary by one frame.

use crate::chord::{Chord, Granularity};
use crate::lab::Span;

/// Accuracy over a frame grid, at each granularity.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct FrameScore {
    /// Grid positions evaluated (all of them, labelled or not).
    pub frames: usize,
    /// Positions where the reference actually says something.
    pub labelled: usize,
    pub root: f64,
    pub majmin: f64,
    pub seventh: f64,
    pub full: f64,
    /// Major/minor accuracy on frames at least [`STEADY_EXCLUSION`] seconds from
    /// any reference change. Comparing this with `majmin` separates "the decoder
    /// hears a different chord" from "the decoder hears the right chord a little
    /// late", which need different fixes.
    pub majmin_steady: f64,
    /// Agreed reference frames that `majmin_steady` is measured on.
    pub steady_labelled: usize,
}

/// Agreement between two sets of chord-change times.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct BoundaryScore {
    pub tolerance_sec: f64,
    pub reference: usize,
    pub predicted: usize,
    pub matched: usize,
    pub precision: f64,
    pub recall: f64,
    pub f: f64,
    /// Mean signed distance `predicted - reference` over matched pairs, in
    /// seconds. Positive means the chart changes late, which is what a switch
    /// penalty is expected to cause.
    pub mean_offset_sec: f64,
    /// Mean absolute distance over matched pairs, in seconds.
    pub mean_abs_offset_sec: f64,
}

/// Everything measured for one track.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct TrackScore {
    pub frames: FrameScore,
    pub boundaries: BoundaryScore,
    pub reference_segments: usize,
    pub predicted_segments: usize,
    /// Predicted segments per minute of analysed audio.
    pub segments_per_minute: f64,
    pub median_segment_sec: f64,
    /// Predicted segments shorter than `short_sec`, per minute. A decoder that
    /// stutters between two candidates shows up here long before it shows up in
    /// frame accuracy.
    pub flicker_per_minute: f64,
    pub short_sec: f64,
    pub no_chord_share_pred: f64,
    pub no_chord_share_ref: f64,
}

/// Default frame grid.
pub const FRAME_STEP: f64 = 0.05;
/// Tolerance for calling two change times the same boundary.
pub const BOUNDARY_TOLERANCE: f64 = 0.5;
/// A segment shorter than this is "flicker".
pub const SHORT_SEGMENT: f64 = 0.3;
/// Frames this close to a reference change are left out of the steady-state
/// accuracy, so a boundary placed a frame late cannot look like a wrong chord.
pub const STEADY_EXCLUSION: f64 = 0.25;

/// Chord sounding at `t`, or `None` when the reference is silent about it.
pub fn chord_at(spans: &[Span], t: f64) -> Option<Chord> {
    if spans.is_empty() {
        return None;
    }
    // Spans are sorted by start; the candidate is the last one starting at or
    // before `t`.
    let idx = spans.partition_point(|s| s.start <= t);
    if idx == 0 {
        return None;
    }
    let span = &spans[idx - 1];
    if t >= span.end {
        return None;
    }
    span.chord
}

/// Score `predicted` against `reference` over `[0, seconds)`.
pub fn score(
    reference: &[Span],
    predicted: &[Span],
    seconds: f64,
    step: f64,
) -> TrackScore {
    let reference_changes = changes(reference, seconds);
    let predicted_changes = changes(predicted, seconds);
    let frames = frame_score(reference, predicted, &reference_changes, seconds, step);
    let boundaries = boundary_score(
        &reference_changes,
        &predicted_changes,
        BOUNDARY_TOLERANCE,
    );
    let durations: Vec<f64> = predicted
        .iter()
        .filter(|s| s.end > s.start && s.start < seconds)
        .map(|s| (s.end.min(seconds) - s.start).max(0.0))
        .collect();
    let mut sorted = durations.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = if sorted.is_empty() {
        0.0
    } else {
        sorted[sorted.len() / 2]
    };
    let minutes = (seconds / 60.0).max(1e-9);
    let flicker = durations.iter().filter(|d| **d < SHORT_SEGMENT).count() as f64 / minutes;

    TrackScore {
        frames,
        boundaries,
        reference_segments: reference.len(),
        predicted_segments: predicted.len(),
        segments_per_minute: durations.len() as f64 / minutes,
        median_segment_sec: median,
        flicker_per_minute: flicker,
        short_sec: SHORT_SEGMENT,
        no_chord_share_pred: no_chord_share(predicted, seconds),
        no_chord_share_ref: no_chord_share(reference, seconds),
    }
}

fn frame_score(
    reference: &[Span],
    predicted: &[Span],
    reference_changes: &[f64],
    seconds: f64,
    step: f64,
) -> FrameScore {
    let mut out = FrameScore::default();
    if seconds <= 0.0 || step <= 0.0 {
        return out;
    }
    let grid = (seconds / step).ceil() as usize;
    let mut hits = [0usize; 4];
    let mut labelled = 0usize;
    let mut steady_labelled = 0usize;
    let mut steady_hits = 0usize;
    for i in 0..grid {
        let t = (i as f64 + 0.5) * step;
        out.frames += 1;
        let Some(reference_chord) = chord_at(reference, t) else {
            continue;
        };
        labelled += 1;

        // Distance to the nearest reference change, for the steady-state split.
        // A frame exactly on a change is at distance zero.
        let nearest = reference_changes
            .binary_search_by(|c| c.partial_cmp(&t).unwrap_or(std::cmp::Ordering::Less))
            .map(|_| 0.0)
            .unwrap_or_else(|i| {
                let before = i.checked_sub(1).map(|j| t - reference_changes[j]);
                let after = reference_changes.get(i).map(|c| c - t);
                match (before, after) {
                    (Some(a), Some(b)) => a.min(b),
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => f64::INFINITY,
                }
            });
        let steady = nearest >= STEADY_EXCLUSION;

        let predicted_chord = chord_at(predicted, t);
        let Some(predicted_chord) = predicted_chord else {
            continue;
        };
        for (slot, granularity) in [
            Granularity::Root,
            Granularity::MajMin,
            Granularity::Seventh,
            Granularity::Full,
        ]
        .into_iter()
        .enumerate()
        {
            let agrees = reference_chord.agrees_with(&predicted_chord, granularity);
            if agrees {
                hits[slot] += 1;
            }
            if slot == 1 && steady {
                steady_labelled += 1;
                if agrees {
                    steady_hits += 1;
                }
            }
        }
    }
    out.labelled = labelled;
    out.steady_labelled = steady_labelled;
    if labelled > 0 {
        let n = labelled as f64;
        out.root = hits[0] as f64 / n;
        out.majmin = hits[1] as f64 / n;
        out.seventh = hits[2] as f64 / n;
        out.full = hits[3] as f64 / n;
    }
    if steady_labelled > 0 {
        out.majmin_steady = steady_hits as f64 / steady_labelled as f64;
    }
    out
}

/// Change times: the start of every span whose chord differs from the one
/// before it, ignoring the very start of the track.
pub fn changes(spans: &[Span], seconds: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut previous: Option<Chord> = None;
    for span in spans {
        if span.start < 0.0 || span.start >= seconds {
            continue;
        }
        let this = span.chord;
        let changed = match (previous, this) {
            (Some(a), Some(b)) => a != b,
            (Some(_), None) => false,
            (None, _) => span.start > 0.0,
        };
        if changed {
            out.push(span.start);
        }
        if this.is_some() {
            previous = this;
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    out
}

fn boundary_score(reference: &[f64], predicted: &[f64], tolerance: f64) -> BoundaryScore {
    let mut matched = 0usize;
    let mut used = vec![false; predicted.len()];
    let mut signed = 0.0f64;
    let mut absolute = 0.0f64;
    for r in reference {
        let mut best: Option<(usize, f64)> = None;
        for (i, p) in predicted.iter().enumerate() {
            if used[i] {
                continue;
            }
            let distance = (p - r).abs();
            if distance <= tolerance && best.map(|(_, d)| distance < d).unwrap_or(true) {
                best = Some((i, distance));
            }
        }
        if let Some((i, distance)) = best {
            used[i] = true;
            matched += 1;
            signed += predicted[i] - r;
            absolute += distance;
        }
    }
    let precision = if predicted.is_empty() {
        0.0
    } else {
        matched as f64 / predicted.len() as f64
    };
    let recall = if reference.is_empty() {
        0.0
    } else {
        matched as f64 / reference.len() as f64
    };
    let f = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    let (mean_offset, mean_abs_offset) = if matched > 0 {
        (signed / matched as f64, absolute / matched as f64)
    } else {
        (0.0, 0.0)
    };
    BoundaryScore {
        tolerance_sec: tolerance,
        reference: reference.len(),
        predicted: predicted.len(),
        matched,
        precision,
        recall,
        f,
        mean_offset_sec: mean_offset,
        mean_abs_offset_sec: mean_abs_offset,
    }
}

fn no_chord_share(spans: &[Span], seconds: f64) -> f64 {
    if seconds <= 0.0 {
        return 0.0;
    }
    let none: f64 = spans
        .iter()
        .filter(|s| s.chord == Some(Chord::NONE))
        .map(|s| (s.end.min(seconds) - s.start.max(0.0)).max(0.0))
        .sum();
    none / seconds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::parse_lab;

    fn chord(name: &str) -> Chord {
        Chord::parse(name).unwrap()
    }

    #[test]
    fn a_right_root_with_a_wrong_seventh_is_only_a_seventh_error() {
        let reference = parse_lab("0 2 C:maj\n2 4 A:min\n");
        let predicted = parse_lab("0 2 C:maj7\n2 4 A:min\n");
        let score = score(&reference, &predicted, 4.0, 0.5);

        assert_eq!(score.frames.frames, 8);
        assert_eq!(score.frames.labelled, 8);
        assert_eq!(score.frames.root, 1.0);
        assert_eq!(score.frames.majmin, 1.0);
        assert!(
            (score.frames.seventh - 0.5).abs() < 1e-12,
            "only the C:maj frames lose the seventh: {}",
            score.frames.seventh
        );
        assert!((score.frames.full - 0.5).abs() < 1e-12);
        assert_eq!(score.boundaries.f, 1.0, "the change at 2 s is exact");
    }

    #[test]
    fn a_wrong_triad_is_a_majmin_error_but_still_the_right_root() {
        let reference = parse_lab("0 2 C:maj\n");
        let predicted = parse_lab("0 2 C:min\n");
        let score = score(&reference, &predicted, 2.0, 0.5);
        assert_eq!(score.frames.root, 1.0);
        assert_eq!(score.frames.majmin, 0.0);
        assert_eq!(score.frames.seventh, 1.0, "both have no seventh");
    }

    #[test]
    fn unlabelled_reference_time_is_not_counted_against_the_decoder() {
        let reference = parse_lab("0 1 ???\n1 2 C:maj\n");
        let predicted = parse_lab("0 2 C:maj\n");
        let score = score(&reference, &predicted, 2.0, 0.5);
        assert_eq!(score.frames.frames, 4);
        assert_eq!(score.frames.labelled, 2, "only the labelled half counts");
        assert_eq!(score.frames.full, 1.0);
    }

    #[test]
    fn boundaries_are_matched_within_the_tolerance() {
        let reference = [1.0, 2.0, 3.0];
        let predicted = [1.05, 2.45, 3.0];
        let score = boundary_score(&reference, &predicted, 0.5);
        assert_eq!(score.matched, 3, "2.45 is 0.45 s away, still inside 0.5");
        assert_eq!(score.f, 1.0);

        let far = boundary_score(&reference, &[1.0, 2.9, 3.0], 0.5);
        assert_eq!(far.matched, 2);
        assert!((far.recall - 2.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn a_boundary_is_matched_once() {
        let score = boundary_score(&[1.0, 1.1], &[1.05], 0.5);
        assert_eq!(score.matched, 1);
        assert_eq!(score.precision, 1.0);
        assert_eq!(score.recall, 0.5);
    }

    #[test]
    fn changes_ignore_the_start_and_repeats() {
        let spans = parse_lab("0 1 C:maj\n1 2 C:maj\n2 3 A:min\n");
        let found = changes(&spans, 3.0);
        assert_eq!(found, vec![2.0]);
    }

    #[test]
    fn no_chord_is_measured_as_time_not_as_a_miss() {
        let reference = parse_lab("0 1 N\n1 2 C:maj\n");
        let predicted = parse_lab("0 2 C:maj\n");
        let score = score(&reference, &predicted, 2.0, 0.5);
        assert!((score.no_chord_share_ref - 0.5).abs() < 1e-12);
        assert_eq!(score.no_chord_share_pred, 0.0);
        assert!((score.frames.full - 0.5).abs() < 1e-12);
        assert_eq!(chord("N"), Chord::NONE);
    }

    #[test]
    fn flicker_is_counted_per_minute() {
        // 60 s of audio, two very short segments.
        let predicted = parse_lab("0 30 C:maj\n30 30.1 C:min\n30.1 60 A:min\n");
        let score = score(&[], &predicted, 60.0, 0.5);
        assert_eq!(score.flicker_per_minute, 1.0);
        assert_eq!(score.segments_per_minute, 3.0);
    }
}
