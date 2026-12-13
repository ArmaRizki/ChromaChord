//! The chord analysis pipeline.
//!
//! One call takes mono PCM and returns timed chord segments:
//!
//! ```text
//! PCM 22.05 kHz -> tuning -> plan -> hybrid CQT -> ONNX -> Viterbi -> segments
//! ```
//!
//! Everything the pipeline needs is loaded once in [`Engine::open`], so a second
//! song costs no asset IO. The heavy tables (a CQT plan) are cached by tuning
//! bin, because consecutive songs usually pick the same one.

use ct_cqt::plan::{PlanError, PlanStore};
use ct_cqt::{estimate, hybrid_cqt, Plan, RationalResampler, SAMPLE_RATE};
use ct_decode::{decode, DictError, Dictionary, RawSegment};
use ct_model::{ChordModel, ModelError};
use ct_rhythm::{infer, Change, Rhythm};
use ct_taxonomy::{ChordType, Shape, TypeSource};

pub use ct_guitar::{voicings, Query, Voicing};
pub use ct_model::SessionConfig;

/// How many guitar shapes a diagram carries by default.
pub const DIAGRAM_LIMIT: usize = 3;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Instant;

/// Errors from the analysis pipeline.
#[derive(Debug)]
pub enum EngineError {
    /// A CQT plan could not be loaded.
    Plan(PlanError),
    /// The chord dictionary could not be loaded.
    Dictionary(DictError),
    /// The model could not be loaded or run.
    Model(ModelError),
    /// The PCM handed to the engine is unusable.
    Input(String),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Plan(e) => write!(f, "cqt plan: {e}"),
            EngineError::Dictionary(e) => write!(f, "chord dictionary: {e}"),
            EngineError::Model(e) => write!(f, "{e}"),
            EngineError::Input(msg) => write!(f, "audio input: {msg}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<PlanError> for EngineError {
    fn from(value: PlanError) -> Self {
        EngineError::Plan(value)
    }
}

impl From<DictError> for EngineError {
    fn from(value: DictError) -> Self {
        EngineError::Dictionary(value)
    }
}

impl From<ModelError> for EngineError {
    fn from(value: ModelError) -> Self {
        EngineError::Model(value)
    }
}

type Result<T> = std::result::Result<T, EngineError>;

/// One chord over a time range.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordSegment {
    /// Start time in seconds.
    pub start_time: f64,
    /// End time in seconds.
    pub end_time: f64,
    /// First frame of the segment.
    pub start_frame: usize,
    /// One past the last frame of the segment.
    pub end_frame: usize,
    /// Dictionary label, e.g. `C:min7` or `N`.
    pub name: String,
    /// Index into the dictionary.
    pub entry: usize,
    /// True for the no-chord sentinel.
    pub is_no_chord: bool,
    /// Pitch class of the root, `None` for the sentinel.
    pub root: Option<u8>,
    /// The app's chord type this label maps to.
    pub chord_type: ChordType,
    /// Whether the mapping was exact or the nearest available type.
    pub type_source: TypeSource,
    /// Slash bass pitch class, `None` when it matches the root.
    pub bass: Option<u8>,
}

/// Wall-clock cost of each pipeline stage, in milliseconds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    pub resample_ms: f64,
    pub tuning_ms: f64,
    pub plan_ms: f64,
    pub cqt_ms: f64,
    pub inference_ms: f64,
    pub decode_ms: f64,
    pub rhythm_ms: f64,
    pub total_ms: f64,
}

/// The result of analysing one song.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub chords: Vec<ChordSegment>,
    /// Bar grid and meter inferred from the chord change times.
    pub rhythm: Rhythm,
    /// Tuning offset selected by the estimator, in histogram units.
    pub tuning: f64,
    /// Index of the selected CQT plan.
    pub tuning_bin: usize,
    /// CQT frames analysed.
    pub frames: usize,
    /// Seconds per frame.
    pub frame_seconds: f64,
    /// Duration of the input audio.
    pub duration_seconds: f64,
    /// Duration covered by the analysed frames.
    pub analyzed_seconds: f64,
    /// Sample rate of the canonical PCM the pipeline ran on.
    pub sample_rate: u32,
    pub timings: Timings,
}

