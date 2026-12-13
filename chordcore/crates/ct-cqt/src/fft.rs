//! Radix-2 forward FFT, mirroring the reference `spectral.js`.
//!
//! The reference transform is an unnormalised forward DFT with the negative
//! exponent convention. Only the first `size/2 + 1` bins are kept, and they
//! are rounded to `f32` before any magnitude is taken, because both callers
//! (`cqt.js`, `tuning.js`) take `hypot` of the rounded values.

/// Reusable FFT of one fixed power-of-two size.
pub struct Fft {
    size: usize,
    rev: Vec<u32>,
    cos: Vec<f64>,
    sin: Vec<f64>,
    re: Vec<f64>,
    im: Vec<f64>,
    real: Vec<f32>,
    imag: Vec<f32>,
    magnitude: Vec<f32>,
}

impl Fft {
    /// Build a plan for `size`, which must be a power of two of at least 2.
    pub fn new(size: usize) -> Self {
        assert!(size >= 2 && size.is_power_of_two(), "fft size must be a power of two >= 2");
        let bits = size.trailing_zeros();

        let mut rev = vec![0u32; size];
        for (i, slot) in rev.iter_mut().enumerate() {
            let mut r = 0u32;
            for b in 0..bits {
                if i & (1 << b) != 0 {
                    r |= 1 << (bits - 1 - b);
                }
            }
            *slot = r;
        }

        let half = size / 2;
        let mut cos = vec![0.0; half];
        let mut sin = vec![0.0; half];
        for i in 0..half {
            let x = 2.0 * std::f64::consts::PI * i as f64 / size as f64;
            cos[i] = x.cos();
            sin[i] = -x.sin();
        }

        let bins = half + 1;
        Self {
            size,
            rev,
            cos,
            sin,
            re: vec![0.0; size],
            im: vec![0.0; size],
            real: vec![0.0; bins],
            imag: vec![0.0; bins],
            magnitude: vec![0.0; bins],
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// Number of retained bins: `size / 2 + 1`.
    pub fn bins(&self) -> usize {
        self.size / 2 + 1
    }

    /// Transform one frame of exactly `size` samples.
    pub fn forward(&mut self, input: &[f64]) {
        assert_eq!(input.len(), self.size, "frame length must equal fft size");
        let n = self.size;

        self.re.copy_from_slice(input);
        self.im.fill(0.0);

        for i in 0..n {
            let j = self.rev[i] as usize;
            if j > i {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }

        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0;
            while start < n {
                for k in 0..half {
                    let a = start + k;
                    let b = a + half;
                    let c = self.cos[k * step];
                    let d = self.sin[k * step];
                    let tr = self.re[b] * c - self.im[b] * d;
                    let ti = self.re[b] * d + self.im[b] * c;
                    self.re[b] = self.re[a] - tr;
                    self.im[b] = self.im[a] - ti;
                    self.re[a] += tr;
                    self.im[a] += ti;
                }
                start += len;
            }
            len <<= 1;
        }

        for k in 0..self.bins() {
            // The reference stores real/imag as float32, then takes the
            // magnitude of those rounded values.
            let r = self.re[k] as f32;
            let i = self.im[k] as f32;
            self.real[k] = r;
            self.imag[k] = i;
            self.magnitude[k] = r.hypot(i);
        }
    }

    /// Real parts, rounded to `f32`.
    pub fn real(&self) -> &[f32] {
        &self.real
    }

    /// Imaginary parts, rounded to `f32`.
    pub fn imag(&self) -> &[f32] {
        &self.imag
    }

    /// `hypot` of the rounded real and imaginary parts.
    pub fn magnitude(&self) -> &[f32] {
        &self.magnitude
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive_dft(input: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let n = input.len();
        let mut re = vec![0.0; n / 2 + 1];
        let mut im = vec![0.0; n / 2 + 1];
        for (k, (re_k, im_k)) in re.iter_mut().zip(im.iter_mut()).enumerate() {
            let mut sr = 0.0;
            let mut si = 0.0;
            for (t, &x) in input.iter().enumerate() {
                let ang = -2.0 * std::f64::consts::PI * k as f64 * t as f64 / n as f64;
                sr += x * ang.cos();
                si += x * ang.sin();
            }
            *re_k = sr;
            *im_k = si;
        }
        (re, im)
    }

    #[test]
    fn matches_naive_dft() {
        let n = 64;
        let input: Vec<f64> = (0..n)
            .map(|i| (i as f64 * 0.37).sin() + 0.5 * (i as f64 * 1.11).cos())
            .collect();
        let (want_re, want_im) = naive_dft(&input);

        let mut fft = Fft::new(n);
        fft.forward(&input);

        for k in 0..n / 2 + 1 {
            let got_re = fft.real()[k] as f64;
            let got_im = fft.imag()[k] as f64;
            assert!((got_re - want_re[k]).abs() < 1e-3, "re[{k}] {got_re} vs {}", want_re[k]);
            assert!((got_im - want_im[k]).abs() < 1e-3, "im[{k}] {got_im} vs {}", want_im[k]);
        }
    }

    #[test]
    fn dc_bin_is_sum() {
        let mut fft = Fft::new(16);
        fft.forward(&vec![1.0; 16]);
        assert!((fft.real()[0] - 16.0).abs() < 1e-6);
        for k in 1..9 {
            assert!(fft.magnitude()[k] < 1e-5, "bin {k} = {}", fft.magnitude()[k]);
        }
    }

    #[test]
    fn sine_peaks_at_expected_bin() {
        let n = 1024;
        let bin = 40usize;
        let input: Vec<f64> = (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * bin as f64 * i as f64 / n as f64).sin())
            .collect();
        let mut fft = Fft::new(n);
        fft.forward(&input);
        let peak = (0..fft.bins())
            .max_by(|a, b| fft.magnitude()[*a].total_cmp(&fft.magnitude()[*b]))
            .unwrap();
        assert_eq!(peak, bin);
        assert!((fft.magnitude()[peak] - (n as f32 / 2.0)).abs() < 1.0);
    }
}
