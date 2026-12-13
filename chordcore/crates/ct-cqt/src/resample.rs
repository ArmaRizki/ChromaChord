//! 2:1 decimation used by the CQT early-downsampling chain.
//!
//! The reference feeds each stage through soxr (LGPL). This is an independent
//! Kaiser-windowed half-band decimator under MIT, so the app can ship without
//! an LGPL obligation. It matches the reference's *shape* (2:1, zero-phase,
//! same gain compensation) rather than its exact float bits.
//!
//! Gain: the reference divides every output by `sqrt(0.5)`, i.e. multiplies by
//! `sqrt(2)`. That factor is reproduced because the CQT kernels are calibrated
//! for the resulting magnitude scale.

/// Zero-phase half-band decimator by two.
#[derive(Debug, Clone)]
pub struct Decimator2 {
    taps: Vec<f64>,
    half: usize,
    gain: f64,
}

impl Decimator2 {
    /// Build a decimator with `taps` (odd) coefficients and Kaiser `beta`.
    ///
    /// 127 taps at beta 8 gives a stopband well below the CQT floor while
    /// staying cheap enough for a phone.
    pub fn new(taps: usize, beta: f64) -> Self {
        assert!(taps % 2 == 1 && taps >= 3, "tap count must be odd and >= 3");

        let half = taps / 2;
        let m = (taps - 1) as f64;
        let fc = 0.25; // cycles per input sample: half of the output Nyquist

        let mut h = vec![0.0; taps];
        let mut sum = 0.0;
        for (n, slot) in h.iter_mut().enumerate() {
            let x = n as f64 - m / 2.0;
            let ideal = 2.0 * fc * sinc(2.0 * fc * x);
            let r = 2.0 * n as f64 / m - 1.0;
            let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta);
            *slot = ideal * w;
            sum += *slot;
        }
        for v in h.iter_mut() {
            *v /= sum;
        }

        Self {
            taps: h,
            half,
            gain: 1.0 / 0.5f64.sqrt(),
        }
    }

    /// Default configuration: 127 taps, Kaiser beta 8.
    pub fn default_quality() -> Self {
        Self::new(127, 8.0)
    }

    /// Output length for an input of `len` samples: `ceil(len / 2)`.
    pub fn output_len(len: usize) -> usize {
        (len + 1) / 2
    }

    /// Decimate `input` by two, keeping the signal aligned to even samples.
    pub fn process(&self, input: &[f32]) -> Vec<f32> {
        let out_len = Self::output_len(input.len());
        let mut out = vec![0.0f32; out_len];
        let n = input.len() as isize;

        for (m, slot) in out.iter_mut().enumerate() {
            let centre = 2 * m as isize;
            let mut acc = 0.0f64;
            for (k, &h) in self.taps.iter().enumerate() {
                let idx = centre + k as isize - self.half as isize;
                if idx >= 0 && idx < n {
                    acc += h * input[idx as usize] as f64;
                }
            }
            *slot = (acc * self.gain) as f32;
        }
        out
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

/// Modified Bessel function of the first kind, order 0.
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

    #[test]
    fn output_length_is_ceil_half() {
        assert_eq!(Decimator2::output_len(0), 0);
        assert_eq!(Decimator2::output_len(1), 1);
        assert_eq!(Decimator2::output_len(2), 1);
        assert_eq!(Decimator2::output_len(3), 2);
        assert_eq!(Decimator2::output_len(1000), 500);
    }

    #[test]
    fn dc_gain_includes_reference_sqrt2() {
        let d = Decimator2::default_quality();
        let input = vec![0.25f32; 2000];
        let out = d.process(&input);
        // Interior samples: unity DC gain times sqrt(2).
        let expect = 0.25 * std::f64::consts::SQRT_2;
        for &v in &out[100..out.len() - 100] {
            assert!((v as f64 - expect).abs() < 1e-3, "{v} vs {expect}");
        }
    }

    #[test]
    fn low_tone_survives_high_tone_is_attenuated() {
        let d = Decimator2::default_quality();
        let n = 8192;
        let fs = 22050.0;
        let low = 400.0;
        let high = 8000.0;
        let make = |f: f64| -> Vec<f32> {
            (0..n)
                .map(|i| (2.0 * std::f64::consts::PI * f * i as f64 / fs).sin() as f32)
                .collect()
        };
        let rms = |v: &[f32]| -> f64 {
            (v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
        };

        let low_out = d.process(&make(low));
        let high_out = d.process(&make(high));
        let mid = low_out.len() / 4;
        let low_rms = rms(&low_out[mid..low_out.len() - mid]);
        let high_rms = rms(&high_out[mid..high_out.len() - mid]);

        // A 400 Hz tone is in the passband; 8 kHz aliases into it, so it must
        // come out far quieter.
        assert!(low_rms > 0.5, "low rms {low_rms}");
        assert!(high_rms < 0.02 * low_rms, "high rms {high_rms} vs {low_rms}");
    }

    #[test]
    fn impulse_stays_aligned() {
        let d = Decimator2::default_quality();
        let mut input = vec![0f32; 1024];
        input[512] = 1.0;
        let out = d.process(&input);
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap();
        // Zero-phase: the impulse lands on output index 256.
        assert_eq!(peak.0, 256);
    }
}
