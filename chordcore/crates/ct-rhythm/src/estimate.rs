//! Tempo, meter and phase search over chord change times.
//!
//! Every hypothesis is a pair (beat period, meter). Its score is the product of
//!
//! * `strong`: how well the changes line up with downbeats (or half-bars for
//!   4/4). Computed as the circular concentration of the change times at the
//!   bar period, with the half-bar period allowed at a slightly lower weight,
//!   because a change on beat 3 of a 4/4 bar is common and a change on beat 1
//!   of a 3/4 bar is not.
//! * `tempo_prior`: 50..200 BPM, log-normal around 110 BPM. This is what
//!   breaks the half/double tempo ambiguity that chord-only evidence cannot
//!   resolve.
//! * `chord_prior`: chord changes usually come once or twice per bar, and they
//!   land on bar lines or half-bars, so a chord length that is a whole number
//!   of bars (or a simple fraction of one) is much more likely than, say, a
//!   chord lasting 1.5 bars.
//! * `meter_bonus`: a small nudge to 4/4, the documented default.
//!
//! The beat period is searched on a 4 ms grid and refined at 1 ms around the
//! winner. The winner is then fitted again by least squares on the change
//! times: the search grid is 1 ms wide, and a 0.2 % tempo error would drift by
//! half a second over a five-minute song. The regression removes that bias and
//! uses every change instead of just the phase.

use crate::Meter;

/// Fewer changes than this cannot say anything about tempo.
pub(crate) const MIN_CHANGES: usize = 2;

const MIN_BEAT_MS: u32 = 300;
const MAX_BEAT_MS: u32 = 1_200;
const COARSE_STEP_MS: u32 = 4;
/// Centre of the tempo prior, in BPM.
const PRIOR_BPM: f64 = 110.0;
/// Width of the tempo prior in log-BPM space. Wide enough that 70 and 160 BPM
/// songs are not forced onto the centre.
const PRIOR_SIGMA: f64 = 0.30;
/// Width of the "chord starts on a bar line" prior, in log space.
const REGULARITY_SIGMA: f64 = 0.15;
/// Weight of a change on the half-bar relative to one on a downbeat.
const HALF_BAR_WEIGHT: f64 = 0.9;
const FOUR_FOUR_BONUS: f64 = 1.12;
/// A change counts as "on the grid" inside this fraction of a period.
const FIT_TOLERANCE: f64 = 0.15;
/// The least-squares refit may not move the period by more than this.
const MAX_REFIT: f64 = 0.05;

/// A resolved grid: meter, beat, bar length and the phase of the bar lines.
#[derive(Debug, Clone)]
pub(crate) struct Grid {
    pub meter: Meter,
    pub beat_seconds: f64,
    pub bar_seconds: f64,
    /// A bar boundary at or before zero; bar `k` starts at
    /// `grid_start + k * bar_seconds`.
    pub grid_start: f64,
    pub beat_fit: f64,
    pub bar_fit: f64,
}

impl Grid {
    fn fallback() -> Self {
        Self {
            meter: Meter::FourFour,
            beat_seconds: 0.5,
            bar_seconds: 2.0,
            grid_start: 0.0,
            beat_fit: 0.0,
            bar_fit: 0.0,
        }
    }

    /// First bar boundary at or after zero.
    pub fn first_downbeat(&self) -> f64 {
        let boundary =
            self.grid_start + self.bar_seconds * (-self.grid_start / self.bar_seconds).ceil();
        if boundary.abs() < 1e-9 {
            0.0
        } else {
            boundary
        }
    }
}

