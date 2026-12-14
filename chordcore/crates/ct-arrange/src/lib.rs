//! Display arrangement on top of an analysis report.
//!
//! Analysing a song is expensive and its result does not change while the
//! player fiddles with the transpose and capo controls. So the pipeline is split
//! in two: `ct-engine` produces a [`Report`] once per song, and this crate
//! derives a display version of it in microseconds.
//!
//! Three independent controls, matching how a chord chart is used with a
//! guitar:
//!
//! * **Transpose** (`-6..=6`) moves every chord, up or down. It changes what is
//!   written, and the app also shifts the audio by the same amount, so the
//!   chart and the recording stay in the same key.
//! * **Capo** (`0..=7`) moves the chord names the other way. A capo clamps the
//!   strings at fret N, so a player who shapes a C sounds a D at capo 2; the
//!   chart says D and the shape drawn is C. The audio is untouched, because the
//!   player's own capo already does the transposing.
//! * **Simplify** collapses every type to `Maj` or `min`, the app's "easy"
//!   chord mode.
//!
//! The displayed chord is therefore
//!
//! ```text
//! displayed = original root + transpose - capo
//! ```
//!
//! and the guitar shape is drawn for that displayed name at the chosen capo, so
//! shape plus capo always sounds the original root plus transpose.

use ct_engine::{diagrams_for, Report, ReportSegment, DIAGRAM_LIMIT};
use ct_guitar::MAX_CAPO;
use ct_taxonomy::ChordType;

/// Smallest transpose the app offers.
pub const MIN_TRANSPOSE: i8 = -6;

/// Largest transpose the app offers.
pub const MAX_TRANSPOSE: i8 = 6;

/// Errors from an arrangement request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeError {
    /// Transpose outside `-6..=6`.
    Transpose(i8),
    /// Capo outside `0..=7`.
    Capo(u8),
}

impl std::fmt::Display for ArrangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArrangeError::Transpose(t) => {
                write!(f, "transpose {t} is outside {MIN_TRANSPOSE}..={MAX_TRANSPOSE}")
            }
            ArrangeError::Capo(c) => write!(f, "capo {c} is outside 0..={MAX_CAPO}"),
        }
    }
}

impl std::error::Error for ArrangeError {}

/// How to present a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrangement {
    /// Semitones to move every chord by, `-6..=6`.
    pub transpose: i8,
    /// Capo fret, `0..=7`. Moves the chord names down and the shapes up.
    pub capo: u8,
    /// Collapse every chord to `Maj` or `min`.
    pub simplify: bool,
    /// Keep slash basses. The original app turned these off in simplified mode
    /// unless asked; here it is an independent switch, and on by default,
    /// because the analysis detects them and dropping them silently would be a
    /// loss.
    pub on_bass: bool,
    /// Include guitar diagrams.
    pub diagrams: bool,
}

impl Default for Arrangement {
    fn default() -> Self {
        Self {
            transpose: 0,
            capo: 0,
            simplify: false,
            on_bass: true,
            diagrams: true,
        }
    }
}

impl Arrangement {
    /// Validate the ranges before doing any work.
    pub fn validate(&self) -> Result<(), ArrangeError> {
        if !(MIN_TRANSPOSE..=MAX_TRANSPOSE).contains(&self.transpose) {
            return Err(ArrangeError::Transpose(self.transpose));
        }
        if self.capo > MAX_CAPO {
            return Err(ArrangeError::Capo(self.capo));
        }
        Ok(())
    }

    /// Semitones added to every root to get the displayed name.
    ///
    /// Transpose moves the song; the capo moves the chart the other way, back
    /// towards the shapes the player actually fingers.
    pub fn display_offset(&self) -> i8 {
        self.transpose - self.capo as i8
    }
}

/// The chord type a simplified chart shows.
///
/// Everything with a minor third stays minor, including the diminished chords,
/// which share it. Everything else is written as a major triad: a player who
/// asked for easy chords does not want a `7/13`.
pub fn simplify(chord_type: ChordType) -> ChordType {
    match chord_type {
        ChordType::Min
        | ChordType::Min6
        | ChordType::Min7
        | ChordType::Min7Flat5
        | ChordType::Min9
        | ChordType::Min11
        | ChordType::MinAdd9
        | ChordType::MinMaj7
        | ChordType::MinMaj9
        | ChordType::Dim
        | ChordType::Dim7 => ChordType::Min,
        ChordType::NoChord => ChordType::NoChord,
        _ => ChordType::Maj,
    }
}

