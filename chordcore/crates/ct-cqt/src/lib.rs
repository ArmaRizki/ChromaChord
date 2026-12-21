//! Port of the LV-Chordia native audio frontend.
//!
//! Scope: everything that turns canonical mono PCM at 22050 Hz into the
//! `[frames, 288]` hybrid-CQT matrix the ONNX graph consumes.
//!
//! The reference implementation is the JavaScript entry of
//! `openmirlab/lv-chordia` at commit `1401ae53`, which itself mirrors the
//! native librosa/soxr pipeline. Arithmetic that the reference performs in
//! `float32` is reproduced here with explicit `f32` rounding so magnitudes
//! stay comparable; see `fround`.

pub mod cqt;
pub mod fft;
pub mod plan;
pub mod rational;
pub mod resample;
pub mod tuning;
pub mod window;

pub use cqt::{hybrid_cqt, hybrid_cqt_with_progress, Cqt};
pub use plan::{Plan, PlanStore};
pub use rational::RationalResampler;
pub use tuning::{estimate, Tuning};

/// Canonical input rate of the LV-Chordia frontend.
pub const SAMPLE_RATE: u32 = 22_050;
/// Frame hop of the canonical CQT grid.
pub const HOP: usize = 512;
/// Number of CQT bins produced per frame.
pub const BINS: usize = 288;
/// Seconds between consecutive frames.
pub const FRAME_SECONDS: f64 = HOP as f64 / SAMPLE_RATE as f64;

/// `Math.fround`: round a double through `f32` and widen it back.
///
/// The reference does this at every accumulation step of the sparse matmul,
/// so reproducing it is what keeps magnitudes on the same scale.
#[inline]
pub fn fround(x: f64) -> f64 {
    x as f32 as f64
}