/// Pick the grid that best explains `times`.
pub(crate) fn grid(times: &[f64], duration: f64) -> Grid {
    if duration <= 0.0 || times.len() < MIN_CHANGES {
        return Grid::fallback();
    }

    let typical = typical_interval(times);
    let (beat, meter) = search(times, typical);
    let mut bar = beat * meter.beats_per_bar() as f64;

    // The bar phase comes from whichever period actually carries the changes:
    // a song that changes chord on every half-bar has no signal at the bar
    // period itself, and fitting there would return a meaningless angle.
    let r_bar = concentration(times, bar);
    let r_half = concentration(times, bar / 2.0);
    let strong_period = if r_half > r_bar { bar / 2.0 } else { bar };
    let (phase, _) = fit_phase(times, strong_period);

    // Songs start on a downbeat, so the first change anchors the grid when it
    // sits near the fitted line. This also stops the circular mean from
    // drifting a few milliseconds on long songs.
    let mut anchor = phase;
    if wrap_signed(times[0] - phase, bar).abs() <= 0.2 * bar {
        anchor = times[0];
    }
    if anchor.abs() <= 0.1 * bar {
        anchor = 0.0;
    }

    // Least-squares refit of the period the changes actually sit on.
    let refit = refine_period(times, anchor, strong_period);
    let scale = (refit / strong_period).clamp(1.0 - MAX_REFIT, 1.0 + MAX_REFIT);
    bar *= scale;

    let mut grid_start = anchor - bar * (anchor / bar).ceil();

    // A grid that begins a few milliseconds before zero would leave a sliver
    // of a first bar; move the whole grid so the first line is exactly at zero.
    let first = grid_start + bar * (-grid_start / bar).ceil();
    if first < 0.02 * bar {
        grid_start -= first;
    }

    Grid {
        meter,
        beat_seconds: bar / meter.beats_per_bar() as f64,
        bar_seconds: bar,
        grid_start,
        beat_fit: fit(times, grid_start, bar / meter.beats_per_bar() as f64, FIT_TOLERANCE),
        bar_fit: fit_strong(times, grid_start, bar, meter),
    }
}

#[derive(Clone, Copy)]
struct Candidate {
    score: f64,
    beat: f64,
    meter: Meter,
}

fn search(times: &[f64], typical: f64) -> (f64, Meter) {
    let mut best = Candidate {
        score: f64::NEG_INFINITY,
        beat: 0.5,
        meter: Meter::FourFour,
    };

    for step in 0..=((MAX_BEAT_MS - MIN_BEAT_MS) / COARSE_STEP_MS) {
        let ms = MIN_BEAT_MS + step * COARSE_STEP_MS;
        consider(times, typical, ms as f64 / 1000.0, &mut best);
    }

    let centre = (best.beat * 1000.0).round() as i64;
    let mut refined = best;
    for offset in -4..=4 {
        let ms = centre + offset;
        if (MIN_BEAT_MS as i64..=MAX_BEAT_MS as i64).contains(&ms) {
            consider(times, typical, ms as f64 / 1000.0, &mut refined);
        }
    }

    (refined.beat, refined.meter)
}

fn consider(times: &[f64], typical: f64, beat: f64, best: &mut Candidate) {
    // 4/4 first, so an exact tie keeps it.
    for meter in [Meter::FourFour, Meter::ThreeFour] {
        let bar = beat * meter.beats_per_bar() as f64;
        let strong =
            concentration(times, bar).max(HALF_BAR_WEIGHT * concentration(times, bar / 2.0));
        let score = strong
            * tempo_prior(60.0 / beat)
            * chord_prior(typical / bar)
            * meter_bonus(meter);

        if score > best.score {
            *best = Candidate {
                score,
                beat,
                meter,
            };
        }
    }
}

/// Least-squares period for `times` assigned to integer positions on `period`.
///
/// Each change is snapped to its nearest multiple of `period` relative to
/// `anchor`, then a line is fitted through the points. The slope is the period
/// that minimises the timing error, so it is not biased by the tempo prior and
/// it uses every change, not just the phase.
fn refine_period(times: &[f64], anchor: f64, period: f64) -> f64 {
    if !period.is_finite() || period <= 0.0 {
        return period;
    }

    let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for &t in times {
        let k = ((t - anchor) / period).round();
        if k < 0.0 || !k.is_finite() {
            continue;
        }
        let y = t - anchor;
        n += 1.0;
        sx += k;
        sy += y;
        sxx += k * k;
        sxy += k * y;
    }

    if n < 2.0 {
        return period;
    }
    let denominator = n * sxx - sx * sx;
    if denominator.abs() < 1e-12 {
        return period;
    }
    let slope = (n * sxy - sx * sy) / denominator;
    if slope.is_finite() && slope > 0.0 {
        slope
    } else {
        period
    }
}

