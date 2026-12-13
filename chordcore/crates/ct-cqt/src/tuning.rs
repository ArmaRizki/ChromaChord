//! Automatic tuning estimation, ported from the reference `tuning.js`.
//!
//! The estimator builds a 100-bin histogram of how far spectral peaks sit from
//! equal temperament, then returns the winning bin. Its index selects which of
//! the 100 CQT plans to use, so this step decides the whole frontend.
//!
//! Every `fround` below mirrors a `Math.fround` in the reference. They are not
//! cosmetic: the residual binning sits on 0.01-wide edges, so dropping a
//! rounding step changes which plan gets selected.

use crate::fft::Fft;
use crate::window;
use crate::{fround, SAMPLE_RATE};

/// FFT size used by the tuning estimator.
pub const FFT_SIZE: usize = 2048;
/// Hop used by the tuning estimator.
pub const HOP: usize = 512;
/// Number of histogram bins.
pub const BINS: usize = 100;

/// A spectral peak: pitch in Hz and interpolated magnitude.
#[derive(Debug, Clone, Copy)]
pub struct Peak {
    pub pitch: f64,
    pub magnitude: f64,
}

/// Result of a tuning estimate.
#[derive(Debug, Clone)]
pub struct Tuning {
    /// Selected tuning offset, in semitone fractions of an octave.
    pub tuning: f64,
    /// Index into the plan table and into [`edges`].
    pub bin_index: usize,
    /// Number of peaks found across all frames.
    pub peak_count: usize,
    /// Peaks at or above the median magnitude.
    pub selected_peak_count: usize,
    /// Histogram counts per bin.
    pub histogram: [u32; BINS],
    /// Number of analysed frames.
    pub frames: usize,
}

/// The 101 histogram edges, `-0.5 ..= 0.5` in steps of `0.01`.
pub fn edges() -> [f64; BINS + 1] {
    let mut out = [0.0; BINS + 1];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = -0.5 + i as f64 * 0.01;
    }
    out
}

/// Estimate tuning for canonical mono PCM at 22050 Hz.
pub fn estimate(pcm: &[f32]) -> Tuning {
    estimate_at(pcm, SAMPLE_RATE as f64)
}

/// Estimate tuning at an explicit sample rate.
pub fn estimate_at(pcm: &[f32], sample_rate: f64) -> Tuning {
    let hann = window::hann(FFT_SIZE);
    let mut fft = Fft::new(FFT_SIZE);
    let mut frame = vec![0.0f64; FFT_SIZE];

    let frames = 1 + pcm.len() / HOP;
    let mut peaks: Vec<Peak> = Vec::new();

    for t in 0..frames {
        let begin = t as isize * HOP as isize - FFT_SIZE as isize / 2;
        for (i, slot) in frame.iter_mut().enumerate() {
            let idx = begin + i as isize;
            let sample = if idx < 0 || idx >= pcm.len() as isize {
                0.0
            } else {
                pcm[idx as usize] as f64
            };
            *slot = sample * hann[i];
        }

        fft.forward(&frame);
        let magnitude = fft.magnitude();
        let maximum = magnitude.iter().copied().fold(0.0f32, f32::max);
        collect_frame_peaks(magnitude, sample_rate, maximum, &mut peaks);
    }

    summarize(&peaks, frames)
}

fn collect_frame_peaks(magnitude: &[f32], sample_rate: f64, maximum: f32, peaks: &mut Vec<Peak>) {
    let first = (150.0 * FFT_SIZE as f64 / sample_rate).ceil() as usize;
    let top_hz = 4000.0f64.min(sample_rate / 2.0);
    let end = (top_hz * FFT_SIZE as f64 / sample_rate)
        .ceil()
        .min((magnitude.len() - 1) as f64) as usize;
    let threshold = fround(0.1 * maximum as f64);

    for k in first.max(1)..end {
        let left = magnitude[k - 1];
        let mid = magnitude[k];
        let right = magnitude[k + 1];

        // librosa localmax: strictly above the left neighbour, non-strict on
        // the right, after thresholding.
        if !(mid as f64 > threshold && mid > left && mid >= right) {
            continue;
        }

        let a = fround(right as f64 + left as f64) - 2.0 * mid as f64;
        let b = fround(right as f64 - left as f64) / 2.0;
        let shift = if b.abs() >= a.abs() { 0.0 } else { fround(-b / a) };
        let avg = fround(fround(right as f64 - left as f64) / 2.0);
        let skew = fround(fround(0.5 * avg) * shift);
        let pitch = fround((k as f64 + shift) * sample_rate / FFT_SIZE as f64);
        let magnitude = fround(mid as f64 + skew);

        if pitch > 0.0 {
            peaks.push(Peak { pitch, magnitude });
        }
    }
}

