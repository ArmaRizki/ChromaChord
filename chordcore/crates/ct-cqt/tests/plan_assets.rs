//! Integrity checks for the bundled plan tables.
//!
//! These run against the real assets in `chordcore/assets/dsp`. If the assets
//! are absent the tests report and skip, so the crate still builds from a bare
//! checkout.

use ct_cqt::plan::{default_asset_dir, PlanStore};
use ct_cqt::{BINS, HOP, SAMPLE_RATE};

fn store() -> Option<PlanStore> {
    let dir = default_asset_dir();
    if !dir.join("manifest.json").exists() {
        eprintln!("plan assets not present at {}; skipping", dir.display());
        return None;
    }
    Some(PlanStore::open(dir).expect("plan store opens"))
}

#[test]
fn manifest_matches_the_tuning_histogram() {
    let Some(store) = store() else { return };
    let manifest = store.manifest();
    let edges = ct_cqt::tuning::edges();

    assert_eq!(manifest.entries.len(), 100);
    assert_eq!(manifest.tuning_edges.len(), edges.len());

    for (i, (want, got)) in edges.iter().zip(manifest.tuning_edges.iter()).enumerate() {
        assert!(
            (want - got).abs() < 1e-12,
            "edge {i}: histogram {want} vs manifest {got}"
        );
    }
}

#[test]
fn every_plan_loads_and_tiles_the_frame() {
    let Some(store) = store() else { return };
    let plans = store.load_all().expect("all plans load");
    assert_eq!(plans.len(), 100);

    for (i, plan) in plans.iter().enumerate() {
        assert_eq!(plan.bin_index as usize, i, "plan {i} reports another bin index");
        assert_eq!(plan.sample_rate, SAMPLE_RATE);
        assert_eq!(plan.hop as usize, HOP);
        assert_eq!(plan.bins, BINS);
        assert_eq!(plan.branches.len(), 8, "plan {i}");

        // Branch bin ranges must tile 0..288 exactly: no gaps, no overlaps.
        let mut ranges: Vec<(usize, usize)> = plan
            .branches
            .iter()
            .map(|b| (b.start_bin, b.start_bin + b.rows))
            .collect();
        ranges.sort_unstable();

        let mut cursor = 0usize;
        for (start, end) in ranges {
            assert_eq!(start, cursor, "plan {i} has a gap or overlap at {start}");
            cursor = end;
        }
        assert_eq!(cursor, BINS, "plan {i} does not reach the last bin");

        // Stages must start at zero and stay contiguous, otherwise the
        // decimation chain would skip a level.
        let mut stages: Vec<usize> = plan.branches.iter().map(|b| b.stage).collect();
        stages.sort_unstable();
        stages.dedup();
        assert_eq!(stages, (0..=plan.last_stage()).collect::<Vec<_>>());
    }
}

#[test]
fn every_plan_has_well_formed_kernels() {
    let Some(store) = store() else { return };

    for (i, plan) in store.load_all().expect("all plans load").iter().enumerate() {
        for (j, branch) in plan.branches.iter().enumerate() {
            assert!(branch.n_fft.is_power_of_two(), "plan {i} branch {j}");
            assert!(branch.rows > 0, "plan {i} branch {j}");
            assert_eq!(branch.indptr.len(), branch.rows + 1, "plan {i} branch {j}");
            assert_eq!(branch.denominator.len(), branch.rows, "plan {i} branch {j}");
            assert_eq!(branch.indices.len(), branch.real.len(), "plan {i} branch {j}");
            assert_eq!(branch.indices.len(), branch.imag.len(), "plan {i} branch {j}");

            assert_eq!(branch.indptr[0], 0, "plan {i} branch {j}");
            assert_eq!(
                *branch.indptr.last().unwrap() as usize,
                branch.indices.len(),
                "plan {i} branch {j}"
            );
            assert!(
                branch.indptr.windows(2).all(|w| w[0] <= w[1]),
                "plan {i} branch {j} indptr not monotonic"
            );
            assert!(
                branch.denominator.iter().all(|d| *d > 0.0),
                "plan {i} branch {j} has a non-positive divisor"
            );
            assert!(
                branch.real.iter().chain(branch.imag.iter()).all(|v| v.is_finite()),
                "plan {i} branch {j} has a non-finite coefficient"
            );
        }
    }
}

#[test]
fn plans_share_their_stage_layout() {
    let Some(store) = store() else { return };
    let plans = store.load_all().expect("all plans load");

    // The decimation layout is fixed across tunings. Bin splits do move at the
    // extremes (plan 0 is 238/50, plan 99 is 237/51), because the CQT bin edges
    // shift with tuning, so only the stage geometry is compared here.
    let reference = &plans[0];
    for (i, plan) in plans.iter().enumerate().skip(1) {
        assert_eq!(plan.branches.len(), reference.branches.len(), "plan {i}");
        for (a, b) in plan.branches.iter().zip(reference.branches.iter()) {
            assert_eq!(a.n_fft, b.n_fft, "plan {i}");
            assert_eq!(a.hop, b.hop, "plan {i}");
            assert_eq!(a.stage, b.stage, "plan {i}");
            assert_eq!(a.phase, b.phase, "plan {i}");
            assert_eq!(a.window, b.window, "plan {i}");
        }
    }

    // Coverage stays exact regardless of where the splits land.
    for (i, plan) in plans.iter().enumerate() {
        let rows: usize = plan.branches.iter().map(|b| b.rows).sum();
        assert_eq!(rows, BINS, "plan {i}");
    }
}
