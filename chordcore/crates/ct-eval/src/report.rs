//! Aggregation and before/after comparison.
//!
//! A number for one song says very little. The report exists so that two runs
//! can be subtracted: same corpus, one change, and every metric reports its
//! delta in percentage points. A change that only helps one track and hurts ten
//! is visible immediately.

use crate::metrics::{BoundaryScore, FrameScore, TrackScore};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One scored track, as it appears in a report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackResult {
    pub id: String,
    /// Seconds of audio actually analysed.
    pub seconds: f64,
    pub score: TrackScore,
    pub frames: usize,
    pub tuning: f64,
    pub inference_ms: f64,
    pub decode_ms: f64,
    pub reference_source: String,
}

/// Corpus-wide numbers.
///
/// Frame accuracies are pooled by frame, not averaged per track: a 30 s clip
/// should not weigh as much as a 5-minute song.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Aggregate {
    pub tracks: usize,
    pub seconds: f64,
    pub labelled_frames: usize,
    pub root: f64,
    pub majmin: f64,
    pub seventh: f64,
    pub full: f64,
    /// Major/minor accuracy far from any reference change.
    pub majmin_steady: f64,
    /// Micro-averaged boundary agreement.
    pub boundaries: BoundaryScore,
    pub segments_per_minute: f64,
    pub median_segment_sec: f64,
    pub flicker_per_minute: f64,
    pub no_chord_share_pred: f64,
    pub no_chord_share_ref: f64,
    pub inference_ms_per_minute: f64,
    pub decode_ms_per_minute: f64,
}

/// A full run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub corpus: String,
    /// Free text naming what produced the run (decoder config, build, date).
    pub label: String,
    pub tracks: Vec<TrackResult>,
    pub aggregate: Aggregate,
}

