//! Command line driver for the chord engine.
//!
//! ```text
//! ct-cli analyze <file> [-o out.json] [--dsp DIR] [--dict FILE] [--model FILE] [--repeat N]
//!                          [--transpose N] [--capo N] [--simplify] [--no-bass] [--no-diagrams]
//! ```
//!
//! `analyze` decodes any supported file, runs the full pipeline and writes the
//! result as JSON. Timing per stage goes to stderr, which is what the M0
//! performance gate is measured with.
//!
//! The display options (`--transpose`, `--capo`, `--simplify`, `--no-bass`,
//! `--no-diagrams`) go through `ct-arrange`, the same code the app calls when
//! the player moves a control.

use ct_arrange::{arrange, Arrangement};
use ct_audio::{decode_file, level_dbfs};
use ct_engine::{Analysis, Assets, Engine, EngineError, SessionConfig};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

mod eval;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        usage();
        return ExitCode::SUCCESS;
    }

    let result = match args[0].as_str() {
        "analyze" => analyze(&args[1..]),
        "eval" => eval::run(&args[1..]),
        other => Err(format!("unknown command {other:?}; try --help")),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ct-cli: {message}");
            ExitCode::FAILURE
        }
    }
}

fn usage() {
    println!(
        "\
ct-cli {version}

USAGE:
    ct-cli analyze <file> [options]
    ct-cli eval <corpus-dir> [options]     (accuracy against labelled songs)

OPTIONS:
    -o, --out <file>     Write JSON here instead of stdout
        --dsp <dir>      Directory with manifest.json and plan files
        --dict <file>    chords.json
        --model <file>   lv_chordia.onnx
        --repeat <n>     Run the pipeline n times and report every run
        --intra-threads <n>
                         ONNX intra-op threads (0 = let ONNX Runtime choose)
        --transpose <n>  Move every chord by n semitones (-6..6, default 0)
        --capo <n>       Capo fret: chord names move down by n (0..7, default 0)
        --simplify       Collapse every chord to major or minor
        --no-bass        Drop slash basses
        --no-diagrams    Leave the guitar diagrams out of the JSON
    -h, --help           Show this message
",
        version = env!("CARGO_PKG_VERSION")
    );
}

struct Options {
    input: PathBuf,
    output: Option<PathBuf>,
    assets: Assets,
    repeat: usize,
    config: SessionConfig,
    arrangement: Arrangement,
}

