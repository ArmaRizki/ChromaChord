//! `ct-cli eval`: score the pipeline against a labelled corpus.
//!
//! The corpus layout is described in `ct-eval`. This module only drives it:
//! discover the tracks, run each one, print a line per track, then the pooled
//! numbers and, if a baseline report is given, the delta.

use ct_engine::{
    Assets, DecoderConfig, Engine, ObservationScale, SessionConfig, StartMode, FRAME_SECONDS,
};
use ct_eval::report::{Report, TrackResult};
use ct_eval::{discover, evaluate_track, write_lab};
use std::path::PathBuf;

pub struct Options {
    corpus: PathBuf,
    out: Option<PathBuf>,
    baseline: Option<PathBuf>,
    label: String,
    limit: Option<usize>,
    dump: Option<PathBuf>,
    assets: Assets,
    decoder: DecoderConfig,
}

pub fn run(args: &[String]) -> Result<(), String> {
    let options = parse(args)?;
    let tracks = discover(&options.corpus).map_err(|e| e.to_string())?;
    let mut engine = Engine::open_with(&options.assets, SessionConfig::default())
        .map_err(|e| e.to_string())?;
    engine.set_decoder(options.decoder);

    let total = options.limit.unwrap_or(tracks.len()).min(tracks.len());
    println!(
        "{:<32} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8} {:>8}",
        "track", "root", "majmin", "steady", "7th", "full", "bnd F", "off ms", "seg/min", "flicker"
    );

    let mut results: Vec<TrackResult> = Vec::new();
    for track in tracks.iter().take(total) {
        let run = evaluate_track(&mut engine, track)?;
        println!(
            "{:<32} {:>6.1}% {:>6.1}% {:>6.1}% {:>6.1}% {:>6.1}% {:>6.1}% {:>6.0} {:>8.2} {:>8.2}",
            run.id,
            run.score.frames.root * 100.0,
            run.score.frames.majmin * 100.0,
            run.score.frames.majmin_steady * 100.0,
            run.score.frames.seventh * 100.0,
            run.score.frames.full * 100.0,
            run.score.boundaries.f * 100.0,
            run.score.boundaries.mean_abs_offset_sec * 1000.0,
            run.score.segments_per_minute,
            run.score.flicker_per_minute,
        );
        if let Some(dir) = &options.dump {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let path = dir.join(format!("{}.lab", run.id));
            std::fs::write(&path, write_lab(&run.predicted)).map_err(|e| e.to_string())?;
        }
        results.push(TrackResult {
            id: run.id.clone(),
            seconds: run.seconds,
            score: run.score,
            frames: run.frames,
            tuning: run.tuning,
            inference_ms: run.inference_ms,
            decode_ms: run.decode_ms,
            reference_source: run.reference_source.into(),
        });
    }

    let report = Report::new(
        options.corpus.display().to_string(),
        options.label.clone(),
        results,
    );
    print_aggregate(&report);

    if let Some(path) = &options.out {
        std::fs::write(path, report.to_json()).map_err(|e| format!("{}: {e}", path.display()))?;
        eprintln!("wrote {}", path.display());
    }

    if let Some(path) = &options.baseline {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let baseline = Report::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!();
        print!("{}", report.compare(&baseline));
    }

    Ok(())
}