impl Report {
    /// Build a report from scored tracks.
    pub fn new(corpus: impl Into<String>, label: impl Into<String>, tracks: Vec<TrackResult>) -> Report {
        let aggregate = aggregate(&tracks);
        Report {
            corpus: corpus.into(),
            label: label.into(),
            tracks,
            aggregate,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
    }

    pub fn from_json(text: &str) -> Result<Report, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Compare this run against a baseline.
    pub fn compare(&self, baseline: &Report) -> Comparison {
        let mut deltas: BTreeMap<String, f64> = BTreeMap::new();
        let a = &self.aggregate;
        let b = &baseline.aggregate;
        for (name, now, before) in [
            ("root", a.root, b.root),
            ("majmin", a.majmin, b.majmin),
            ("seventh", a.seventh, b.seventh),
            ("full", a.full, b.full),
            ("boundary_precision", a.boundaries.precision, b.boundaries.precision),
            ("boundary_recall", a.boundaries.recall, b.boundaries.recall),
            ("boundary_f", a.boundaries.f, b.boundaries.f),
            ("segments_per_minute", a.segments_per_minute, b.segments_per_minute),
            ("flicker_per_minute", a.flicker_per_minute, b.flicker_per_minute),
            ("median_segment_sec", a.median_segment_sec, b.median_segment_sec),
            ("no_chord_share_pred", a.no_chord_share_pred, b.no_chord_share_pred),
        ] {
            deltas.insert(name.to_string(), now - before);
        }

        let by_id: BTreeMap<&str, &TrackResult> =
            baseline.tracks.iter().map(|t| (t.id.as_str(), t)).collect();
        let mut improved = Vec::new();
        let mut regressed = Vec::new();
        for track in &self.tracks {
            let Some(before) = by_id.get(track.id.as_str()) else {
                continue;
            };
            let delta = track.score.frames.majmin - before.score.frames.majmin;
            if delta > 0.02 {
                improved.push((track.id.clone(), delta));
            } else if delta < -0.02 {
                regressed.push((track.id.clone(), delta));
            }
        }

        Comparison {
            baseline_label: baseline.label.clone(),
            current_label: self.label.clone(),
            baseline: baseline.aggregate.clone(),
            current: self.aggregate.clone(),
            deltas,
            improved,
            regressed,
        }
    }
}

fn aggregate(tracks: &[TrackResult]) -> Aggregate {
    let mut out = Aggregate {
        tracks: tracks.len(),
        ..Aggregate::default()
    };
    let mut labelled = 0usize;
    let mut hits = [0.0f64; 4];
    let mut steady_labelled = 0usize;
    let mut steady_hits = 0.0f64;
    let mut boundary_ref = 0usize;
    let mut boundary_pred = 0usize;
    let mut boundary_matched = 0usize;
    let mut boundary_signed = 0.0f64;
    let mut boundary_absolute = 0.0f64;
    let mut segments_per_minute = 0.0;
    let mut flicker = 0.0;
    let mut median_sum = 0.0;
    let mut no_chord_pred = 0.0;
    let mut no_chord_ref = 0.0;
    let mut inference = 0.0;
    let mut decode = 0.0;
    let mut minutes = 0.0;

    for track in tracks {
        let frames = &track.score.frames;
        labelled += frames.labelled;
        hits[0] += frames.root * frames.labelled as f64;
        hits[1] += frames.majmin * frames.labelled as f64;
        hits[2] += frames.seventh * frames.labelled as f64;
        hits[3] += frames.full * frames.labelled as f64;
        steady_labelled += frames.steady_labelled;
        steady_hits += frames.majmin_steady * frames.steady_labelled as f64;

        boundary_ref += track.score.boundaries.reference;
        boundary_pred += track.score.boundaries.predicted;
        boundary_matched += track.score.boundaries.matched;
        boundary_signed += track.score.boundaries.mean_offset_sec * track.score.boundaries.matched as f64;
        boundary_absolute +=
            track.score.boundaries.mean_abs_offset_sec * track.score.boundaries.matched as f64;

        let track_minutes = (track.seconds / 60.0).max(1e-9);
        minutes += track_minutes;
        segments_per_minute += track.score.segments_per_minute * track_minutes;
        flicker += track.score.flicker_per_minute * track_minutes;
        median_sum += track.score.median_segment_sec;
        no_chord_pred += track.score.no_chord_share_pred * track.seconds;
        no_chord_ref += track.score.no_chord_share_ref * track.seconds;
        inference += track.inference_ms;
        decode += track.decode_ms;
        out.seconds += track.seconds;
    }

    out.labelled_frames = labelled;
    if labelled > 0 {
        let n = labelled as f64;
        out.root = hits[0] / n;
        out.majmin = hits[1] / n;
        out.seventh = hits[2] / n;
        out.full = hits[3] / n;
    }
    if steady_labelled > 0 {
        out.majmin_steady = steady_hits / steady_labelled as f64;
    }

    let precision = if boundary_pred == 0 {
        0.0
    } else {
        boundary_matched as f64 / boundary_pred as f64
    };
    let recall = if boundary_ref == 0 {
        0.0
    } else {
        boundary_matched as f64 / boundary_ref as f64
    };
    let f = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    out.boundaries = BoundaryScore {
        tolerance_sec: crate::metrics::BOUNDARY_TOLERANCE,
        reference: boundary_ref,
        predicted: boundary_pred,
        matched: boundary_matched,
        precision,
        recall,
        f,
        mean_offset_sec: if boundary_matched > 0 {
            boundary_signed / boundary_matched as f64
        } else {
            0.0
        },
        mean_abs_offset_sec: if boundary_matched > 0 {
            boundary_absolute / boundary_matched as f64
        } else {
            0.0
        },
    };

    if minutes > 0.0 {
        out.segments_per_minute = segments_per_minute / minutes;
        out.flicker_per_minute = flicker / minutes;
        out.inference_ms_per_minute = inference / minutes;
        out.decode_ms_per_minute = decode / minutes;
    }
    if !tracks.is_empty() {
        out.median_segment_sec = median_sum / tracks.len() as f64;
    }
    if out.seconds > 0.0 {
        out.no_chord_share_pred = no_chord_pred / out.seconds;
        out.no_chord_share_ref = no_chord_ref / out.seconds;
    }
    out
}

/// What changed between two runs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comparison {
    pub baseline_label: String,
    pub current_label: String,
    pub baseline: Aggregate,
    pub current: Aggregate,
    /// Percentage points for the accuracy metrics, plain differences otherwise.
    pub deltas: BTreeMap<String, f64>,
    /// Tracks whose major/minor frame accuracy moved by more than 2 points.
    pub improved: Vec<(String, f64)>,
    pub regressed: Vec<(String, f64)>,
}

