//! Polyphase windowed-sinc resampler for arbitrary rational rate conversion.
//!
//! The CQT chain has its own fixed 2:1 half-band decimator, but input files
//! arrive at 44.1, 48, 96 kHz and more, so this converts them to the canonical
//! 22050 Hz with a single rational factor.
//!
//! The filter is a Kaiser-windowed sinc evaluated per polyphase branch and
//! normalised to unity DC gain, which keeps the CQT magnitudes on the same
//! scale the model was trained on.

/// Resamples by `up / down`, reduced to lowest terms.
#[derive(Debug, Clone)]
pub struct RationalResampler {
    up: usize,
    down: usize,
    taps_per_phase: usize,
    /// `phases * taps_per_phase` coefficients, phase-major.
    taps: Vec<f64>,
}

impl RationalResampler {
    /// Build a resampler from a source rate to a destination rate.
    pub fn new(src_rate: u32, dst_rate: u32) -> Self {
        assert!(src_rate > 0 && dst_rate > 0, "rates must be positive");
        let g = gcd(src_rate, dst_rate);
        let up = (dst_rate / g) as usize;
        let down = (src_rate / g) as usize;

        // Cut-off as a fraction of the input Nyquist. When downsampling the
        // anti-alias band is the output Nyquist; when upsampling it stays at
        // the input Nyquist. The 0.92 leaves room for the transition band.
        let ratio = up as f64 / down as f64;
        let cutoff = 0.5 * ratio.min(1.0) * 0.92;

        // Long enough for roughly 90 dB of stopband: the Kaiser estimate is
        // A / (2.285 * dw), with dw the transition width in radians.
        let transition = 2.0 * std::f64::consts::PI * (0.5 * ratio.min(1.0) - cutoff).max(1e-4);
        let taps_per_phase = ((90.0 / (2.285 * transition)).ceil() as usize).clamp(24, 192);
        let half = taps_per_phase as f64 / 2.0;
        let beta = 9.0;

        let mut taps = vec![0.0f64; up * taps_per_phase];
        for phase in 0..up {
            let offset = phase as f64 / up as f64;
            let mut sum = 0.0;
            for tap in 0..taps_per_phase {
                let u = offset + tap as f64 - half;
                let ideal = 2.0 * cutoff * sinc(2.0 * cutoff * u);
                let window = if u.abs() >= half {
                    0.0
                } else {
                    let r = u / half;
                    bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta)
                };
                let value = ideal * window;
                taps[phase * taps_per_phase + tap] = value;
                sum += value;
            }
            // Unity DC gain per phase, so a constant signal stays constant.
            if sum.abs() > 1e-12 {
                for tap in 0..taps_per_phase {
                    taps[phase * taps_per_phase + tap] /= sum;
                }
            }
        }