fn print_aggregate(report: &Report) {
    let a = &report.aggregate;
    println!(
        "\n{:<32} {:>6.1}% {:>6.1}% {:>6.1}% {:>6.1}% {:>6.1}% {:>6.1}% {:>6.0} {:>8.2} {:>8.2}",
        format!("pooled ({} tracks)", a.tracks),
        a.root * 100.0,
        a.majmin * 100.0,
        a.majmin_steady * 100.0,
        a.seventh * 100.0,
        a.full * 100.0,
        a.boundaries.f * 100.0,
        a.boundaries.mean_abs_offset_sec * 1000.0,
        a.segments_per_minute,
        a.flicker_per_minute,
    );
    println!(
        "{:.1} s audio, {} labelled frames, {} boundaries (P {:.1}% R {:.1}%), N.C. {:.1}% ref / {:.1}% pred",
        a.seconds,
        a.labelled_frames,
        a.boundaries.reference,
        a.boundaries.precision * 100.0,
        a.boundaries.recall * 100.0,
        a.no_chord_share_ref * 100.0,
        a.no_chord_share_pred * 100.0,
    );
    println!(
        "steady majmin {:.1}% (frames >= 0.25 s from a change); boundary offset {:.0} ms late on average, {:.0} ms absolute",
        a.majmin_steady * 100.0,
        a.boundaries.mean_offset_sec * 1000.0,
        a.boundaries.mean_abs_offset_sec * 1000.0,
    );
    println!(
        "inference {:.0} ms/min, decode {:.0} ms/min",
        a.inference_ms_per_minute, a.decode_ms_per_minute
    );
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut corpus: Option<PathBuf> = None;
    let mut out = None;
    let mut baseline = None;
    let mut label = "default".to_string();
    let mut limit = None;
    let mut dump = None;
    let mut assets = Assets::bundled();
    let mut decoder = DecoderConfig::LEGACY;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let mut value = |name: &str| -> Result<String, String> {
            i += 1;
            args.get(i).cloned().ok_or_else(|| format!("{name} needs a value"))
        };
        match arg.as_str() {
            "-o" | "--json" => out = Some(PathBuf::from(value("--json")?)),
            "--baseline" => baseline = Some(PathBuf::from(value("--baseline")?)),
            "--label" => label = value("--label")?,
            "--limit" => {
                let raw = value("--limit")?;
                limit = Some(raw.parse().map_err(|_| format!("--limit wants a number, got {raw:?}"))?);
            }
            "--dump-labels" => dump = Some(PathBuf::from(value("--dump-labels")?)),
            "--decoder" => decoder = parse_decoder(&value("--decoder")?)?,
            "--dsp" => assets.dsp_dir = PathBuf::from(value("--dsp")?),
            "--dict" => assets.dict_path = PathBuf::from(value("--dict")?),
            "--model" => assets.model_path = PathBuf::from(value("--model")?),
            "-h" | "--help" => {
                println!(
                    "\
ct-cli eval <corpus-dir> [options]

SCORES:
    root, majmin, 7th, full   frame accuracy against the reference timeline
    bnd F                     chord-change agreement within 0.5 s
    seg/min, flicker          how often the chart changes, and how often it
                              produces a segment shorter than 0.3 s

OPTIONS:
    -o, --json <file>     Write the report here
        --baseline <file> Compare against an earlier report
        --label <text>    Name this run in the report
        --limit <n>       Score only the first n tracks
        --dump-labels <dir>  Write the predicted timeline per track as .lab
        --decoder <spec>  start=free, scale=mean, penalty=20, min=0.5,
                          w=1,1,1,1,1,1  ('legacy' for the reference settings)
        --dsp/--dict/--model  Point at other assets
"
                );
                std::process::exit(0);
            }
            other if other.starts_with('-') => return Err(format!("unknown option {other:?}")),
            other => {
                if corpus.is_some() {
                    return Err(format!("unexpected extra argument {other:?}"));
                }
                corpus = Some(PathBuf::from(other));
            }
        }
        i += 1;
    }

    Ok(Options {
        corpus: corpus.ok_or("eval needs a corpus directory")?,
        out,
        baseline,
        label,
        limit,
        dump,
        assets,
        decoder,
    })
}

/// Read a decoder configuration from a `key=value` list.
///
/// Every knob has a reference value, so a spec only names what it changes:
/// `--decoder start=free,penalty=20` is the reference decoder without the
/// sentinel and with a cheaper switch.
fn parse_decoder(spec: &str) -> Result<DecoderConfig, String> {
    let mut config = DecoderConfig::LEGACY;
    if spec.trim() == "legacy" || spec.trim().is_empty() {
        return Ok(config);
    }
    for item in spec.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let (key, raw) = item
            .split_once('=')
            .ok_or_else(|| format!("decoder option {item:?} needs key=value"))?;
        let number = |raw: &str| -> Result<f32, String> {
            raw.parse()
                .map_err(|_| format!("{key} wants a number, got {raw:?}"))
        };
        match key.trim() {
            "start" => {
                config.start = match raw.trim() {
                    "free" => StartMode::Free,
                    "sentinel" | "sentinelled" | "legacy" => StartMode::Sentinelled,
                    other => return Err(format!("start wants free or sentinel, got {other:?}")),
                }
            }
            "scale" => {
                config.observation = match raw.trim() {
                    "sum" | "legacy" => ObservationScale::Sum,
                    "mean" => ObservationScale::Mean,
                    other => return Err(format!("scale wants sum or mean, got {other:?}")),
                }
            }
            "penalty" => config.switch_penalty = number(raw)?,
            "min" => {
                let seconds = number(raw)?;
                config.min_segment_frames = (seconds as f64 / FRAME_SECONDS).round() as usize;
            }
            "w" | "weights" => {
                let parts: Vec<&str> = raw.split(['/', '|', ';', ' ']).filter(|s| !s.is_empty()).collect();
                if parts.len() != 6 {
                    return Err(format!("weights wants six numbers, got {}", parts.len()));
                }
                for (slot, part) in config.head_weights.iter_mut().zip(parts) {
                    *slot = part
                        .parse()
                        .map_err(|_| format!("weight {part:?} is not a number"))?;
                }
            }
            other => return Err(format!("unknown decoder option {other:?}")),
        }
    }
    Ok(config)
}
