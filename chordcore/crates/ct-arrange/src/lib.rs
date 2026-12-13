//! Display arrangement on top of an analysis report.
//!
//! Analysing a song is expensive and its result does not change while the
//! player fiddles with the transpose and capo controls. So the pipeline is split
//! in two: `ct-engine` produces a [`Report`] once per song, and this crate
//! derives a display version of it in microseconds.
//!
//! Three independent controls, matching the original app:
//!
//! * **Transpose** (`-7..=0`) shifts every root and slash bass down. It changes
//!   what is written, which is what playing along in another key needs.
//! * **Capo** (`0..=7`) leaves the chord names alone and only changes the
//!   fingering: the same C major is drawn as an A shape at capo 3.
//! * **Simplify** collapses every type to `Maj` or `min`, the app's "easy"
//!   chord mode.
//!
//! Guitar diagrams are recomputed because they depend on the capo; the chord
//! names are not, because they do not.

use ct_engine::{diagrams_for, Report, ReportSegment, DIAGRAM_LIMIT};
use ct_guitar::MAX_CAPO;
use ct_taxonomy::ChordType;

/// Smallest transpose the app offers.
pub const MIN_TRANSPOSE: i8 = -7;

/// Errors from an arrangement request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeError {
    /// Transpose outside `-7..=0`.
    Transpose(i8),
    /// Capo outside `0..=7`.
    Capo(u8),
}

impl std::fmt::Display for ArrangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArrangeError::Transpose(t) => {
                write!(f, "transpose {t} is outside {MIN_TRANSPOSE}..=0")
            }
            ArrangeError::Capo(c) => write!(f, "capo {c} is outside 0..={MAX_CAPO}"),
        }
    }
}

impl std::error::Error for ArrangeError {}

/// How to present a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrangement {
    /// Semitones to lower every chord by, `-7..=0`.
    pub transpose: i8,
    /// Capo fret the diagrams are drawn for, `0..=7`.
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
        if !(MIN_TRANSPOSE..=0).contains(&self.transpose) {
            return Err(ArrangeError::Transpose(self.transpose));
        }
        if self.capo > MAX_CAPO {
            return Err(ArrangeError::Capo(self.capo));
        }
        Ok(())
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
/// The result keeps `version`, `audio`, `rhythm` and `diagnostics` untouched:
/// transposing a chart does not change how long the song is or where its bars
/// fall.
pub fn arrange(report: &Report, arrangement: &Arrangement) -> Result<Report, ArrangeError> {
    arrangement.validate()?;

    let segments: Vec<ReportSegment> = report
        .segments
        .iter()
        .map(|segment| shift(segment, arrangement))
        .collect();

    let diagrams = if arrangement.diagrams {
        diagrams_for(&segments, arrangement.capo, DIAGRAM_LIMIT)
    } else {
        Vec::new()
    };

    Ok(Report {
        version: report.version,
        audio: report.audio.clone(),
        rhythm: report.rhythm.clone(),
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

    let root = transpose_pitch(segment.root, arrangement.transpose);
    let bass = segment
        .bass
        .map(|bass| transpose_pitch(bass, arrangement.transpose))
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
    use ct_rhythm::{Bar, BarChord, Meter, Rhythm};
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
            version: 2,
            audio: AudioInfo {
                duration_sec: 4.0,
                sample_rate: 22_050,
                channels: Some(1),
            },
            rhythm: Rhythm {
                meter: Meter::FourFour,
                tempo_bpm: 120.0,
                beat_seconds: 0.5,
                bar_seconds: 2.0,
                first_downbeat_seconds: 0.0,
                beat_fit: 1.0,
                bar_fit: 1.0,
                bars: vec![Bar {
                    index: 0,
                    start_seconds: 0.0,
                    end_seconds: 2.0,
                    chords: vec![BarChord {
                        name: "C:maj".into(),
                        start_seconds: 0.0,
                        end_seconds: 2.0,
                        share: 1.0,
                    }],
                    primary: Some("C:maj".into()),
                }],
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
                transpose: -7,
                ..Arrangement::default()
            },
        )
        .expect("valid");
        assert_eq!(arranged.segments[0].root, 5, "C down seven is F");
        assert_eq!(arranged.segments[1].root, 2, "A down seven is D");
    }

    #[test]
    fn a_slash_bass_moves_with_the_root() {
        // C/G down seven is F/C: the interval between root and bass is a
        // property of the chord, so it survives the transpose.
        let report = report(vec![segment(0, ChordType::Maj, Some(7), "C:maj/5")]);
        let arranged = arrange(
            &report,
            &Arrangement {
                transpose: -7,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(arranged.segments[0].root, 5);
        assert_eq!(arranged.segments[0].bass, Some(0));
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
    fn the_capo_changes_the_diagram_not_the_chord() {
        let original = arrange(&simple(), &Arrangement::default()).expect("valid");
        let capoed = arrange(
            &simple(),
            &Arrangement {
                capo: 3,
                ..Arrangement::default()
            },
        )
        .expect("valid");

        assert_eq!(capoed.segments[0].root, original.segments[0].root);
        assert_eq!(capoed.segments[0].chord_type, original.segments[0].chord_type);
        assert_eq!(capoed.diagrams[0].capo, 3);
        assert_ne!(
            capoed.diagrams[0].voicings[0].frets,
            original.diagrams[0].voicings[0].frets
        );

        // The capoed shape still sounds C major.
        let frets = capoed.diagrams[0].voicings[0];
        let pitches: std::collections::BTreeSet<u8> =
            frets.pitches(3).into_iter().collect();
        assert_eq!(pitches, std::collections::BTreeSet::from([0, 4, 7]));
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
                transpose: -7,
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
    fn out_of_range_options_are_rejected() {
        let report = simple();
        for transpose in [-8i8, 1, 5] {
            let arrangement = Arrangement {
                transpose,
                ..Arrangement::default()
            };
            assert_eq!(
                arrange(&report, &arrangement).unwrap_err(),
                ArrangeError::Transpose(transpose)
            );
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
    fn arrangement_does_not_touch_the_rhythm() {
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

        assert_eq!(
            serde_json::to_value(&arranged.rhythm).unwrap(),
            serde_json::to_value(&original.rhythm).unwrap()
        );
        assert_eq!(arranged.audio.duration_sec, original.audio.duration_sec);
    }
}
