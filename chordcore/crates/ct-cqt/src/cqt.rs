//! Hybrid CQT assembly, ported from the reference `cqt.js`.
//!
//! The chain is: canonical PCM at 22050 Hz, then seven 2:1 decimations. Each
//! plan branch points at one of those signals, runs an FFT at its own `n_fft`,
//! and applies a sparse complex kernel to fill a contiguous slice of the
//! 288-bin frame. Branch 0 covers the high bins, later branches cover
//! progressively lower ones on progressively cheaper signals.
//!
//! Accumulation is `f32` per multiply-add, matching the reference's explicit
//! `Math.fround` calls. That is what keeps magnitudes on the scale the ONNX
//! graph was trained on.

use crate::fft::Fft;
use crate::plan::{Branch, Plan, WindowKind};
use crate::resample::Decimator2;
use crate::window;
use crate::{fround, BINS};

/// A `[frames, 288]` CQT matrix in frame-major order.
#[derive(Debug, Clone)]
pub struct Cqt {
    pub data: Vec<f32>,
    pub frames: usize,
    pub bins: usize,
}

impl Cqt {
    /// Borrow one frame.
    pub fn frame(&self, t: usize) -> &[f32] {
        &self.data[t * self.bins..(t + 1) * self.bins]
    }
}

/// Result of one branch before assembly.
struct BranchOutput {
    data: Vec<f32>,
    frames: usize,
    rows: usize,
}

/// Run the full hybrid CQT for `pcm` using `plan`.
///
/// `pcm` must be finite mono `f32` at 22050 Hz with at least two samples.
pub fn hybrid_cqt(pcm: &[f32], plan: &Plan) -> Cqt {
    hybrid_cqt_with_progress(pcm, plan, &mut |_| {})
}

/// Run the full hybrid CQT, reporting how much of the work is done.
///
/// The callback receives a fraction in `0..=1`. It is called once per frame,
/// so a caller that crosses a process or JNI boundary should throttle it.
pub fn hybrid_cqt_with_progress(
    pcm: &[f32],
    plan: &Plan,
    progress: &mut dyn FnMut(f32),
) -> Cqt {
    assert!(pcm.len() >= 2, "CQT needs at least two samples");

    let last_stage = plan.last_stage();
    let decimator = Decimator2::default_quality();

    progress(0.0);

    // signals[0] is the input; signals[k] is k decimations down.
    let mut signals: Vec<Vec<f32>> = Vec::with_capacity(last_stage + 1);
    signals.push(pcm.to_vec());
    for stage in 1..=last_stage {
        let next = decimator.process(&signals[stage - 1]);
        signals.push(next);
        // Decimation is deliberately a small slice of the bar: the branch
        // transforms below are where nearly all of the time goes.
        progress(0.1 * stage as f32 / last_stage as f32);
    }

    let branch_frames: Vec<usize> = plan
        .branches
        .iter()
        .map(|branch| 1 + signals[branch.stage].len() / branch.hop)
        .collect();
    let total_frames: usize = branch_frames.iter().sum();

    let mut done_frames = 0usize;
    let mut outputs: Vec<BranchOutput> = Vec::with_capacity(plan.branches.len());
    for (branch, _) in plan.branches.iter().zip(branch_frames.iter()) {
        let signal = &signals[branch.stage];
        let output = transform_branch(signal, branch, &mut || {
            done_frames += 1;
            let fraction = if total_frames == 0 {
                0.1
            } else {
                0.1 + 0.9 * done_frames as f32 / total_frames as f32
            };
            progress(fraction);
        });
        outputs.push(output);
    }

    let frames = outputs.iter().map(|o| o.frames).min().unwrap_or(0);
    let mut data = vec![0.0f32; frames * BINS];

    for (branch, output) in plan.branches.iter().zip(outputs.iter()) {
        debug_assert_eq!(branch.rows, output.rows);
        for t in 0..frames {
            let src = &output.data[t * output.rows..(t + 1) * output.rows];
            let dst = &mut data[t * BINS + branch.start_bin..t * BINS + branch.start_bin + output.rows];
            dst.copy_from_slice(src);
        }
    }

    progress(1.0);

    Cqt {
        data,
        frames,
        bins: BINS,
    }
}