impl Comparison {
    /// One line per metric, in a fixed order.
    pub fn lines(&self) -> Vec<String> {
        self.deltas
            .iter()
            .map(|(name, delta)| {
                let unit = match name.as_str() {
                    "segments_per_minute" | "flicker_per_minute" | "median_segment_sec" => "",
                    _ => " pp",
                };
                format!("{name:<22} {delta:+8.4}{unit}")
            })
            .collect()
    }
}

impl std::fmt::Display for Comparison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "baseline: {}", self.baseline_label)?;
        writeln!(f, "current:  {}", self.current_label)?;
        writeln!(f)?;
        for line in self.lines() {
            writeln!(f, "{line}")?;
        }
        if !self.regressed.is_empty() {
            writeln!(f, "\nregressed ({})", self.regressed.len())?;
            for (id, delta) in &self.regressed {
                writeln!(f, "  {id:<40} {delta:+7.4}")?;
            }
        }
        if !self.improved.is_empty() {
            writeln!(f, "\nimproved ({})", self.improved.len())?;
            for (id, delta) in &self.improved {
                writeln!(f, "  {id:<40} {delta:+7.4}")?;
            }
        }
        Ok(())
    }
}

/// A `FrameScore` with nothing measured, used by tests.
pub fn empty_frames() -> FrameScore {
    FrameScore::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, labelled: usize, majmin: f64) -> TrackResult {
        TrackResult {
            id: id.into(),
            seconds: 60.0,
            score: TrackScore {
                frames: FrameScore {
                    frames: labelled,
                    labelled,
                    root: majmin,
                    majmin,
                    seventh: majmin,
                    full: majmin,
                    majmin_steady: majmin,
                    steady_labelled: labelled,
                },
                reference_segments: 10,
                predicted_segments: 10,
                ..TrackScore::default()
            },
            frames: labelled,
            tuning: 0.0,
            inference_ms: 10.0,
            decode_ms: 1.0,
            reference_source: "lab".into(),
        }
    }

    #[test]
    fn frames_are_pooled_not_averaged_per_track() {
        // A perfect 5 s clip and a half-right 55 s song: the aggregate must
        // follow the frames, so 0.5 * 55/(60) is not the answer.
        let mut short = track("short", 100, 1.0);
        short.seconds = 5.0;
        let mut long = track("long", 1100, 0.5);
        long.seconds = 55.0;
        let report = Report::new("test", "run", vec![short, long]);
        assert!((report.aggregate.majmin - (100.0 + 550.0) / 1200.0).abs() < 1e-12);
    }

    #[test]
    fn a_delta_is_signed_and_in_points() {
        let before = Report::new("t", "base", vec![track("a", 100, 0.70)]);
        let after = Report::new("t", "trial", vec![track("a", 100, 0.74)]);
        let comparison = after.compare(&before);
        let majmin = comparison.deltas["majmin"];
        assert!((majmin - 0.04).abs() < 1e-12);
        assert_eq!(comparison.improved.len(), 1);
        assert!(comparison.regressed.is_empty());
    }

    #[test]
    fn a_report_survives_json() {
        let report = Report::new("t", "base", vec![track("a", 100, 0.7)]);
        let text = report.to_json();
        let again = Report::from_json(&text).expect("parses");
        assert_eq!(again.aggregate.majmin, report.aggregate.majmin);
        assert_eq!(again.tracks.len(), 1);
    }
}
