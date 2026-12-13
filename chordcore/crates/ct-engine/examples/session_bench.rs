//! Measure ONNX session settings on a real song.
//!
//! ```text
//! cargo run --release -p ct-engine --example session_bench -- ../fixtures/song-300s.wav
//! cargo run --release -p ct-engine --example session_bench -- ../fixtures/song-300s.wav --seconds 60
//! ```
//!
//! The CQT is computed once and shared, so only inference time moves between
//! configurations. Each configuration is warmed up once (the first run pays for
//! arena allocation) and then timed `--runs` times; the table reports the best
//! run, which is the least noisy statistic on a desktop that also runs a
//! browser.

use ct_audio::decode_file;
use ct_cqt::plan::PlanStore;
use ct_cqt::{estimate, hybrid_cqt, SAMPLE_RATE};
use ct_model::{ChordModel, SessionConfig};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "../fixtures/song-300s.wav".into());
    let mut seconds: Option<f64> = None;
    let mut runs = 2usize;
    let mut sweep = true;
    let mut only: Option<usize> = None;
    let mut asset_dir: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seconds" => seconds = args.next().and_then(|v| v.parse().ok()),
            "--runs" => runs = args.next().and_then(|v| v.parse().ok()).unwrap_or(2),
            "--threads" => {
                only = args.next().and_then(|v| v.parse().ok());
                sweep = false;
            }
            // Needed when the binary runs somewhere else, e.g. pushed to an
            // Android device, where the compile-time asset path does not exist.
            "--assets" => asset_dir = args.next().map(PathBuf::from),
            "--full" => sweep = false,
            other => panic!("unknown argument {other:?}"),
        }
    }
    let assets = asset_dir.unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .canonicalize()
            .expect("bundled assets")
    });

    let file = decode_file(&path).expect("decode fixture");
    let mut canonical = file.canonical();
    if let Some(limit) = seconds {
        let keep = (limit * f64::from(SAMPLE_RATE)) as usize;
        canonical.truncate(keep.min(canonical.len()));
    }
    let audio_seconds = canonical.len() as f64 / f64::from(SAMPLE_RATE);

    let store = PlanStore::open(assets.join("dsp")).expect("plan tables");
    let tuning = estimate(&canonical);
    let plan = store.load_by_bin(tuning.bin_index).expect("plan");
    let cqt = hybrid_cqt(&canonical, &plan);
    println!(
        "{}: {:.1}s audio, {} CQT frames, tuning bin {}",
        path, audio_seconds, cqt.frames, tuning.bin_index
    );
    for branch in &plan.branches {
        let stage_samples = canonical.len() / (1usize << branch.stage);
        let frames = 1 + stage_samples / branch.hop;
        println!(
            "  branch stage {} rows {:>3} n_fft {:>4} hop {:>3} phase {:>5} frames {}",
            branch.stage, branch.rows, branch.n_fft, branch.hop, branch.phase, frames
        );
    }

    let model_path = assets.join("lv_chordia.onnx");

    let mut configs: Vec<(&str, SessionConfig)> = Vec::new();
    if let Some(threads) = only {
        configs.push((
            "explicit threads",
            SessionConfig {
                intra_threads: Some(threads),
                ..SessionConfig::default()
            },
        ));
    } else if sweep {
        // The shipped default is four threads, so the list below skips four:
        // that row is this one.
        configs.push(("shipped (4 threads)", SessionConfig::default()));
        configs.push((
            "ORT's own choice",
            SessionConfig {
                intra_threads: None,
                ..SessionConfig::default()
            },
        ));
        for threads in [1usize, 2, 6, 8, 12] {
            configs.push((
                match threads {
                    1 => "threads 1",
                    2 => "threads 2",
                    6 => "threads 6 (physical)",
                    8 => "threads 8",
                    _ => "threads 12 (logical)",
                },
                SessionConfig {
                    intra_threads: Some(threads),
                    ..SessionConfig::default()
                },
            ));
        }
        configs.push((
            "no graph optimisation",
            SessionConfig {
                optimize: false,
                ..SessionConfig::default()
            },
        ));
        configs.push((
            "no memory pattern",
            SessionConfig {
                memory_pattern: false,
                ..SessionConfig::default()
            },
        ));
    } else {
        configs.push(("shipped (4 threads)", SessionConfig::default()));
    }

    // The first session in a process pays more than a per-config warm-up can
    // hide: thread-pool start-up, and the 9.6 MB of weights arriving from the
    // page cache. That cost lands on whichever row is first, which is how a
    // config that usually reads 2 556 ms came out at 2 835 ms. Burn a throwaway
    // session so the table compares like with like.
    {
        let mut warm = ChordModel::load(&model_path).expect("load model");
        warm.run(&cqt).expect("process warm-up run");
    }

    println!(
        "\n{:<22} {:>10} {:>10} {:>10} {:>9}",
        "config", "load ms", "best ms", "median ms", "x realtime"
    );
    for (label, config) in configs {
        let load = Instant::now();
        let mut model = ChordModel::load_with(&model_path, config).expect("load model");
        let load_ms = load.elapsed().as_secs_f64() * 1000.0;

        model.run(&cqt).expect("warm-up run");

        let mut times: Vec<f64> = Vec::with_capacity(runs);
        for _ in 0..runs {
            let started = Instant::now();
            model.run(&cqt).expect("timed run");
            times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
        let best = times[0];
        let median = times[times.len() / 2];
        println!(
            "{label:<22} {load_ms:>10.0} {best:>10.0} {median:>10.0} {:>9.1}",
            audio_seconds / (best / 1000.0)
        );
    }
}