/// Version of the JSON contract [`Analysis::report`] emits.
pub const SCHEMA_VERSION: u32 = 2;

/// Sample rate of the canonical PCM the pipeline runs on.
pub const CANONICAL_SAMPLE_RATE: u32 = ct_cqt::SAMPLE_RATE;

/// The JSON the app consumes, shaped by
/// `docs/chord-detection/schemas/analysis-result.schema.json` v2.
///
/// [`Analysis`] carries diagnostics that the contract does not require, and
/// frames that the app never sees; this is the part that crosses the FFI
/// boundary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub version: u32,
    pub audio: AudioInfo,
    pub rhythm: Rhythm,
    pub segments: Vec<ReportSegment>,
    /// One entry per distinct chord in the song, in order of first appearance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagrams: Vec<ChordDiagram>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Diagnostics>,
}

/// Guitar shapes for one chord.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordDiagram {
    pub root: u8,
    #[serde(rename = "type")]
    pub chord_type: ChordType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bass: Option<u8>,
    /// Capo the fret numbers are relative to.
    pub capo: u8,
    pub voicings: Vec<Voicing>,
}

/// What the app needs to know about the file it analysed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub duration_sec: f64,
    pub sample_rate: u32,
    /// Source channel count, when the caller knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channels: Option<u32>,
}

/// One chord in the contract's vocabulary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSegment {
    pub start_sec: f64,
    pub end_sec: f64,
    /// Pitch class 0..11, or 127 for "no chord".
    pub root: u8,
    #[serde(rename = "type")]
    pub chord_type: ChordType,
    /// Slash bass pitch class, omitted when it matches the root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bass: Option<u8>,
    /// The dictionary label the model produced, e.g. `C:min7`.
    pub raw_label: String,
    pub type_source: TypeSource,
}

/// Stage timings and tuning details, useful on a device and in a bug report.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub tuning: f64,
    pub tuning_bin: usize,
    pub frames: usize,
    pub frame_seconds: f64,
    pub analyzed_seconds: f64,
    pub timings: Timings,
}

impl Analysis {
    /// Build the contract-shaped report. `channels` is unknown to the engine,
    /// so it stays empty unless the caller fills it in.
    pub fn report(&self) -> Report {
        let segments: Vec<ReportSegment> = self.chords.iter().map(ReportSegment::from).collect();
        Report {
            version: SCHEMA_VERSION,
            audio: AudioInfo {
                duration_sec: self.duration_seconds,
                sample_rate: self.sample_rate,
                channels: None,
            },
            rhythm: self.rhythm.clone(),
            diagrams: diagrams_for(&segments, 0, DIAGRAM_LIMIT),
            segments,
            diagnostics: Some(Diagnostics {
                tuning: self.tuning,
                tuning_bin: self.tuning_bin,
                frames: self.frames,
                frame_seconds: self.frame_seconds,
                analyzed_seconds: self.analyzed_seconds,
                timings: self.timings.clone(),
            }),
        }
    }
}

/// Build one diagram per distinct chord, in order of first appearance.
///
/// Deduplicating keeps the JSON small: a four-chord song carries four
/// diagrams, not one per segment.
pub fn diagrams_for(segments: &[ReportSegment], capo: u8, limit: usize) -> Vec<ChordDiagram> {
    let mut diagrams: Vec<ChordDiagram> = Vec::new();

    for segment in segments {
        if segment.chord_type == ChordType::NoChord {
            continue;
        }
        let seen = diagrams.iter().any(|d| {
            d.root == segment.root && d.chord_type == segment.chord_type && d.bass == segment.bass
        });
        if seen {
            continue;
        }

        let voicings = voicings(
            &Query::new(segment.root, segment.chord_type.intervals())
                .with_bass(segment.bass)
                .with_capo(capo)
                .with_limit(limit),
        );
        diagrams.push(ChordDiagram {
            root: segment.root,
            chord_type: segment.chord_type,
            bass: segment.bass,
            capo,
            voicings,
        });
    }

    diagrams
}