fn summarize(peaks: &[Peak], frames: usize) -> Tuning {
    let table = edges();

    if peaks.is_empty() {
        return Tuning {
            tuning: 0.0,
            bin_index: 50,
            peak_count: 0,
            selected_peak_count: 0,
            histogram: [0; BINS],
            frames,
        };
    }

    let mut ordered: Vec<f64> = peaks.iter().map(|p| p.magnitude).collect();
    ordered.sort_by(|a, b| a.total_cmp(b));
    let middle = ordered.len() / 2;
    let median = if ordered.len() % 2 == 1 {
        ordered[middle]
    } else {
        fround(fround(ordered[middle - 1] + ordered[middle]) / 2.0)
    };

    let mut histogram = [0u32; BINS];
    let mut selected = 0usize;

    for peak in peaks {
        if peak.magnitude < median {
            continue;
        }
        selected += 1;

        let octave = fround((fround(peak.pitch / 27.5)).log2());
        let scaled = fround(36.0 * octave);
        let mut residual = fround(scaled % 1.0);
        if residual >= 0.5 {
            residual = fround(residual - 1.0);
        }

        let mut lo = 0usize;
        let mut hi = table.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            if residual < table[mid] {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let index: isize = if residual == table[BINS] {
            (BINS - 1) as isize
        } else {
            lo as isize - 1
        };
        if index >= 0 && (index as usize) < BINS {
            histogram[index as usize] += 1;
        }
    }

    let mut bin_index = 0usize;
    for i in 1..BINS {
        if histogram[i] > histogram[bin_index] {
            bin_index = i;
        }
    }

    Tuning {
        tuning: table[bin_index],
        bin_index,
        peak_count: peaks.len(),
        selected_peak_count: selected,
        histogram,
        frames,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f64, seconds: f64) -> Vec<f32> {
        let n = (SAMPLE_RATE as f64 * seconds) as usize;
        (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * freq * i as f64 / SAMPLE_RATE as f64).sin() as f32)
            .collect()
    }

    #[test]
    fn edges_span_the_histogram() {
        let e = edges();
        assert_eq!(e.len(), 101);
        assert!((e[0] + 0.5).abs() < 1e-12);
        assert!((e[100] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn silence_returns_centre_bin() {
        let t = estimate(&vec![0.0f32; 44100]);
        assert_eq!(t.bin_index, 50);
        assert_eq!(t.tuning, 0.0);
        assert_eq!(t.peak_count, 0);
    }

    #[test]
    fn a440_lands_near_zero_detune() {
        let t = estimate(&sine(440.0, 2.0));
        assert!(t.peak_count > 0, "no peaks found");
        // One histogram bin spans 1/36 of an octave, i.e. a third of a
        // semitone, so 0.05 bins is about 1.7 cents.
        assert!(
            t.tuning.abs() <= 0.05,
            "tuning {} ({:.2} cents) from {} peaks",
            t.tuning,
            t.tuning * 100.0 / 3.0,
            t.peak_count
        );
    }

    #[test]
    fn detuning_scales_with_cents() {
        // 10 cents is 0.1 semitone, and a histogram bin is 1/3 semitone,
        // so the selected offset should sit near +-0.3.
        let sharp = 440.0 * 2f64.powf(10.0 / 1200.0);
        let flat = 440.0 * 2f64.powf(-10.0 / 1200.0);

        let up = estimate(&sine(sharp, 2.0));
        let down = estimate(&sine(flat, 2.0));

        assert!(
            (0.2..=0.4).contains(&up.tuning),
            "+10 cents gave {} ({:.2} cents)",
            up.tuning,
            up.tuning * 100.0 / 3.0
        );
        assert!(
            (-0.4..=-0.2).contains(&down.tuning),
            "-10 cents gave {} ({:.2} cents)",
            down.tuning,
            down.tuning * 100.0 / 3.0
        );
    }

    #[test]
    fn nearby_octaves_stay_near_zero() {
        // The estimator bins log-frequency residuals, but its three-point
        // interpolation is biased by where the peak falls between FFT bins, so
        // the selected plan is not exactly octave-invariant. Both octaves of an
        // on-pitch A must still land within a few cents of centre.
        let a440 = estimate(&sine(440.0, 2.0));
        let a220 = estimate(&sine(220.0, 2.0));
        for (name, t) in [("A440", a440), ("A220", a220)] {
            assert!(
                t.tuning.abs() <= 0.15,
                "{name} gave {} ({:.2} cents)",
                t.tuning,
                t.tuning * 100.0 / 3.0
            );
        }
    }

    #[test]
    fn frames_follow_the_reference_formula() {
        let pcm = vec![0.0f32; 1024];
        let t = estimate(&pcm);
        assert_eq!(t.frames, 1 + 1024 / HOP);
    }
}