/// Apply the arrangement to a report.
///
/// The result keeps `version`, `audio` and `diagnostics` untouched: moving a
/// chart to another key does not change how long the song is.
pub fn arrange(report: &Report, arrangement: &Arrangement) -> Result<Report, ArrangeError> {
    arrangement.validate()?;

    let segments: Vec<ReportSegment> = report
        .segments
        .iter()
        .map(|segment| shift(segment, arrangement))
        .collect();

    let diagrams = if arrangement.diagrams {
        // The shape is drawn for the displayed name at the capo, so shape plus
        // capo sounds exactly the transposed root.
        diagrams_for(&segments, arrangement.capo, DIAGRAM_LIMIT)
    } else {
        Vec::new()
    };

    Ok(Report {
        version: report.version,
        audio: report.audio.clone(),
        segments,
        diagrams,
        diagnostics: report.diagnostics.clone(),
    })
}

fn shift(segment: &ReportSegment, arrangement: &Arrangement) -> ReportSegment {
    // The no-chord sentinel has no root to move.
    if segment.chord_type == ChordType::NoChord {
        return segment.clone();
    }

    let offset = arrangement.display_offset();
    let root = transpose_pitch(segment.root, offset);
    let bass = segment
        .bass
        .map(|bass| transpose_pitch(bass, offset))
        .filter(|bass| arrangement.on_bass && Some(*bass) != Some(root));

    ReportSegment {
        start_sec: segment.start_sec,
        end_sec: segment.end_sec,
        root,
        chord_type: if arrangement.simplify {
            simplify(segment.chord_type)
        } else {
            segment.chord_type
        },
        bass,
        // The raw label is the model's output for the audio as it was. It is
        // the audit trail, so it does not follow the transpose.
        raw_label: segment.raw_label.clone(),
        // Likewise, how the label mapped is a property of the analysis.
        type_source: segment.type_source,
    }
}