impl From<&ChordSegment> for ReportSegment {
    fn from(segment: &ChordSegment) -> Self {
        ReportSegment {
            start_sec: segment.start_time,
            end_sec: segment.end_time,
            root: segment.root.unwrap_or(127),
            chord_type: segment.chord_type,
            bass: segment.bass,
            raw_label: segment.name.clone(),
            type_source: segment.type_source,
        }
    }
}

/// Where the engine's assets live.
#[derive(Debug, Clone)]
pub struct Assets {
    /// Directory holding `manifest.json` and the plan files.
    pub dsp_dir: PathBuf,
    /// Path to `chords.json`.
    pub dict_path: PathBuf,
    /// Path to the ONNX model.
    pub model_path: PathBuf,
}

impl Assets {
    /// The copies bundled beside the workspace.
    pub fn bundled() -> Self {
        Self {
            dsp_dir: ct_cqt::plan::default_asset_dir(),
            dict_path: ct_decode::dict::default_asset_path(),
            model_path: ct_model::default_asset_path(),
        }
    }
}

/// A loaded, reusable analysis engine.
pub struct Engine {
    assets: Assets,
    store: PlanStore,
    dict: Dictionary,
    model: ChordModel,
    cached_plan: Option<Plan>,
}

impl Engine {
    /// Load the plan tables, dictionary and model with the default ONNX
    /// session settings.
    pub fn open(assets: &Assets) -> Result<Self> {
        Self::open_with(assets, SessionConfig::default())
    }

    /// Load with explicit ONNX session settings.
    pub fn open_with(assets: &Assets, config: SessionConfig) -> Result<Self> {
        Ok(Self {
            assets: assets.clone(),
            store: PlanStore::open(&assets.dsp_dir)?,
            dict: Dictionary::load(&assets.dict_path)?,
            model: ChordModel::load_with(&assets.model_path, config)?,
            cached_plan: None,
        })
    }

    /// Load from the assets bundled beside the workspace.
    pub fn open_default() -> Result<Self> {
        Self::open(&Assets::bundled())
    }

    /// Paths this engine was configured with, for diagnostics.
    pub fn assets(&self) -> &Assets {
        &self.assets
    }

    /// Number of dictionary entries.
    pub fn dictionary_len(&self) -> usize {
        self.dict.len()
    }

    fn plan_for(&mut self, bin: usize) -> Result<&Plan> {
        let needs_load = match &self.cached_plan {
            Some(plan) => plan.bin_index as usize != bin,
            None => true,
        };
        if needs_load {
            self.cached_plan = Some(self.store.load_by_bin(bin)?);
        }
        Ok(self.cached_plan.as_ref().expect("plan just loaded"))
    }

