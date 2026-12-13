//! Window functions, matching `windowFunction` in the reference `spectral.js`.
//!
//! Windows are periodic (`period = length`), not symmetric, which is what the
//! reference uses for both the CQT branches and the tuning estimator.

/// Periodic Hann window: `0.5 - 0.5 * cos(2*pi*i/len)`.
pub fn hann(len: usize) -> Vec<f64> {
    (0..len)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / len as f64).cos())
        .collect()
}

/// Periodic Hamming window.
pub fn hamming(len: usize) -> Vec<f64> {
    (0..len)
        .map(|i| 0.54 - 0.46 * (2.0 * std::f64::consts::PI * i as f64 / len as f64).cos())
        .collect()
}

/// Periodic Blackman window.
pub fn blackman(len: usize) -> Vec<f64> {
    (0..len)
        .map(|i| {
            let x = 2.0 * std::f64::consts::PI * i as f64 / len as f64;
            0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos()
        })
        .collect()
}

/// Rectangular window: all ones.
pub fn rectangular(len: usize) -> Vec<f64> {
    vec![1.0; len]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hann_endpoints_and_centre() {
        let w = hann(8);
        assert_eq!(w.len(), 8);
        assert!(w[0].abs() < 1e-12);
        assert!((w[4] - 1.0).abs() < 1e-12);
        // Periodic: no repeated endpoint, so the window is not symmetric.
        assert!(w[7] > 0.0);
    }

    #[test]
    fn hann_sums_to_half_length() {
        let w = hann(512);
        let sum: f64 = w.iter().sum();
        assert!((sum - 256.0).abs() < 1e-9, "sum = {sum}");
    }

    #[test]
    fn rectangular_is_ones() {
        assert!(rectangular(4).iter().all(|&v| v == 1.0));
    }
}