fn transpose_pitch(pitch: u8, semitones: i8) -> u8 {
    ((pitch as i16 + semitones as i16).rem_euclid(12)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_engine::{AudioInfo, Diagnostics, Timings};
    use ct_taxonomy::TypeSource;
    fn segment(root: u8, chord_type: ChordType, bass: Option<u8>, label: &str) -> ReportSegment {
        ReportSegment {
            start_sec: 0.0,
            end_sec: 2.0,
            root,
            chord_type,
            bass,
            raw_label: label.into(),
            type_source: TypeSource::Exact,
        }
    }

    fn report(segments: Vec<ReportSegment>) -> Report {
        let diagrams = diagrams_for(&segments, 0, DIAGRAM_LIMIT);
        Report {
            version: 3,
            audio: AudioInfo {
                duration_sec: 4.0,
                sample_rate: 22_050,
                channels: Some(1),
            },
            diagrams,
            segments,
            diagnostics: Some(Diagnostics {
                tuning: 0.0,
                tuning_bin: 50,
                frames: 1,
                frame_seconds: 0.02,
                analyzed_seconds: 4.0,
                timings: Timings::default(),
            }),
        }
    }

    fn simple() -> Report {
        report(vec![
            segment(0, ChordType::Maj, None, "C:maj"),
            // The decoder's label spells the bass as an interval: `b3` over A
            // is C, pitch class 0.
            segment(9, ChordType::Min, Some(0), "A:min/b3"),
        ])
    }

    #[test]
    fn transpose_zero_changes_nothing() {
        let original = simple();
        let arranged = arrange(&original, &Arrangement::default()).expect("valid");

        assert_eq!(
            serde_json::to_value(&arranged).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
    }

    #[test]
    fn transpose_moves_every_root_and_bass() {
        let arranged = arrange(
            &simple(),
            &Arrangement {
                transpose: -2,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.segments[0].root, 10, "C down two is Bb");
        assert_eq!(arranged.segments[1].root, 7, "A down two is G");
        assert_eq!(arranged.segments[1].bass, Some(10), "C down two is Bb");
        // The type is a property of the chord, not of its key.
        assert_eq!(arranged.segments[1].chord_type, ChordType::Min);
    }

    #[test]
    fn transpose_wraps_below_zero() {
        let arranged = arrange(
            &simple(),
            &Arrangement {
                transpose: -6,
                ..Arrangement::default()
            },
        )
        .expect("valid");
        assert_eq!(arranged.segments[0].root, 6, "C down six is F#");
        assert_eq!(arranged.segments[1].root, 3, "A down six is Eb");
    }

    #[test]
    fn transpose_raises_as_well_as_lowers() {
        let arranged = arrange(
            &simple(),
            &Arrangement {
                transpose: 2,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.segments[0].root, 2, "C up two is D");
        assert_eq!(arranged.segments[1].root, 11, "A up two is B");
        assert_eq!(arranged.segments[1].bass, Some(2), "C up two is D");
    }

    #[test]
    fn transpose_wraps_above_eleven() {
        let arranged = arrange(
            &simple(),
            &Arrangement {
                transpose: 6,
                ..Arrangement::default()
            },
        )
        .expect("valid");
        assert_eq!(arranged.segments[0].root, 6, "C up six is F#");
        assert_eq!(arranged.segments[1].root, 3, "A up six is Eb");
    }

    #[test]
    fn a_slash_bass_moves_with_the_root() {
        // C/G down six is F#/C#: the interval between root and bass is a
        // property of the chord, so it survives the transpose.
        let report = report(vec![segment(0, ChordType::Maj, Some(7), "C:maj/5")]);
        let arranged = arrange(
            &report,
            &Arrangement {
                transpose: -6,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.segments[0].root, 6);
        assert_eq!(arranged.segments[0].bass, Some(1));
    }

    #[test]
    fn simplify_collapses_to_major_and_minor() {
        let report = report(vec![
            segment(0, ChordType::Min7, None, "C:min7"),
            segment(2, ChordType::Seven, None, "D:7"),
            segment(4, ChordType::Maj7Sharp11, None, "E:maj7#11"),
            segment(5, ChordType::Min7Flat5, None, "F:hdim7"),
            segment(7, ChordType::Dim7, None, "G:dim7"),
            segment(9, ChordType::Sus4, None, "A:sus4"),
            segment(11, ChordType::SixNine, None, "B:6/9"),
        ]);

        let arranged = arrange(
            &report,
            &Arrangement {
                simplify: true,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        let types: Vec<ChordType> = arranged.segments.iter().map(|s| s.chord_type).collect();
        assert_eq!(
            types,
            vec![
                ChordType::Min,
                ChordType::Maj,
                ChordType::Maj,
                ChordType::Min,
                ChordType::Min,
                ChordType::Maj,
                ChordType::Maj,
            ]
        );
    }

    #[test]
    fn on_bass_off_drops_the_slash() {
        let arranged = arrange(
            &simple(),
            &Arrangement {
                on_bass: false,
                ..Arrangement::default()
            },
        )
        .expect("valid");
        assert_eq!(arranged.segments[1].bass, None);
        assert_eq!(arranged.segments[1].root, 9, "the root is untouched");
    }

    #[test]
    fn the_capo_moves_the_chord_names_down() {
        let original = arrange(&simple(), &Arrangement::default()).expect("valid");
        let capoed = arrange(
            &simple(),
            &Arrangement {
                capo: 3,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        // A song that sounds C is written A at capo 3: the player shapes A and
        // the capo lifts it back to C. The type is untouched.
        assert_eq!(capoed.segments[0].root, 9, "C written at capo 3 is A");
        assert_eq!(capoed.segments[0].chord_type, original.segments[0].chord_type);
        assert_eq!(capoed.segments[1].root, 6, "A written at capo 3 is F#");
        assert_eq!(capoed.diagrams[0].capo, 3);

        // Shape plus capo sounds exactly what the recording plays.
        let frets = capoed.diagrams[0].voicings[0];
        let pitches: std::collections::BTreeSet<u8> = frets.pitches(3).into_iter().collect();
        assert_eq!(pitches, std::collections::BTreeSet::from([0, 4, 7]));
    }

    #[test]
    fn transpose_and_capo_add_up() {
        // Original Dm, transpose -2, capo 5: the audio plays Cm, the chart
        // writes G, and the player fingers a G minor shape at the fifth fret.
        let report = report(vec![segment(2, ChordType::Min, None, "D:min")]);
        let arranged = arrange(
            &report,
            &Arrangement {
                transpose: -2,
                capo: 5,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.segments[0].root, 7, "2 - 2 - 5 wraps to 7");
        assert_eq!(arranged.segments[0].chord_type, ChordType::Min);
        assert_eq!(arranged.diagrams[0].capo, 5);

        let frets = arranged.diagrams[0].voicings[0];
        let pitches: std::collections::BTreeSet<u8> = frets.pitches(5).into_iter().collect();
        assert_eq!(
            pitches,
            std::collections::BTreeSet::from([0, 3, 7]),
            "G minor at capo 5 sounds C minor, which is D minor down two"
        );
    }

    #[test]
    fn a_capo_without_a_transpose_still_moves_the_names() {
        let arranged = arrange(
            &simple(),
            &Arrangement {
                capo: 2,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.segments[0].root, 10, "C written at capo 2 is Bb");
        assert_eq!(Arrangement { capo: 2, ..Arrangement::default() }.display_offset(), -2);
    }

    #[test]
    fn diagrams_can_be_left_out() {
        let arranged = arrange(
            &simple(),
            &Arrangement {
                diagrams: false,
                ..Arrangement::default()
            },
        )
        .expect("valid");
        assert!(arranged.diagrams.is_empty());
        // The JSON simply omits the key.
        let json = serde_json::to_value(&arranged).unwrap();
        assert!(json.get("diagrams").is_none());
    }

    #[test]
    fn one_diagram_per_distinct_chord() {
        let report = report(vec![
            segment(0, ChordType::Maj, None, "C:maj"),
            segment(7, ChordType::Maj, None, "G:maj"),
            segment(0, ChordType::Maj, None, "C:maj"),
            segment(0, ChordType::Maj, Some(4), "C:maj/3"),
        ]);
        let arranged = arrange(&report, &Arrangement::default()).expect("valid");

        assert_eq!(arranged.diagrams.len(), 3, "C, G, C/E");
        assert_eq!(arranged.diagrams[2].bass, Some(4));
    }

    #[test]
    fn the_no_chord_sentinel_passes_through() {
        let mut muted = segment(127, ChordType::NoChord, None, "N");
        muted.type_source = TypeSource::NoChord;
        let report = report(vec![muted]);

        let arranged = arrange(
            &report,
            &Arrangement {
                transpose: -6,
                capo: 7,
                simplify: true,
                on_bass: false,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.segments[0].root, 127);
        assert_eq!(arranged.segments[0].chord_type, ChordType::NoChord);
        assert!(arranged.diagrams.is_empty(), "no chord, no diagram");
    }

    #[test]
    fn a_hand_edited_segment_keeps_its_source() {
        // The app rewrites a segment by hand and marks it `manual`. That value
        // has to parse, survive an arrangement, and keep its type: the whole
        // edit feature rests on it.
        let mut edited = simple();
        edited.segments[0].chord_type = ChordType::Maj7;
        edited.segments[0].raw_label = "manual".into();
        edited.segments[0].type_source = TypeSource::Manual;

        let json = serde_json::to_string(&edited).expect("serialises");
        assert!(json.contains("\"manual\""));
        let back: Report = serde_json::from_str(&json).expect("deserialises");

        let arranged = arrange(
            &back,
            &Arrangement {
                transpose: 3,
                ..Arrangement::default()
            },
        )
        .expect("valid");
        assert_eq!(arranged.segments[0].type_source, TypeSource::Manual);
        assert_eq!(arranged.segments[0].chord_type, ChordType::Maj7);
        assert_eq!(arranged.segments[0].raw_label, "manual");
    }

    #[test]
    fn out_of_range_options_are_rejected() {
        let report = simple();
        for transpose in [-7i8, 7, -128] {
            let arrangement = Arrangement {
                transpose,
                ..Arrangement::default()
            };
            assert_eq!(
                arrange(&report, &arrangement).unwrap_err(),
                ArrangeError::Transpose(transpose)
            );
        }
        // Both ends of the range are accepted.
        for transpose in [MIN_TRANSPOSE, 0, MAX_TRANSPOSE] {
            let arrangement = Arrangement {
                transpose,
                ..Arrangement::default()
            };
            assert!(arrange(&report, &arrangement).is_ok(), "transpose {transpose}");
        }
        let arrangement = Arrangement {
            capo: 8,
            ..Arrangement::default()
        };
        assert_eq!(
            arrange(&report, &arrangement).unwrap_err(),
            ArrangeError::Capo(8)
        );
    }

    #[test]
    fn the_arrangement_keeps_the_audio_and_the_timeline() {
        let original = simple();
        let arranged = arrange(
            &original,
            &Arrangement {
                transpose: -3,
                capo: 2,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.audio.duration_sec, original.audio.duration_sec);
        assert_eq!(arranged.version, original.version);
        for (before, after) in original.segments.iter().zip(&arranged.segments) {
            assert_eq!(before.start_sec, after.start_sec);
            assert_eq!(before.end_sec, after.end_sec);
            // The audit trail keeps the model's own output.
            assert_eq!(before.raw_label, after.raw_label);
        }
    }
}