fn transform_branch(
    signal: &[f32],
    branch: &Branch,
    on_frame: &mut dyn FnMut(),
) -> BranchOutput {
    let frames = 1 + signal.len() / branch.hop;
    let mut data = vec![0.0f32; frames * branch.rows];

    let mut fft = Fft::new(branch.n_fft);
    let weights = match branch.window {
        WindowKind::Hann => Some(window::hann(branch.n_fft)),
        WindowKind::None => None,
    };
    let mut frame = vec![0.0f64; branch.n_fft];

    for t in 0..frames {
        let start = t as isize * branch.hop as isize - branch.n_fft as isize / 2;
        for (j, slot) in frame.iter_mut().enumerate() {
            let idx = start + j as isize;
            let sample = if idx < 0 || idx >= signal.len() as isize {
                0.0
            } else {
                signal[idx as usize] as f64
            };
            *slot = match &weights {
                Some(w) => sample * w[j],
                None => sample,
            };
        }

        fft.forward(&frame);

        // Non-phase branches accumulate magnitude, phase branches accumulate
        // the complex spectrum.
        let magnitude = if branch.phase { None } else { Some(fft.magnitude()) };

        for row in 0..branch.rows {
            let lo = branch.indptr[row] as usize;
            let hi = branch.indptr[row + 1] as usize;

            let mut re = 0.0f32;
            let mut im = 0.0f32;

            for n in lo..hi {
                let k = branch.indices[n] as usize;
                let a = branch.real[n] as f64;
                let b = branch.imag[n] as f64;
                let (c, d) = match magnitude {
                    Some(m) => (m[k] as f64, 0.0),
                    None => (fft.real()[k] as f64, fft.imag()[k] as f64),
                };

                let ac = fround(a * c) as f32;
                let bd = fround(b * d) as f32;
                let ad = fround(a * d) as f32;
                let bc = fround(b * c) as f32;

                re = fround(re as f64 + fround(ac as f64 - bd as f64)) as f32;
                im = fround(im as f64 + fround(ad as f64 + bc as f64)) as f32;
            }

            let den = branch.denominator[row];
            re = fround(re as f64 / den) as f32;
            im = fround(im as f64 / den) as f32;

            data[t * branch.rows + row] = re.hypot(im);
        }

        on_frame();
    }

    BranchOutput {
        data,
        frames,
        rows: branch.rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanStore;

    fn plan_dir() -> Option<std::path::PathBuf> {
        let dir = crate::plan::default_asset_dir();
        if dir.join("manifest.json").exists() {
            Some(dir)
        } else {
            None
        }
    }

    fn sine(freq: f64, seconds: f64) -> Vec<f32> {
        let n = (crate::SAMPLE_RATE as f64 * seconds) as usize;
        (0..n)
            .map(|i| {
                (2.0 * std::f64::consts::PI * freq * i as f64 / crate::SAMPLE_RATE as f64).sin() as f32
            })
            .collect()
    }

    #[test]
    fn frame_count_matches_reference_grid() {
        let Some(dir) = plan_dir() else {
            eprintln!("assets missing; skipping");
            return;
        };
        let store = PlanStore::open(dir).unwrap();
        let plan = store.load_by_bin(50).unwrap();
        let pcm = vec![0.0f32; 22_050];
        let cqt = hybrid_cqt(&pcm, &plan);
        // Every branch has hop 512 on a signal decimated in lockstep, so the
        // frame count is 1 + len/512 regardless of stage.
        assert_eq!(cqt.frames, 1 + 22_050 / 512);
        assert_eq!(cqt.data.len(), cqt.frames * 288);
    }

    #[test]
    fn bins_are_finite_and_non_negative() {
        let Some(dir) = plan_dir() else {
            eprintln!("assets missing; skipping");
            return;
        };
        let store = PlanStore::open(dir).unwrap();
        let plan = store.load_by_bin(50).unwrap();
        let pcm = sine(440.0, 1.0);
        let cqt = hybrid_cqt(&pcm, &plan);
        for (i, v) in cqt.data.iter().enumerate() {
            assert!(v.is_finite(), "bin {i} is {v}");
            assert!(*v >= 0.0, "bin {i} is {v}");
        }
    }

    #[test]
    fn a440_energises_the_right_octave_band() {
        let Some(dir) = plan_dir() else {
            eprintln!("assets missing; skipping");
            return;
        };
        let store = PlanStore::open(dir).unwrap();
        let plan = store.load_by_bin(50).unwrap();
        let pcm = sine(440.0, 2.0);
        let cqt = hybrid_cqt(&pcm, &plan);

        // Average each bin across the steady middle of the signal.
        let mut mean = vec![0.0f64; 288];
        let lo = cqt.frames / 4;
        let hi = cqt.frames * 3 / 4;
        for t in lo..hi {
            for b in 0..288 {
                mean[b] += cqt.frame(t)[b] as f64;
            }
        }
        for v in mean.iter_mut() {
            *v /= (hi - lo) as f64;
        }

        let peak = (0..288)
            .max_by(|a, b| mean[*a].total_cmp(&mean[*b]))
            .unwrap();

        // The plan grid starts at F#0 (bin 0) with 36 bins per octave, so
        // A4 (440 Hz) sits near 36 * log2(440 / 23.12) ~= 153.
        let expected = (36.0 * (440.0f64 / 23.124_651_35).log2()).round() as usize;
        assert!(
            peak.abs_diff(expected) <= 1,
            "peak bin {peak}, expected about {expected}"
        );
    }

    #[test]
    fn progress_is_monotonic_and_finishes_at_one() {
        let Some(dir) = plan_dir() else {
            eprintln!("assets missing; skipping");
            return;
        };
        let store = PlanStore::open(dir).unwrap();
        let plan = store.load_by_bin(50).unwrap();
        let pcm = sine(440.0, 1.0);
        let mut seen = Vec::new();
        let cqt = hybrid_cqt_with_progress(&pcm, &plan, &mut |fraction| {
            seen.push(fraction);
        });

        assert!(cqt.frames > 0);
        assert!(!seen.is_empty());
        assert_eq!(*seen.last().unwrap(), 1.0);
        assert!(
            seen.windows(2).all(|pair| pair[1] >= pair[0]),
            "progress went backwards: {seen:?}"
        );
        assert!(
            seen.iter().all(|fraction| (0.0..=1.0).contains(fraction)),
            "progress left 0..=1: {seen:?}"
        );
    }

    #[test]
    fn low_band_uses_decimated_stages() {
        let Some(dir) = plan_dir() else {
            eprintln!("assets missing; skipping");
            return;
        };
        let store = PlanStore::open(dir).unwrap();
        let plan = store.load_by_bin(50).unwrap();
        // Branches beyond the first must reference later stages, otherwise the
        // early-downsampling chain is not wired up.
        assert!(plan.branches.iter().any(|b| b.stage > 0));
        assert_eq!(plan.last_stage(), plan.branches.iter().map(|b| b.stage).max().unwrap());
    }
}