        Self {
            up,
            down,
            taps_per_phase,
            taps,
        }
    }

    /// Number of output samples produced for `len` input samples.
    pub fn output_len(&self, len: usize) -> usize {
        len * self.up / self.down
    }

    /// True when the resampler is an identity (no rate change).
    pub fn is_identity(&self) -> bool {
        self.up == self.down
    }

    /// Resample `input`. Samples outside the signal read as silence, so the
    /// output keeps the same duration with no leading or trailing gap.
    pub fn process(&self, input: &[f32]) -> Vec<f32> {
        if self.is_identity() {
            return input.to_vec();
        }

        let out_len = self.output_len(input.len());
        let mut out = vec![0.0f32; out_len];
        let half = (self.taps_per_phase / 2) as isize;
        let taps = self.taps_per_phase;
        let n = input.len() as isize;

        for (index, slot) in out.iter_mut().enumerate() {
            let position = index * self.down;
            let base = (position / self.up) as isize;
            let phase = position % self.up;
            let coefficients = &self.taps[phase * taps..(phase + 1) * taps];

            let mut acc = 0.0f64;
            for (q, &h) in coefficients.iter().enumerate() {
                let i = base + half - q as isize;
                if i >= 0 && i < n {
                    acc += h * input[i as usize] as f64;
                }
            }
            *slot = acc as f32;
        }

        out
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let p = std::f64::consts::PI * x;
        p.sin() / p
    }
}

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0f64;
    let mut term = 1.0f64;
    let y = x * x / 4.0;
    for k in 1..64 {
        term *= y / (k * k) as f64;
        sum += term;
        if term < 1e-18 * sum {
            break;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f64, rate: u32, seconds: f64) -> Vec<f32> {
        let n = (rate as f64 * seconds) as usize;
        (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * freq * i as f64 / rate as f64).sin() as f32)
            .collect()
    }

    /// Amplitude of `freq` in `pcm` by a single-bin Goertzel.
    fn amplitude_at(pcm: &[f32], freq: f64, rate: f64) -> f64 {
        let n = pcm.len() as f64;
        let mut re = 0.0;
        let mut im = 0.0;
        for (i, &s) in pcm.iter().enumerate() {
            let phase = 2.0 * std::f64::consts::PI * freq * i as f64 / rate;
            re += s as f64 * phase.cos();
            im -= s as f64 * phase.sin();
        }
        2.0 * re.hypot(im) / n
    }

    #[test]
    fn equal_rates_are_a_passthrough() {
        let r = RationalResampler::new(22050, 22050);
        assert!(r.is_identity());
        let input = tone(440.0, 22050, 0.1);
        assert_eq!(r.process(&input), input);
    }

    #[test]
    fn two_to_one_keeps_the_duration() {
        let r = RationalResampler::new(44100, 22050);
        assert_eq!(r.up, 1);
        assert_eq!(r.down, 2);
        let input = vec![0.0f32; 44100];
        assert_eq!(r.process(&input).len(), 22050);
    }

    #[test]
    fn forty_eight_k_is_reduced_exactly() {
        // 48000 / 22050 = 320 / 147 after dividing by 150.
        let r = RationalResampler::new(48000, 22050);
        assert_eq!((r.up, r.down), (147, 320));
        let input = vec![0.0f32; 48000];
        assert_eq!(r.process(&input).len(), 22050);
    }

    #[test]
    fn dc_level_is_preserved() {
        for (src, dst) in [(44100, 22050), (48000, 22050), (32000, 22050), (96000, 22050)] {
            let r = RationalResampler::new(src, dst);
            let input = vec![0.25f32; src as usize / 2];
            let out = r.process(&input);
            let mid = &out[out.len() / 4..out.len() * 3 / 4];
            for (i, v) in mid.iter().enumerate() {
                assert!((v - 0.25).abs() < 1e-3, "{src}->{dst}: sample {i} is {v}");
            }
        }
    }

    #[test]
    fn a_passing_tone_keeps_its_amplitude_and_frequency() {
        for (src, dst) in [(44100u32, 22050u32), (48000, 22050), (32000, 22050)] {
            let r = RationalResampler::new(src, dst);
            let input = tone(440.0, src, 1.0);
            let out = r.process(&input);

            let mid = &out[out.len() / 4..out.len() * 3 / 4];
            let amp = amplitude_at(mid, 440.0, dst as f64);
            assert!(
                (amp - 1.0).abs() < 0.02,
                "{src}->{dst}: 440 Hz came out at amplitude {amp}"
            );

            // A pure tone must come out pure: compare against an ideal sine at
            // the destination rate and require the residual to stay small.
            let start = out.len() / 4;
            let mut error = 0.0f64;
            let mut energy = 0.0f64;
            for (i, &v) in mid.iter().enumerate() {
                let ideal =
                    (2.0 * std::f64::consts::PI * 440.0 * (start + i) as f64 / dst as f64).sin();
                error += (v as f64 - ideal).powi(2);
                energy += ideal * ideal;
            }
            let distortion = (error / energy).sqrt();
            assert!(
                distortion < 0.02,
                "{src}->{dst}: residual distortion {distortion}"
            );
        }
    }

    #[test]
    fn a_tone_above_the_new_nyquist_is_rejected() {
        // 15 kHz at 48 kHz would alias to ~7 kHz after conversion; the
        // anti-alias filter must remove it first.
        let r = RationalResampler::new(48000, 22050);
        let input = tone(15000.0, 48000, 1.0);
        let out = r.process(&input);
        let mid = &out[out.len() / 4..out.len() * 3 / 4];
        let sum: f64 = mid.iter().map(|v| (*v as f64).powi(2)).sum();
        let level = 10.0 * (sum / mid.len() as f64).log10();
        assert!(level < -40.0, "residual level {level} dBFS");
    }
}