    /// Analyse mono PCM. Any rate is accepted; it is converted to 22050 Hz.
    ///
    /// Silence short-circuits to an empty chord list: running the model on a
    /// flat signal would only produce a stream of no-chord frames, and the
    /// caller can present "no audio" without waiting for it.
    pub fn analyze_pcm(&mut self, pcm: &[f32], sample_rate: u32) -> Result<Analysis> {
        if pcm.len() < 2 {
            return Err(EngineError::Input(format!(
                "need at least two samples, got {}",
                pcm.len()
            )));
        }
        if sample_rate == 0 {
            return Err(EngineError::Input("sample rate must be positive".into()));
        }

        let started = Instant::now();
        let mut timings = Timings::default();

        // 1. Canonical rate.
        let stage = Instant::now();
        let canonical: Vec<f32> = if sample_rate == SAMPLE_RATE {
            pcm.to_vec()
        } else {
            RationalResampler::new(sample_rate, SAMPLE_RATE).process(pcm)
        };
        timings.resample_ms = millis(stage);

        if canonical.len() < 2 {
            return Err(EngineError::Input("audio is too short to analyse".into()));
        }

        let duration_seconds = canonical.len() as f64 / SAMPLE_RATE as f64;

        if ct_audio_silent(&canonical) {
            timings.total_ms = millis(started);
            return Ok(Analysis {
                chords: Vec::new(),
                // No changes to infer from, and no bars to draw: the fallback
                // grid still names 4/4 at 120 BPM so the UI has a meter.
                rhythm: infer(&[], 0.0),
                tuning: 0.0,
                tuning_bin: 50,
                frames: 0,
                frame_seconds: ct_cqt::FRAME_SECONDS,
                duration_seconds,
                analyzed_seconds: 0.0,
                sample_rate: SAMPLE_RATE,
                timings,
            });
        }

        // 2. Tuning, which selects the CQT plan.
        let stage = Instant::now();
        let tuning = estimate(&canonical);
        timings.tuning_ms = millis(stage);

        // 3. Plan and CQT.
        let stage = Instant::now();
        let plan = self.plan_for(tuning.bin_index)?;
        timings.plan_ms = millis(stage);

        let stage = Instant::now();
        let cqt = hybrid_cqt(&canonical, plan);
        timings.cqt_ms = millis(stage);
        if cqt.frames == 0 {
            return Err(EngineError::Input("audio produced no CQT frames".into()));
        }

        // 4. Head probabilities.
        let stage = Instant::now();
        let probabilities = self.model.run(&cqt)?;
        timings.inference_ms = millis(stage);

        // 5. Sequence decoding.
        let stage = Instant::now();
        let raw = decode(&probabilities, &self.dict);
        timings.decode_ms = millis(stage);

        let chords = postprocess(raw, &self.dict);

        // 6. Bar grid from the chord change times. The decoder knows when a
        //    chord starts, not which beat that is; the rhythm layer supplies
        //    tempo, meter and the downbeat phase from those times alone.
        let stage = Instant::now();
        let mut chords = chords;
        let rhythm = {
            let changes: Vec<Change<'_>> = chords
                .iter()
                .filter(|segment| !segment.is_no_chord)
                .map(|segment| Change {
                    time_seconds: segment.start_time,
                    name: segment.name.as_str(),
                })
                .collect();
            infer(&changes, duration_seconds)
        };
        // 7. Notate: the chart's change times are the bar builder's change
        //    times, so a chord cannot end 20 ms into the next bar.
        notate_segments(&mut chords, &rhythm);
        timings.rhythm_ms = millis(stage);
        timings.total_ms = millis(started);

        Ok(Analysis {
            chords,
            rhythm,
            tuning: tuning.tuning,
            tuning_bin: tuning.bin_index,
            frames: cqt.frames,
            frame_seconds: ct_cqt::FRAME_SECONDS,
            duration_seconds,
            analyzed_seconds: cqt.frames as f64 * ct_cqt::FRAME_SECONDS,
            sample_rate: SAMPLE_RATE,
            timings,
        })
    }
}

