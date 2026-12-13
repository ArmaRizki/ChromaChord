//! Bar grid and meter inference from chord changes.
//!
//! The chord decoder returns timed segments but has no opinion about rhythm:
//! it knows a chord started at 4.02 s, not that 4.02 s is a downbeat. This
//! crate supplies the missing grid, using only the change times.
//!
//! ```text
//! change times -> tempo/meter search -> bar grid -> per-bar chords
//! ```
//!
//! The search scores every (beat period, meter) hypothesis in 50..200 BPM on
//! three terms: do the changes land on strong positions, is the tempo
//! plausible, and do the chords last about a bar. `3/4` and `4/4` are the only
//! meters, matching the original app's contract.
//!
//! This is deliberately a heuristic. Chord changes alone cannot separate, say,
//! 4/4 at 160 BPM from 3/4 at 120 BPM: both put a change every 1.5 s. The
//! chosen reading is the one that is most consistent with the change times,
//! with 4/4 as the default when the evidence is thin.

mod bars;
mod estimate;

use serde::{Deserialize, Serialize};

/// A change within this fraction of a beat of a beat line is notated on the
/// line. Real change times come from the decoder and carry 20..80 ms of
/// jitter; a chord chart should show the bar line, not a 30 ms sliver.
///
/// This is the one snapping rule in the crate: the bar builder and the engine's
/// segment list both call [`snap_time`], so a change and its bar line cannot
/// disagree.
pub(crate) const SNAP_TOLERANCE: f64 = 0.2;

/// Move `time` onto the nearest beat line when it is within
/// [`SNAP_TOLERANCE`] of one. `phase` is any instant on the beat grid.
pub(crate) fn snap_time(time: f64, beat: f64, phase: f64) -> f64 {
    if !beat.is_finite() || beat <= 0.0 {
        return time;
    }
    let line = phase + ((time - phase) / beat).round() * beat;
    if (time - line).abs() <= SNAP_TOLERANCE * beat {
        line.max(0.0)
    } else {
        time
    }
}

/// The first beat line strictly after `time`.
pub(crate) fn next_line(time: f64, beat: f64, phase: f64) -> f64 {
    if !beat.is_finite() || beat <= 0.0 {
        return time;
    }
    phase + ((time + 1e-9 - phase) / beat).ceil() * beat
}

/// The two meters the app supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meter {
    /// Three quarter notes per bar.
    ThreeFour,
    /// Four quarter notes per bar.
    FourFour,
}

impl Meter {
    /// Beats per bar.
    pub const fn beats_per_bar(self) -> u8 {
        match self {
            Meter::ThreeFour => 3,
            Meter::FourFour => 4,
        }
    }

    /// Time signature as it is shown to the user, e.g. `"4/4"`.
    pub const fn label(self) -> &'static str {
        match self {
            Meter::ThreeFour => "3/4",
            Meter::FourFour => "4/4",
        }
    }
}

impl Default for Meter {
    fn default() -> Self {
        Meter::FourFour
    }
}

impl Serialize for Meter {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label())
    }
}

impl<'de> serde::Deserialize<'de> for Meter {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let label = String::deserialize(deserializer)?;
        match label.as_str() {
            "3/4" => Ok(Meter::ThreeFour),
            "4/4" => Ok(Meter::FourFour),
            other => Err(serde::de::Error::custom(format!("unknown meter {other:?}"))),
        }
    }
}

/// One chord change: the time a chord starts and its dictionary label.
#[derive(Debug, Clone, Copy)]
pub struct Change<'a> {
    pub time_seconds: f64,
    pub name: &'a str,
}

/// A chord as it appears inside one bar, clipped to that bar.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarChord {
    /// Dictionary label, e.g. `C:min7`.
    pub name: String,
    #[serde(rename = "startSec")]
    pub start_seconds: f64,
    #[serde(rename = "endSec")]
    pub end_seconds: f64,
    /// Fraction of the bar this chord covers, `0..=1`.
    pub share: f64,
}

/// One bar of the grid.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bar {
    /// Position in the bar list, starting at zero.
    pub index: usize,
    #[serde(rename = "startSec")]
    pub start_seconds: f64,
    #[serde(rename = "endSec")]
    pub end_seconds: f64,
    /// Chords that sound in this bar, in time order.
    pub chords: Vec<BarChord>,
    /// The chord covering the largest share of the bar.
    pub primary: Option<String>,
}

/// The inferred grid for one song.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rhythm {
    pub meter: Meter,
    /// Quarter-note tempo.
    pub tempo_bpm: f64,
    pub beat_seconds: f64,
    pub bar_seconds: f64,
    /// Time of the first bar boundary at or after zero. Zero unless the audio
    /// starts part-way into a bar.
    #[serde(rename = "firstDownbeatSec")]
    pub first_downbeat_seconds: f64,
    /// Fraction of changes within 15 % of a beat.
    pub beat_fit: f64,
    /// Fraction of changes on a strong position: a bar line, or the half-bar
    /// in 4/4.
    pub bar_fit: f64,
    pub bars: Vec<Bar>,
}

impl Rhythm {
    /// The notated start for a chord change: on the nearest beat line when it
    /// is close enough, otherwise unchanged.
    pub fn snap_time(&self, time: f64) -> f64 {
        snap_time(time, self.beat_seconds, self.first_downbeat_seconds)
    }

    /// The first beat line after `time`. Used when two changes would land on
    /// the same line and the later one has to move on to the next.
    pub fn next_beat_after(&self, time: f64) -> f64 {
        next_line(time, self.beat_seconds, self.first_downbeat_seconds)
    }
}

/// Infer the bar grid and meter from chord change times.
///
/// `changes` need not be sorted; changes outside `0..=duration_seconds` are
/// ignored. Fewer than two changes (or no audio) yields the default 4/4 grid
/// at 120 BPM, so callers always get usable bars.
pub fn infer(changes: &[Change<'_>], duration_seconds: f64) -> Rhythm {
    let duration = if duration_seconds.is_finite() && duration_seconds > 0.0 {
        duration_seconds
    } else {
        0.0
    };

    let mut sorted: Vec<(f64, &str)> = changes
        .iter()
        .filter(|c| {
            c.time_seconds.is_finite() && c.time_seconds >= 0.0 && c.time_seconds <= duration + 1e-6
        })
        .map(|c| (c.time_seconds, c.name))
        .collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Two changes at the same instant describe one event, not two.
    sorted.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);

    let times: Vec<f64> = sorted.iter().map(|(t, _)| *t).collect();
    let grid = estimate::grid(&times, duration);
    let bars = bars::build(&sorted, duration, &grid);

    Rhythm {
        meter: grid.meter,
        tempo_bpm: 60.0 / grid.beat_seconds,
        beat_seconds: grid.beat_seconds,
        bar_seconds: grid.bar_seconds,
        first_downbeat_seconds: grid.first_downbeat(),
        beat_fit: grid.beat_fit,
        bar_fit: grid.bar_fit,
        bars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_labels_are_fractions() {
        assert_eq!(Meter::ThreeFour.label(), "3/4");
        assert_eq!(Meter::FourFour.label(), "4/4");
        assert_eq!(Meter::ThreeFour.beats_per_bar(), 3);
        assert_eq!(Meter::FourFour.beats_per_bar(), 4);
        assert_eq!(Meter::default(), Meter::FourFour);
    }

    #[test]
    fn meter_serializes_as_its_label() {
        assert_eq!(serde_json::to_string(&Meter::FourFour).unwrap(), "\"4/4\"");
        assert_eq!(serde_json::to_string(&Meter::ThreeFour).unwrap(), "\"3/4\"");
    }
}
