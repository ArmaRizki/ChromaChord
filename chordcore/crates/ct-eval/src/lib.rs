//! Accuracy harness for the chord pipeline.
//!
//! ```text
//! corpus/                     <-- audio + a reference timeline per song
//!   song-a/
//!     audio.wav               (any format ct-audio reads)
//!     labels.lab              (start end label)   or   chords.mid
//!   song-b/ ...
//! ```
//!
//! Running it produces per-track numbers and one aggregate. Two reports can be
//! compared, which is how a decoder change is judged: the same corpus, one
//! variable at a time, and a delta per metric.
//!
//! The corpus never enters git (see `chordcore/eval/README.md`); this crate only
//! knows how to read it. That keeps the reference labels and any rendered audio
//! out of the repository while the measuring code stays testable.

pub mod chord;
pub mod corpus;
pub mod lab;
pub mod metrics;
pub mod midi;
pub mod report;

pub use chord::{Chord, Granularity};
pub use corpus::{discover, CorpusError, Track};
pub use lab::{parse_lab, write_lab, Span};
pub use metrics::{
    score, BoundaryScore, FrameScore, TrackScore, BOUNDARY_TOLERANCE, FRAME_STEP, SHORT_SEGMENT,
};
pub use report::{Aggregate, Comparison, Report, TrackResult};

pub use ct_engine::{Analysis, Assets, Engine};
pub use ct_engine::EngineError;

/// Run one track through the engine and score it.
pub fn evaluate_track(engine: &mut Engine, track: &Track) -> Result<TrackRun, String> {
    let file = ct_audio::decode_file(&track.audio)
        .map_err(|e| format!("{}: {e}", track.audio.display()))?;
    let canonical = file.canonical();
    let audio_seconds = canonical.len() as f64 / ct_cqt::SAMPLE_RATE as f64;

    let analysis = engine
        .analyze_pcm(&canonical, ct_cqt::SAMPLE_RATE)
        .map_err(|e| e.to_string())?;

    let predicted = predicted_spans(&analysis);
    let seconds = analysis.analyzed_seconds.max(0.0);
    let measured = score(&track.reference, &predicted, seconds, FRAME_STEP);

    Ok(TrackRun {
        id: track.id.clone(),
        audio_seconds,
        seconds,
        score: measured,
        predicted,
        tuning: analysis.tuning,
        tuning_bin: analysis.tuning_bin,
        frames: analysis.frames,
        inference_ms: analysis.timings.inference_ms,
        decode_ms: analysis.timings.decode_ms,
        reference_source: track.reference_source,
    })
}

/// Turn the engine's segments into the harness timeline.
///
/// The label the engine reports (`rawLabel`) is parsed with the same parser as
/// the reference, so a spelling difference can never look like a wrong chord.
pub fn predicted_spans(analysis: &Analysis) -> Vec<Span> {
    analysis
        .chords
        .iter()
        .map(|segment| Span {
            start: segment.start_time,
            end: segment.end_time,
            chord: Chord::parse(&segment.name)
                .or_else(|| segment.is_no_chord.then_some(Chord::NONE)),
        })
        .collect()
}

/// One scored track.
#[derive(Debug, Clone)]
pub struct TrackRun {
    pub id: String,
    pub audio_seconds: f64,
    pub seconds: f64,
    pub score: TrackScore,
    pub predicted: Vec<Span>,
    pub tuning: f64,
    pub tuning_bin: usize,
    pub frames: usize,
    pub inference_ms: f64,
    pub decode_ms: f64,
    pub reference_source: &'static str,
}