fn analyze(args: &[String]) -> Result<(), String> {
    let options = parse(args)?;

    let file = decode_file(&options.input)
        .map_err(|e| format!("{}: {e}", options.input.display()))?;

    let canonical = file.canonical();
    let seconds = canonical.len() as f64 / ct_cqt::SAMPLE_RATE as f64;

    eprintln!(
        "input: {} ({:.2}s, {} Hz, {} ch -> 22050 Hz mono, {:.1} dBFS)",
        options.input.display(),
        seconds,
        file.info.sample_rate,
        file.info.channels,
        level_dbfs(&canonical)
    );

    let mut engine = Engine::open_with(&options.assets, options.config).map_err(describe)?;

    let mut last: Option<Analysis> = None;
    for run in 1..=options.repeat {
        let started = Instant::now();
        let analysis = engine
            .analyze_pcm(&canonical, ct_cqt::SAMPLE_RATE)
            .map_err(describe)?;
        let wall = started.elapsed().as_secs_f64();

        let speed = if wall > 0.0 { seconds / wall } else { 0.0 };
        eprintln!(
            "run {run}/{}: {:.0} ms wall ({:.1}x realtime) | resample {:.0} tuning {:.0} plan {:.0} cqt {:.0} infer {:.0} decode {:.0} ms",
            options.repeat,
            wall * 1000.0,
            speed,
            analysis.timings.resample_ms,
            analysis.timings.tuning_ms,
            analysis.timings.plan_ms,
            analysis.timings.cqt_ms,
            analysis.timings.inference_ms,
            analysis.timings.decode_ms,
        );
        eprintln!(
            "  {} frames, {} segments, tuning bin {} ({:+.2})",
            analysis.frames,
            analysis.chords.len(),
            analysis.tuning_bin,
            analysis.tuning
        );
        let longest = analysis
            .chords
            .iter()
            .map(|chord| chord.end_time - chord.start_time)
            .fold(0.0f64, f64::max);
        eprintln!(
            "  {:.2} s of chords, longest {:.2} s, {:.1} segments per second",
            analysis
                .chords
                .iter()
                .map(|chord| chord.end_time - chord.start_time)
                .sum::<f64>(),
            longest,
            analysis.chords.len() as f64 / analysis.duration_seconds.max(1e-9),
        );
        last = Some(analysis);
    }

    let analysis = last.expect("at least one run");
    let mut report = analysis.report();
    // The engine only sees PCM; the source channel count is known here.
    report.audio.channels = Some(file.info.channels as u32);

    let arrangement = options.arrangement;
    if arrangement != Arrangement::default() {
        report = arrange(&report, &arrangement).map_err(|e| e.to_string())?;
        eprintln!(
            "arranged: transpose {:+} capo {}{}{}{}",
            arrangement.transpose,
            arrangement.capo,
            if arrangement.simplify { ", simplified" } else { "" },
            if arrangement.on_bass { "" } else { ", no bass" },
            if arrangement.diagrams { "" } else { ", no diagrams" },
        );
    }

    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;

    match options.output {
        Some(path) => {
            std::fs::write(&path, json)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            eprintln!("wrote {}", path.display());
        }
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(json.as_bytes())
                .and_then(|_| stdout.write_all(b"\n"))
                .map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

fn describe(error: EngineError) -> String {
    error.to_string()
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut input: Option<PathBuf> = None;
    let mut output = None;
    let mut assets = Assets::bundled();
    let mut repeat = 1usize;
    let mut config = SessionConfig::default();
    let mut arrangement = Arrangement::default();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let mut value = |name: &str| -> Result<String, String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };

        match arg.as_str() {
            "-o" | "--out" => output = Some(PathBuf::from(value("--out")?)),
            "--dsp" => assets.dsp_dir = PathBuf::from(value("--dsp")?),
            "--dict" => assets.dict_path = PathBuf::from(value("--dict")?),
            "--model" => assets.model_path = PathBuf::from(value("--model")?),
            "--repeat" => {
                let raw = value("--repeat")?;
                repeat = raw
                    .parse()
                    .map_err(|_| format!("--repeat wants a number, got {raw:?}"))?;
                if repeat == 0 {
                    return Err("--repeat must be at least 1".into());
                }
            }
            "--intra-threads" => {
                let raw = value("--intra-threads")?;
                let threads: usize = raw
                    .parse()
                    .map_err(|_| format!("--intra-threads wants a number, got {raw:?}"))?;
                // 0 means "leave it to ONNX Runtime", which is the old behaviour
                // and the A/B baseline.
                config.intra_threads = (threads > 0).then_some(threads);
            }
            "--transpose" => {
                let raw = value("--transpose")?;
                arrangement.transpose = raw
                    .parse()
                    .map_err(|_| format!("--transpose wants a number, got {raw:?}"))?;
            }
            "--capo" => {
                let raw = value("--capo")?;
                arrangement.capo = raw
                    .parse()
                    .map_err(|_| format!("--capo wants a number, got {raw:?}"))?;
            }
            "--simplify" => arrangement.simplify = true,
            "--no-bass" => arrangement.on_bass = false,
            "--no-diagrams" => arrangement.diagrams = false,
            "-h" | "--help" => {
                usage();
                std::process::exit(0);
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option {other:?}"));
            }
            other => {
                if input.is_some() {
                    return Err(format!("unexpected extra argument {other:?}"));
                }
                input = Some(PathBuf::from(other));
            }
        }
        i += 1;
    }

    arrangement.validate().map_err(|e| e.to_string())?;

    Ok(Options {
        input: input.ok_or("no input file given")?,
        output,
        assets,
        repeat,
        config,
        arrangement,
    })
}