fn millis(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// Silence gate, kept here so the engine does not depend on the file decoder.
fn ct_audio_silent(pcm: &[f32]) -> bool {
    let sum: f64 = pcm.iter().map(|v| (*v as f64) * (*v as f64)).sum();
    let rms = (sum / pcm.len() as f64).sqrt();
    if rms <= 0.0 {
        return true;
    }
    let dbfs = 20.0 * rms.log10();
    dbfs < -60.0
}

/// Turn raw decoder output into the public segment list.
///
/// The reference decoder forces frame 0 to the no-chord sentinel, which shows
/// up as a one-frame "N" at the very start of every song. Dropping it and
/// pulling the next chord back to zero keeps the timeline contiguous and gives
/// the UI something sane to draw.
fn postprocess(raw: Vec<RawSegment>, dict: &Dictionary) -> Vec<ChordSegment> {
    let mut segments: Vec<RawSegment> = Vec::with_capacity(raw.len());

    for segment in raw {
        match segments.last_mut() {
            // Merge neighbouring segments that resolve to the same entry.
            Some(previous) if previous.entry == segment.entry => {
                previous.end_frame = segment.end_frame;
            }
            _ => segments.push(segment),
        }
    }

    if segments.len() >= 2 {
        let leading = segments[0];
        if dict.entries[leading.entry].is_no_chord() && leading.frames() <= 2 {
            segments.remove(0);
            segments[0].start_frame = 0;
        }
    }

    segments
        .into_iter()
        .map(|segment| {
            let entry = &dict.entries[segment.entry];
            let (chord_type, type_source) = if entry.is_no_chord() {
                (ChordType::NoChord, TypeSource::NoChord)
            } else {
                ct_taxonomy::classify(&Shape {
                    quality: entry.quality,
                    seventh: entry.seventh,
                    ninth: entry.ninth,
                    eleventh: entry.eleventh,
                    thirteenth: entry.thirteenth,
                })
            };

            ChordSegment {
                start_time: segment.start_frame as f64 * ct_cqt::FRAME_SECONDS,
                end_time: segment.end_frame as f64 * ct_cqt::FRAME_SECONDS,
                start_frame: segment.start_frame,
                end_frame: segment.end_frame,
                name: entry.name.clone(),
                entry: segment.entry,
                is_no_chord: entry.is_no_chord(),
                root: entry.root,
                chord_type,
                type_source,
                bass: entry.bass,
            }
        })
        .collect()
}

/// Move the change times onto the beat grid, exactly as the bar builder does.
///
/// The decoder reports when a chord starts, not which beat that is, and its
/// times carry 20..80 ms of jitter. Left alone, a change 40 ms after a bar line
/// appears as a sliver at the end of one bar *and* at the start of the next, so
/// a bar that holds two chords is drawn with four. Snapping here keeps
/// `segments` and `rhythm.bars` describing the same performance, which is what
/// the app intersects to draw the chart.
///
/// Times are notation, not measurement: the frames stay as the decoder saw
/// them and are only re-derived to the nearest frame, so nothing downstream
/// reads a time that is off the grid.
fn notate_segments(segments: &mut [ChordSegment], rhythm: &Rhythm) {
    let mut previous = f64::NEG_INFINITY;
    for segment in segments.iter_mut() {
        let snapped = rhythm.snap_time(segment.start_time);
        let start = if snapped > previous + 1e-9 {
            snapped
        } else {
            // Two changes would share a line; the later one moves to the next.
            rhythm.next_beat_after(previous).max(segment.start_time)
        };
        segment.start_time = start.max(0.0);
        previous = segment.start_time;
    }

    for index in 0..segments.len() {
        let end = segments
            .get(index + 1)
            .map(|next| next.start_time)
            .unwrap_or(segments[index].end_time);
        segments[index].end_time = end;
        segments[index].start_frame = frame_at(segments[index].start_time);
        segments[index].end_frame = frame_at(end);
    }
}

/// The frame a notated time falls in, rounded to the nearest one.
fn frame_at(seconds: f64) -> usize {
    (seconds / ct_cqt::FRAME_SECONDS).round().max(0.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Option<Engine> {
        match Engine::open_default() {
            Ok(engine) => Some(engine),
            Err(e) => {
                eprintln!("assets unavailable ({e}); skipping");
                None
            }
        }
    }

    fn tone(freq: f64, seconds: f64) -> Vec<f32> {
        let n = (SAMPLE_RATE as f64 * seconds) as usize;
        (0..n)
            .map(|i| {
                (2.0 * std::f64::consts::PI * freq * i as f64 / SAMPLE_RATE as f64).sin() as f32
            })
            .collect()
    }

    #[test]
    fn silence_returns_no_chords() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine
            .analyze_pcm(&vec![0.0f32; SAMPLE_RATE as usize], SAMPLE_RATE)
            .expect("silence analyses");
        assert!(analysis.chords.is_empty());
        assert_eq!(analysis.frames, 0);
        assert!((analysis.duration_seconds - 1.0).abs() < 1e-6);
    }

    #[test]
    fn segments_cover_the_analysed_timeline() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine.analyze_pcm(&tone(440.0, 2.0), SAMPLE_RATE).unwrap();

        assert!(!analysis.chords.is_empty());
        assert_eq!(analysis.chords.first().unwrap().start_frame, 0);
        assert_eq!(
            analysis.chords.last().unwrap().end_frame,
            analysis.frames,
            "chords must reach the last frame"
        );
        for pair in analysis.chords.windows(2) {
            assert_eq!(pair[0].end_frame, pair[1].start_frame);
            assert!(pair[0].end_time <= pair[1].start_time);
        }
        for chord in &analysis.chords {
            assert!(chord.end_time > chord.start_time);
        }
    }

    #[test]
    fn times_follow_the_notated_grid() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine.analyze_pcm(&tone(330.0, 1.0), SAMPLE_RATE).unwrap();
        for chord in &analysis.chords {
            // Times are notation, so they are not frame-quantised any more;
            // each frame index is the nearest one.
            let start = chord.start_frame as f64 * ct_cqt::FRAME_SECONDS;
            let end = chord.end_frame as f64 * ct_cqt::FRAME_SECONDS;
            assert!((chord.start_time - start).abs() <= 0.5 * ct_cqt::FRAME_SECONDS + 1e-12);
            assert!((chord.end_time - end).abs() <= 0.5 * ct_cqt::FRAME_SECONDS + 1e-12);
        }
        assert!(analysis.analyzed_seconds > 0.0);
        assert!(analysis.duration_seconds > 0.0);
    }

    #[test]
    fn notation_pulls_a_late_change_onto_the_bar_line() {
        // 4/4 at 120 BPM: beat lines every 0.5 s, bar lines every 2 s. These
        // are the change times the decoder really produced for a song whose
        // chords change on every half bar.
        let rhythm = Rhythm {
            meter: ct_rhythm::Meter::FourFour,
            tempo_bpm: 120.0,
            beat_seconds: 0.5,
            bar_seconds: 2.0,
            first_downbeat_seconds: 0.0,
            beat_fit: 1.0,
            bar_fit: 1.0,
            bars: Vec::new(),
        };
        let mut segments = vec![
            chord(0.0, 1.045, "C:maj"),
            chord(1.045, 2.020, "G:maj"),
            chord(2.020, 2.926, "A:min/b3"),
            chord(2.926, 3.971, "F:maj"),
        ];

        notate_segments(&mut segments, &rhythm);

        let starts: Vec<f64> = segments.iter().map(|s| s.start_time).collect();
        assert_eq!(starts, vec![0.0, 1.0, 2.0, 3.0]);
        // Each segment now ends where the next one starts, so a bar can never
        // contain a two-millisecond fragment of the previous chord.
        for pair in segments.windows(2) {
            assert_eq!(pair[0].end_time, pair[1].start_time);
        }
        assert_eq!(segments.last().unwrap().end_time, 3.971);
    }

    fn chord(start: f64, end: f64, name: &str) -> ChordSegment {
        ChordSegment {
            start_time: start,
            end_time: end,
            start_frame: (start / ct_cqt::FRAME_SECONDS).round() as usize,
            end_frame: (end / ct_cqt::FRAME_SECONDS).round() as usize,
            name: name.into(),
            entry: 0,
            is_no_chord: false,
            root: Some(0),
            chord_type: ChordType::Maj,
            type_source: ct_taxonomy::TypeSource::Exact,
            bass: None,
        }
    }

    #[test]
    fn a_44k_input_is_converted() {
        let Some(mut engine) = engine() else { return };
        let n = 44_100usize;
        let pcm: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / 44_100.0).sin() as f32)
            .collect();
        let analysis = engine.analyze_pcm(&pcm, 44_100).unwrap();
        assert_eq!(analysis.sample_rate, SAMPLE_RATE);
        assert!((analysis.duration_seconds - 1.0).abs() < 0.01);
        assert!(analysis.timings.resample_ms > 0.0);
    }

    #[test]
    fn too_short_input_is_rejected() {
        let Some(mut engine) = engine() else { return };
        assert!(matches!(
            engine.analyze_pcm(&[0.5], SAMPLE_RATE),
            Err(EngineError::Input(_))
        ));
        assert!(matches!(
            engine.analyze_pcm(&[0.5, 0.5], 0),
            Err(EngineError::Input(_))
        ));
    }

    #[test]
    fn silence_still_names_a_meter_but_has_no_bars() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine
            .analyze_pcm(&vec![0.0f32; SAMPLE_RATE as usize], SAMPLE_RATE)
            .unwrap();

        assert_eq!(analysis.rhythm.meter.label(), "4/4");
        assert!(analysis.rhythm.bars.is_empty());
        assert!(analysis.rhythm.tempo_bpm > 0.0);
        assert_eq!(analysis.timings.rhythm_ms, 0.0);
    }

    #[test]
    fn bars_tile_the_audio_duration() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine.analyze_pcm(&tone(440.0, 3.0), SAMPLE_RATE).unwrap();
        let bars = &analysis.rhythm.bars;

        assert!(!bars.is_empty(), "no bars for {:?}", analysis.rhythm);
        assert_eq!(bars[0].start_seconds, 0.0);
        for pair in bars.windows(2) {
            assert!((pair[0].end_seconds - pair[1].start_seconds).abs() < 1e-9);
        }
        assert!(
            (bars.last().unwrap().end_seconds - analysis.duration_seconds).abs() < 1e-6,
            "bars end at {} s, audio is {} s",
            bars.last().unwrap().end_seconds,
            analysis.duration_seconds
        );
    }

    #[test]
    fn bars_hold_exactly_the_segments_that_fall_inside_them() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine.analyze_pcm(&tone(440.0, 3.0), SAMPLE_RATE).unwrap();
        let report = analysis.report();

        for bar in &report.rhythm.bars {
            let expected: Vec<(&str, f64, f64)> = report
                .segments
                .iter()
                // A bar's list names the chords that sound in it; the no-chord
                // sentinel is silence, and the chart draws that as N.C. from
                // the segments themselves.
                .filter(|segment| segment.chord_type != ChordType::NoChord)
                .filter_map(|segment| {
                    let from = segment.start_sec.max(bar.start_seconds);
                    let to = segment.end_sec.min(bar.end_seconds);
                    (to > from + 1e-9).then_some((segment.raw_label.as_str(), from, to))
                })
                .collect();

            assert_eq!(
                bar.chords.len(),
                expected.len(),
                "bar {} holds {} chords, the segments say {}",
                bar.index,
                bar.chords.len(),
                expected.len()
            );
            for (actual, want) in bar.chords.iter().zip(&expected) {
                assert_eq!(actual.name, want.0);
                assert!((actual.start_seconds - want.1).abs() < 1e-9);
                assert!((actual.end_seconds - want.2).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn the_report_follows_schema_v2() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine.analyze_pcm(&tone(440.0, 2.0), SAMPLE_RATE).unwrap();
        let report = analysis.report();

        assert_eq!(report.version, SCHEMA_VERSION);
        assert_eq!(report.audio.sample_rate, SAMPLE_RATE);
        assert!((report.audio.duration_sec - analysis.duration_seconds).abs() < 1e-12);
        assert_eq!(report.segments.len(), analysis.chords.len());
        assert!(!report.segments.is_empty());

        for (segment, chord) in report.segments.iter().zip(&analysis.chords) {
            assert!((segment.start_sec - chord.start_time).abs() < 1e-12);
            assert!((segment.end_sec - chord.end_time).abs() < 1e-12);
            assert_eq!(segment.raw_label, chord.name);
            assert_eq!(segment.chord_type, chord.chord_type);
            assert_eq!(segment.type_source, chord.type_source);

            if chord.is_no_chord {
                assert_eq!(segment.root, 127);
                assert_eq!(segment.chord_type, ChordType::NoChord);
                assert_eq!(segment.type_source, TypeSource::NoChord);
            } else {
                assert!(segment.root < 12, "root {} out of range", segment.root);
                assert_ne!(segment.chord_type, ChordType::NoChord);
                assert_ne!(segment.type_source, TypeSource::NoChord);
                assert!(!segment.raw_label.is_empty());
                // A slash bass is never the root.
                if let Some(bass) = segment.bass {
                    assert!(bass < 12);
                    assert_ne!(bass, segment.root);
                }
            }
        }
    }

    #[test]
    fn the_report_serializes_with_the_contract_field_names() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine.analyze_pcm(&tone(440.0, 2.0), SAMPLE_RATE).unwrap();
        let json = serde_json::to_value(analysis.report()).unwrap();

        for key in ["version", "audio", "rhythm", "segments", "diagnostics"] {
            assert!(json.get(key).is_some(), "missing {key}");
        }
        assert_eq!(json["version"], 2);
        assert!(json["audio"].get("durationSec").is_some());
        assert!(json["audio"].get("sampleRate").is_some());
        assert!(json["rhythm"].get("tempoBpm").is_some());
        assert!(json["rhythm"].get("barSeconds").is_some());
        assert!(json["rhythm"].get("firstDownbeatSec").is_some());

        let first = &json["segments"][0];
        for key in ["startSec", "endSec", "root", "type", "rawLabel", "typeSource"] {
            assert!(first.get(key).is_some(), "segment missing {key}");
        }
        assert!(first["type"].is_string());
        assert!(first["typeSource"].is_string());
    }

    #[test]
    fn a_silent_song_reports_an_empty_segment_list() {
        let Some(mut engine) = engine() else { return };
        let analysis = engine
            .analyze_pcm(&vec![0.0f32; SAMPLE_RATE as usize], SAMPLE_RATE)
            .unwrap();
        let report = analysis.report();

        assert!(report.segments.is_empty());
        assert!(report.rhythm.bars.is_empty());
        assert_eq!(report.version, SCHEMA_VERSION);
    }

    /// A dictionary holding one entry per shape the model can produce, taken
    /// from the real `chords.json` arrays.
    fn rich_dictionary() -> Dictionary {
        let json = r#"[
            {"array":[0,-1,-1,-1,-1,-1],"name":"N"},
            {"array":[1,0,1,0,0,0],"name":"C:maj7"},
            {"array":[13,0,2,0,0,0],"name":"C:min7"},
            {"array":[1,0,2,0,0,0],"name":"C:7"},
            {"array":[49,0,2,0,0,0],"name":"C:hdim7"},
            {"array":[49,0,3,0,0,0],"name":"C:dim7"},
            {"array":[1,0,2,1,0,0],"name":"C:9"},
            {"array":[1,0,2,1,1,0],"name":"C:11"},
            {"array":[1,0,2,1,1,1],"name":"C:13"},
            {"array":[25,0,0,0,0,0],"name":"C:sus4"},
            {"array":[37,0,0,0,0,0],"name":"C:sus2"},
            {"array":[61,0,0,0,0,0],"name":"C:aug"},
            {"array":[49,0,0,0,0,0],"name":"C:dim"},
            {"array":[13,3,0,0,0,0],"name":"C:min/b3"}
        ]"#;
        Dictionary::from_json(json).expect("dictionary parses")
    }

    #[test]
    fn every_dictionary_shape_maps_to_a_chord_type() {
        let dict = rich_dictionary();
        let raw: Vec<RawSegment> = (1..dict.entries.len())
            .map(|entry| RawSegment {
                start_frame: (entry - 1) * 100,
                end_frame: entry * 100,
                entry,
            })
            .collect();

        let segments = postprocess(raw, &dict);
        assert_eq!(segments.len(), dict.entries.len() - 1);

        let expected = [
            ("C:maj7", ChordType::Maj7, TypeSource::Exact),
            ("C:min7", ChordType::Min7, TypeSource::Exact),
            ("C:7", ChordType::Seven, TypeSource::Exact),
            ("C:hdim7", ChordType::Min7Flat5, TypeSource::Exact),
            ("C:dim7", ChordType::Dim7, TypeSource::Exact),
            ("C:9", ChordType::SevenNine, TypeSource::Exact),
            // No `11` in the app's vocabulary: the 11th is the tone dropped.
            ("C:11", ChordType::SevenNine, TypeSource::Nearest),
            // No `13` either, but the thirteenth is what a musician writes.
            ("C:13", ChordType::SevenThirteen, TypeSource::Nearest),
            ("C:sus4", ChordType::Sus4, TypeSource::Exact),
            ("C:sus2", ChordType::OneTwoFive, TypeSource::Exact),
            ("C:aug", ChordType::Aug, TypeSource::Exact),
            ("C:dim", ChordType::Dim, TypeSource::Exact),
            ("C:min/b3", ChordType::Min, TypeSource::Exact),
        ];

        for (segment, (name, chord_type, source)) in segments.iter().zip(expected) {
            assert_eq!(segment.name, name);
            assert_eq!(segment.chord_type, chord_type, "{name}");
            assert_eq!(segment.type_source, source, "{name}");
            assert_eq!(segment.root, Some(0), "{name}");
        }

        let inversion = segments.last().unwrap();
        assert_eq!(inversion.bass, Some(3), "C:min/b3 keeps its bass");
        assert!(segments[..segments.len() - 1].iter().all(|s| s.bass.is_none()));
    }
}