/// How strongly `times` cluster on a grid of `period`, in `0..=1`.
fn concentration(times: &[f64], period: f64) -> f64 {
    let (sin, cos) = circular_sum(times, period);
    (sin * sin + cos * cos).sqrt() / times.len() as f64
}

/// Circular mean of `times` modulo `period`, plus the concentration.
fn fit_phase(times: &[f64], period: f64) -> (f64, f64) {
    let (sin, cos) = circular_sum(times, period);
    let r = (sin * sin + cos * cos).sqrt() / times.len() as f64;
    let phase = sin.atan2(cos) / std::f64::consts::TAU * period;
    (phase, r)
}

fn circular_sum(times: &[f64], period: f64) -> (f64, f64) {
    let mut sin = 0.0;
    let mut cos = 0.0;
    for &t in times {
        let angle = std::f64::consts::TAU * (t / period);
        sin += angle.sin();
        cos += angle.cos();
    }
    (sin, cos)
}

/// Fraction of `times` within `tolerance * period` of the grid
/// `anchor + k * period`.
fn fit(times: &[f64], anchor: f64, period: f64, tolerance: f64) -> f64 {
    if times.is_empty() {
        return 0.0;
    }
    let limit = tolerance * period;
    let hits = times
        .iter()
        .filter(|t| wrap_signed(**t - anchor, period).abs() <= limit)
        .count();
    hits as f64 / times.len() as f64
}

/// Fraction of `times` on a strong position: a bar line, or the half-bar in
/// 4/4. This is the same notion of "strong" the search scores with, so a song
/// that changes chord on beat 3 still reads as a perfect fit.
fn fit_strong(times: &[f64], anchor: f64, bar: f64, meter: Meter) -> f64 {
    if times.is_empty() {
        return 0.0;
    }
    let limit = FIT_TOLERANCE * bar;
    let half = bar / 2.0;
    let hits = times
        .iter()
        .filter(|t| {
            let d = wrap_signed(**t - anchor, bar).abs();
            d <= limit || (meter == Meter::FourFour && (d - half).abs() <= limit)
        })
        .count();
    hits as f64 / times.len() as f64
}

/// `x` folded into `(-period/2, period/2]`.
fn wrap_signed(x: f64, period: f64) -> f64 {
    let mut r = x % period;
    if r > period / 2.0 {
        r -= period;
    } else if r < -period / 2.0 {
        r += period;
    }
    r
}

fn tempo_prior(bpm: f64) -> f64 {
    (-0.5 * ((bpm / PRIOR_BPM).ln() / PRIOR_SIGMA).powi(2)).exp()
}

/// Prior on `chord length / bar length`.
///
/// Chords start on bar lines or half-bars, so the length is a whole number of
/// bars or a simple fraction of one. A chord lasting 1.5 bars fits neither and
/// is strongly disfavoured. Among regular lengths, one bar is the most common,
/// then two bars or two chords per bar, then longer holds.
fn chord_prior(ratio: f64) -> f64 {
    if !ratio.is_finite() || ratio <= 0.0 {
        return 0.02;
    }
    let per_bar = 1.0 / ratio;
    let deviation = |x: f64| (x - x.round()).abs();
    let regularity = deviation(ratio).min(deviation(per_bar));
    let regularity = (-0.5 * (regularity / REGULARITY_SIGMA).powi(2)).exp();
    // One bar per chord is the reference; longer holds and faster changes are
    // progressively less likely.
    let length = if ratio >= 1.0 {
        1.0 / ratio.sqrt()
    } else {
        ratio.sqrt()
    };
    (regularity * length).clamp(0.02, 1.0)
}

