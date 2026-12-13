//! Audio input for the chord engine.
//!
//! The engine's canonical input is mono `f32` PCM at 22050 Hz, because that is
//! what the CQT plans are built for. This crate gets an arbitrary file there:
//! decode, downmix, then convert the sample rate with a windowed-sinc
//! polyphase resampler.
//!
//! On Android the shell decodes with `MediaExtractor`/`MediaCodec` and calls
//! the engine with PCM, so only the desktop CLI links the decoder here.

pub mod decode;

pub use ct_cqt::RationalResampler;
pub use decode::{decode_file, AudioError, AudioFile, AudioInfo};

/// Silence threshold in dBFS below which a file is treated as empty.
pub const SILENCE_DBFS: f32 = -60.0;

/// Root-mean-square level of `pcm` in dBFS (0 dBFS is full scale).
pub fn level_dbfs(pcm: &[f32]) -> f32 {
    if pcm.is_empty() {
        return f32::NEG_INFINITY;
    }
    let sum: f64 = pcm.iter().map(|v| (*v as f64) * (*v as f64)).sum();
    let rms = (sum / pcm.len() as f64).sqrt();
    if rms <= 0.0 {
        f32::NEG_INFINITY
    } else {
        20.0 * (rms as f32).log10()
    }
}

/// True when the signal is too quiet to contain anything to transcribe.
pub fn is_silent(pcm: &[f32]) -> bool {
    level_dbfs(pcm) < SILENCE_DBFS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digital_silence_is_minus_infinity() {
        assert_eq!(level_dbfs(&[0.0; 1024]), f32::NEG_INFINITY);
        assert!(is_silent(&[0.0; 1024]));
    }

    #[test]
    fn a_full_scale_square_wave_is_zero_dbfs() {
        let pcm: Vec<f32> = (0..1024).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
        assert!((level_dbfs(&pcm)).abs() < 1e-6);
        assert!(!is_silent(&pcm));
    }

    #[test]
    fn a_half_scale_tone_is_about_minus_nine_dbfs() {
        let pcm: Vec<f32> = (0..44100)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44100.0).sin())
            .collect();
        let level = level_dbfs(&pcm);
        // RMS of a sine at amplitude 0.5 is 0.5/sqrt(2), i.e. -9.03 dBFS.
        assert!((level + 9.03).abs() < 0.1, "level {level}");
    }
}