fn meter_bonus(meter: Meter) -> f64 {
    match meter {
        Meter::FourFour => FOUR_FOUR_BONUS,
        Meter::ThreeFour => 1.0,
    }
}

/// Median time between consecutive changes, or 2 s when there is no interval.
fn typical_interval(times: &[f64]) -> f64 {
    let mut gaps: Vec<f64> = times
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|d| *d > 1e-6)
        .collect();
    if gaps.is_empty() {
        return 2.0;
    }
    gaps.sort_by(|a, b| a.total_cmp(b));
    let mid = gaps.len() / 2;
    if gaps.len() % 2 == 0 {
        (gaps[mid - 1] + gaps[mid]) / 2.0
    } else {
        gaps[mid]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_signed_lands_in_the_half_open_range() {
        assert!((wrap_signed(0.1, 2.0) - 0.1).abs() < 1e-12);
        assert!((wrap_signed(1.9, 2.0) + 0.1).abs() < 1e-12);
        assert!((wrap_signed(-1.9, 2.0) - 0.1).abs() < 1e-12);
        assert!(wrap_signed(2.0, 2.0).abs() < 1e-12);
    }

    #[test]
    fn a_perfect_grid_has_full_concentration() {
        let times: Vec<f64> = (0..20).map(|i| i as f64 * 2.0).collect();
        assert!((concentration(&times, 2.0) - 1.0).abs() < 1e-12);
        assert!((fit(&times, 0.0, 2.0, 0.15) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn an_evenly_spread_grid_has_no_concentration() {
        // Times at 0, 1, 2, ... are perfectly balanced modulo 2 s.
        let times: Vec<f64> = (0..10).map(|i| i as f64).collect();
        assert!(concentration(&times, 2.0) < 0.2);
    }

    #[test]
    fn typical_interval_is_the_median_gap() {
        assert!((typical_interval(&[0.0, 2.0, 4.0, 10.0]) - 2.0).abs() < 1e-12);
        assert!((typical_interval(&[0.0, 1.0, 2.0, 6.0]) - 1.0).abs() < 1e-12);
        // An even number of gaps averages the two middle ones.
        assert!((typical_interval(&[0.0, 1.0, 2.0, 6.0, 10.0]) - 2.5).abs() < 1e-12);
        assert!((typical_interval(&[3.0]) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn the_refit_recovers_an_exact_period() {
        let times: Vec<f64> = (0..21).map(|i| i as f64 * 1.5).collect();
        assert!((refine_period(&times, 0.0, 1.5) - 1.5).abs() < 1e-12);
    }

    #[test]
    fn the_refit_averages_jitter() {
        // Every change is off by up to 40 ms; the slope stays near 2 s.
        let times = [0.0, 2.03, 3.97, 6.02, 7.98, 10.01];
        let period = refine_period(&times, 0.0, 2.0);
        assert!((period - 2.0).abs() < 0.02, "period {period}");
    }

    #[test]
    fn priors_stay_in_range() {
        for bpm in [40.0, 60.0, 110.0, 160.0, 240.0] {
            let p = tempo_prior(bpm);
            assert!(p > 0.0 && p <= 1.0, "tempo prior {p} at {bpm}");
        }
        for ratio in [0.01, 0.5, 1.0, 1.5, 2.0, 50.0] {
            let p = chord_prior(ratio);
            assert!(p > 0.0 && p <= 1.0, "chord prior {p} at {ratio}");
        }
    }

    #[test]
    fn a_chord_on_the_half_bar_is_more_likely_than_one_at_one_and_a_half_bars() {
        assert!(chord_prior(0.5) > chord_prior(1.5));
        assert!(chord_prior(1.0) > chord_prior(2.0));
        assert!(chord_prior(2.0) > chord_prior(3.0));
    }
}
