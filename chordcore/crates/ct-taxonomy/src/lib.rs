//! Map the LV-Chordia dictionary onto the chord types the app displays.
//!
//! The model speaks a 25-quality vocabulary (`C:maj7`, `A:min/b3`, `F:sus4(b7)`)
//! while the app's chord chart uses the types the original app showed, extended
//! with `11` and `13` so that every dictionary quality has an exact type.
//! The two vocabularies overlap but are not equal:
//!
//! * `sus2` exists in the dictionary but not in the original app, which calls
//!   it `1+2+5`.
//! * The app has `Maj6`, `6/9`, `min6`, `7b5`, `7b9`, `7#9`, `1+5`, … that the
//!   dictionary never emits.
//! * `11` and `13` are now first-class types here (labels `"11"` and `"13"`),
//!   so a dictionary `7(9,11)` / `7(9,11,13)` is displayed as written instead of
//!   being flattened to `7/9` or `7/13`. The older `7/9` and `7/13` labels stay
//!   for compatibility with stored reports.
//!
//! So the mapping is computed from the pitches, not from the names. Each type
//! is a set of pitch classes relative to its root; a dictionary entry becomes
//! the type whose set is closest by symmetric difference. Identical sets are
//! reported as [`TypeSource::Exact`], a near miss as [`TypeSource::Nearest`].
//!
//! Every shape the dictionary can produce now has an exact type, so
//! [`TypeSource::Nearest`] should only appear for pitch sets outside the
//! dictionary. [`ALL`] is still ordered by preference: it decides ties for
//! those unknown sets, and the order is stable so the output is deterministic.

use serde::Serialize;

/// A chord type as the app names it.
///
/// [`ChordType::NoChord`] is the sentinel for "nothing is sounding"; it is not
/// part of [`ALL`] and never comes out of [`classify`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChordType {
    Maj,
    Min,
    Seven,
    Maj7,
    Min7,
    Dim,
    Dim7,
    Aug,
    Sus4,
    OneTwoFive,
    OneFive,
    OneEight,
    Min7Flat5,
    Maj6,
    Min6,
    Maj9,
    Min9,
    SevenThirteen,
    SevenNine,
    Eleven,
    Thirteen,
    Maj7Sharp11,
    Min11,
    MinAdd9,
    MajAdd9,
    MinMaj7,
    MinMaj9,
    SixNine,
    SevenSus4,
    SevenFlat5,
    SevenSharp11,
    SevenFlat9,
    SevenFlat13,
    SevenSharp9,
    Maj7Aug,
    SevenAug,
    NoChord,
}

impl ChordType {
    /// The 36 musical types, ordered by tie-break preference.
    ///
    /// The order is a judgement call, not data: with `11` and `13` present every
    /// dictionary shape matches exactly, so it now only decides pitch sets the
    /// model never emits. `7/13` still comes before `7/9` so an unknown
    /// thirteenth chord is not flattened to a ninth when both cost two tones.
    pub const ALL: [ChordType; 36] = [
        ChordType::Maj,
        ChordType::Min,
        ChordType::Seven,
        ChordType::Maj7,
        ChordType::Min7,
        ChordType::Dim,
        ChordType::Dim7,
        ChordType::Aug,
        ChordType::Sus4,
        ChordType::OneTwoFive,
        ChordType::OneFive,
        ChordType::OneEight,
        ChordType::Min7Flat5,
        ChordType::Maj6,
        ChordType::Min6,
        ChordType::Maj9,
        ChordType::Min9,
        ChordType::SevenThirteen,
        ChordType::SevenNine,
        ChordType::Eleven,
        ChordType::Thirteen,
        ChordType::Maj7Sharp11,
        ChordType::Min11,
        ChordType::MinAdd9,
        ChordType::MajAdd9,
        ChordType::MinMaj7,
        ChordType::MinMaj9,
        ChordType::SixNine,
        ChordType::SevenSus4,
        ChordType::SevenFlat5,
        ChordType::SevenSharp11,
        ChordType::SevenFlat9,
        ChordType::SevenFlat13,
        ChordType::SevenSharp9,
        ChordType::Maj7Aug,
        ChordType::SevenAug,
    ];

    /// The label used in JSON and on screen.
    pub const fn label(self) -> &'static str {
        match self {
            ChordType::Maj => "Maj",
            ChordType::Min => "min",
            ChordType::Seven => "7",
            ChordType::Maj7 => "Maj7",
            ChordType::Min7 => "min7",
            ChordType::Dim => "dim",
            ChordType::Dim7 => "dim7",
            ChordType::Aug => "aug",
            ChordType::Sus4 => "sus4",
            ChordType::OneTwoFive => "1+2+5",
            ChordType::OneFive => "1+5",
            ChordType::OneEight => "1+8",
            ChordType::Min7Flat5 => "min7b5",
            ChordType::Maj6 => "Maj6",
            ChordType::Min6 => "min6",
            ChordType::Maj9 => "Maj9",
            ChordType::Min9 => "min9",
            ChordType::SevenThirteen => "7/13",
            ChordType::SevenNine => "7/9",
            ChordType::Eleven => "11",
            ChordType::Thirteen => "13",
            ChordType::Maj7Sharp11 => "Maj7#11",
            ChordType::Min11 => "min11",
            ChordType::MinAdd9 => "minAdd9",
            ChordType::MajAdd9 => "MajAdd9",
            ChordType::MinMaj7 => "minMaj7",
            ChordType::MinMaj9 => "minMaj9",
            ChordType::SixNine => "6/9",
            ChordType::SevenSus4 => "7sus4",
            ChordType::SevenFlat5 => "7b5",
            ChordType::SevenSharp11 => "7#11",
            ChordType::SevenFlat9 => "7b9",
            ChordType::SevenFlat13 => "7b13",
            ChordType::SevenSharp9 => "7#9",
            ChordType::Maj7Aug => "Maj7aug",
            ChordType::SevenAug => "7aug",
            ChordType::NoChord => "N.C.",
        }
    }

    /// Pitch classes above the root, in semitones.
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            ChordType::Maj => &[0, 4, 7],
            ChordType::Min => &[0, 3, 7],
            ChordType::Seven => &[0, 4, 7, 10],
            ChordType::Maj7 => &[0, 4, 7, 11],
            ChordType::Min7 => &[0, 3, 7, 10],
            ChordType::Dim => &[0, 3, 6],
            ChordType::Dim7 => &[0, 3, 6, 9],
            ChordType::Aug => &[0, 4, 8],
            ChordType::Sus4 => &[0, 5, 7],
            ChordType::OneTwoFive => &[0, 2, 7],
            ChordType::OneFive => &[0, 7],
            ChordType::OneEight => &[0],
            ChordType::Min7Flat5 => &[0, 3, 6, 10],
            ChordType::Maj6 => &[0, 4, 7, 9],
            ChordType::Min6 => &[0, 3, 7, 9],
            ChordType::Maj9 => &[0, 4, 7, 11, 2],
            ChordType::Min9 => &[0, 3, 7, 10, 2],
            ChordType::SevenThirteen => &[0, 4, 7, 10, 9],
            ChordType::SevenNine => &[0, 4, 7, 10, 2],
            ChordType::Eleven => &[0, 2, 4, 5, 7, 10],
            ChordType::Thirteen => &[0, 2, 4, 5, 7, 9, 10],
            ChordType::Maj7Sharp11 => &[0, 4, 7, 11, 6],
            ChordType::Min11 => &[0, 3, 7, 10, 2, 5],
            ChordType::MinAdd9 => &[0, 3, 7, 2],
            ChordType::MajAdd9 => &[0, 4, 7, 2],
            ChordType::MinMaj7 => &[0, 3, 7, 11],
            ChordType::MinMaj9 => &[0, 3, 7, 11, 2],
            ChordType::SixNine => &[0, 4, 7, 9, 2],
            ChordType::SevenSus4 => &[0, 5, 7, 10],
            ChordType::SevenFlat5 => &[0, 4, 6, 10],
            ChordType::SevenSharp11 => &[0, 4, 7, 10, 6],
            ChordType::SevenFlat9 => &[0, 4, 7, 10, 1],
            ChordType::SevenFlat13 => &[0, 4, 7, 10, 8],
            ChordType::SevenSharp9 => &[0, 4, 7, 10, 3],
            ChordType::Maj7Aug => &[0, 4, 8, 11],
            ChordType::SevenAug => &[0, 4, 8, 10],
            ChordType::NoChord => &[],
        }
    }
}

impl Serialize for ChordType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label())
    }
}

impl<'de> serde::Deserialize<'de> for ChordType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let label = String::deserialize(deserializer)?;
        ChordType::ALL
            .iter()
            .copied()
            .chain(std::iter::once(ChordType::NoChord))
            .find(|t| t.label() == label)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown chord type {label:?}")))
    }
}

/// Where a segment's [`ChordType`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeSource {
    /// The dictionary's pitches are exactly this type's pitches.
    Exact,
    /// No exact match; this type is the closest by symmetric difference.
    Nearest,
    /// The dictionary's no-chord sentinel.
    NoChord,
    /// Set by hand in the app, so the dictionary says nothing about it.
    Manual,
}

impl Serialize for TypeSource {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = match self {
            TypeSource::Exact => "exact",
            TypeSource::Nearest => "nearest",
            TypeSource::NoChord => "no-chord",
            TypeSource::Manual => "manual",
        };
        serializer.serialize_str(text)
    }
}

impl<'de> serde::Deserialize<'de> for TypeSource {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        match text.as_str() {
            "exact" => Ok(TypeSource::Exact),
            "nearest" => Ok(TypeSource::Nearest),
            "no-chord" => Ok(TypeSource::NoChord),
            "manual" => Ok(TypeSource::Manual),
            other => Err(serde::de::Error::custom(format!(
                "unknown type source {other:?}"
            ))),
        }
    }
}

/// A dictionary entry's chord shape: a triad group plus component flags.
///
/// This mirrors the layout of `ct_decode::ChordEntry` without depending on it,
/// so the taxonomy can be tested on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// 0 major, 1 minor, 2 sus4, 3 sus2, 4 diminished, 5 augmented.
    pub quality: u8,
    /// Seventh: 0 none, 1 major, 2 minor, 3 diminished (`-1` also means none).
    pub seventh: i8,
    /// Ninth present.
    pub ninth: i8,
    /// Eleventh present.
    pub eleventh: i8,
    /// Thirteenth present.
    pub thirteenth: i8,
}

impl Shape {
    /// Pitch classes above the root, in semitones, sorted.
    pub fn intervals(&self) -> Vec<u8> {
        let mut out: Vec<u8> = match self.quality {
            0 => vec![0, 4, 7],
            1 => vec![0, 3, 7],
            2 => vec![0, 5, 7],
            3 => vec![0, 2, 7],
            4 => vec![0, 3, 6],
            5 => vec![0, 4, 8],
            // `ct_decode` rejects anything outside 0..=5 before we get here.
            other => {
                debug_assert!(false, "quality {other} is outside 0..=5");
                vec![0, 4, 7]
            }
        };

        match self.seventh {
            1 => out.push(11),
            2 => out.push(10),
            3 => out.push(9),
            _ => {}
        }
        if self.ninth > 0 {
            out.push(2);
        }
        if self.eleventh > 0 {
            out.push(5);
        }
        if self.thirteenth > 0 {
            out.push(9);
        }

        out.sort_unstable();
        out.dedup();
        out
    }
}

/// The closest type for a dictionary shape, and how close it was.
pub fn classify(shape: &Shape) -> (ChordType, TypeSource) {
    classify_intervals(&shape.intervals())
}

/// The closest type for a set of pitch classes above the root.
pub fn classify_intervals(source: &[u8]) -> (ChordType, TypeSource) {
    let mut best = (usize::MAX, ChordType::Maj);
    for candidate in ChordType::ALL {
        let distance = symmetric_difference(source, candidate.intervals());
        // `ALL` is in preference order and the comparison is strict, so an
        // equal-distance later type never displaces an earlier one.
        if distance < best.0 {
            best = (distance, candidate);
        }
    }

    let source_kind = if best.0 == 0 {
        TypeSource::Exact
    } else {
        TypeSource::Nearest
    };
    (best.1, source_kind)
}

fn symmetric_difference(a: &[u8], b: &[u8]) -> usize {
    a.iter().filter(|pc| !b.contains(pc)).count() + b.iter().filter(|pc| !a.contains(pc)).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn shape(quality: u8, seventh: i8, ninth: i8, eleventh: i8, thirteenth: i8) -> Shape {
        Shape {
            quality,
            seventh,
            ninth,
            eleventh,
            thirteenth,
        }
    }

    fn map(quality: u8, seventh: i8, ninth: i8, eleventh: i8, thirteenth: i8) -> (ChordType, TypeSource) {
        classify(&shape(quality, seventh, ninth, eleventh, thirteenth))
    }

    #[test]
    fn there_are_thirty_six_musical_types_plus_the_sentinel() {
        assert_eq!(ChordType::ALL.len(), 36);
        assert!(!ChordType::ALL.contains(&ChordType::NoChord));
    }

    #[test]
    fn labels_are_unique_and_match_the_schema_enum() {
        let schema = [
            "N.C.", "Maj", "Maj6", "Maj7", "Maj7#11", "MajAdd9", "Maj9", "6/9", "aug", "min",
            "min6", "min7", "min7b5", "minAdd9", "min9", "min11", "minMaj7", "minMaj9", "dim",
            "dim7", "7", "7sus4", "7b5", "7/9", "7#11", "7/13", "7b9", "7b13", "7#9", "Maj7aug",
            "7aug", "1+8", "1+5", "sus4", "1+2+5", "11", "13",
        ];

        let mut ours: Vec<&str> = ChordType::ALL.iter().map(|t| t.label()).collect();
        ours.push(ChordType::NoChord.label());
        let ours: BTreeSet<&str> = ours.into_iter().collect();

        assert_eq!(ours.len(), 37, "duplicate label");
        for label in schema {
            assert!(ours.contains(label), "missing type {label}");
        }
        assert_eq!(ours.len(), schema.len());
    }

    #[test]
    fn every_type_has_a_root_and_no_duplicate_pitches() {
        for ty in ChordType::ALL {
            let intervals = ty.intervals();
            assert!(!intervals.is_empty(), "{} has no pitches", ty.label());
            assert_eq!(intervals[0], 0, "{} does not start at the root", ty.label());
            let unique: BTreeSet<u8> = intervals.iter().copied().collect();
            assert_eq!(unique.len(), intervals.len(), "{} repeats a pitch", ty.label());
            assert!(intervals.iter().all(|pc| *pc < 12));
        }
        assert!(ChordType::NoChord.intervals().is_empty());
    }

    #[test]
    fn the_dictionary_shapes_map_to_the_expected_types() {
        // Every shape the 301-entry dictionary can produce.
        let cases: [((u8, i8, i8, i8, i8), ChordType); 17] = [
            ((0, 0, 0, 0, 0), ChordType::Maj),
            ((1, 0, 0, 0, 0), ChordType::Min),
            ((5, 0, 0, 0, 0), ChordType::Aug),
            ((4, 0, 0, 0, 0), ChordType::Dim),
            ((3, 0, 0, 0, 0), ChordType::OneTwoFive),
            ((2, 0, 0, 0, 0), ChordType::Sus4),
            ((0, 1, 0, 0, 0), ChordType::Maj7),
            ((1, 2, 0, 0, 0), ChordType::Min7),
            ((0, 2, 0, 0, 0), ChordType::Seven),
            ((4, 2, 0, 0, 0), ChordType::Min7Flat5),
            ((4, 3, 0, 0, 0), ChordType::Dim7),
            ((0, 1, 1, 0, 0), ChordType::Maj9),
            ((1, 2, 1, 0, 0), ChordType::Min9),
            ((0, 2, 1, 0, 0), ChordType::SevenNine),
            ((0, 2, 1, 1, 0), ChordType::Eleven),
            ((0, 2, 1, 1, 1), ChordType::Thirteen),
            ((2, 2, 0, 0, 0), ChordType::SevenSus4),
        ];

        for ((quality, seventh, ninth, eleventh, thirteenth), expected) in cases {
            let (got, _) = map(quality, seventh, ninth, eleventh, thirteenth);
            assert_eq!(
                got, expected,
                "shape q{quality} 7={seventh} 9={ninth} 11={eleventh} 13={thirteenth}"
            );
        }
    }

    #[test]
    fn exact_matches_are_marked_exact() {
        // All 17 shapes the dictionary can produce have an exact type.
        let exact = [
            (0u8, 0i8, 0i8, 0i8, 0i8),
            (1, 0, 0, 0, 0),
            (5, 0, 0, 0, 0),
            (4, 0, 0, 0, 0),
            (3, 0, 0, 0, 0),
            (2, 0, 0, 0, 0),
            (0, 1, 0, 0, 0),
            (1, 2, 0, 0, 0),
            (0, 2, 0, 0, 0),
            (4, 2, 0, 0, 0),
            (4, 3, 0, 0, 0),
            (0, 1, 1, 0, 0),
            (1, 2, 1, 0, 0),
            (0, 2, 1, 0, 0),
            (0, 2, 1, 1, 0),
            (0, 2, 1, 1, 1),
            (2, 2, 0, 0, 0),
        ];
        assert_eq!(exact.len(), 17);
        for (q, s, n, e, t) in exact {
            let (ty, source) = map(q, s, n, e, t);
            assert_eq!(source, TypeSource::Exact, "{:?} is not exact", ty);
        }
    }

    #[test]
    fn the_extended_shapes_now_keep_their_own_labels() {
        // `11` and `13` are displayed as written, not flattened.
        assert_eq!(map(0, 2, 1, 1, 0), (ChordType::Eleven, TypeSource::Exact));
        assert_eq!(map(0, 2, 1, 1, 1), (ChordType::Thirteen, TypeSource::Exact));
    }

    #[test]
    fn an_unseen_thirteenth_keeps_its_own_shape() {
        // A pitch set the dictionary never emits: 7(13) without the fifth. It
        // matches `7/13` (three shared tones, one missing) and is closer to it
        // than to any other type.
        let (ty, source) = classify_intervals(&[0, 4, 10, 9]);
        assert_eq!(ty, ChordType::SevenThirteen);
        assert_eq!(source, TypeSource::Nearest);
    }

    #[test]
    fn an_unseen_eleventh_drops_it_rather_than_bending_it() {
        // `7#11` also shares the seventh and the ninth, but it adds a #11 and
        // still drops the natural 11, so `7/9` is strictly closer.
        let source = [0u8, 1, 2, 4, 5, 7, 10];
        assert!(
            symmetric_difference(&source, ChordType::SevenNine.intervals())
                < symmetric_difference(&source, ChordType::SevenSharp11.intervals())
        );
    }

    #[test]
    fn eleven_and_thirteen_do_not_collide_with_other_types() {
        for (ty, intervals) in [
            (ChordType::Eleven, &[0u8, 2, 4, 5, 7, 10][..]),
            (ChordType::Thirteen, &[0u8, 2, 4, 5, 7, 9, 10][..]),
        ] {
            assert_eq!(ty.intervals(), intervals);
            let clashes: Vec<&str> = ChordType::ALL
                .iter()
                .filter(|other| **other != ty && other.intervals() == ty.intervals())
                .map(|other| other.label())
                .collect();
            assert!(clashes.is_empty(), "{} duplicates {clashes:?}", ty.label());
        }
    }

    #[test]
    fn a_missing_root_or_fifth_still_finds_a_power_chord() {
        assert_eq!(classify_intervals(&[0, 7]), (ChordType::OneFive, TypeSource::Exact));
        assert_eq!(classify_intervals(&[0]), (ChordType::OneEight, TypeSource::Exact));
    }

    #[test]
    fn every_type_source_round_trips_through_json() {
        for source in [
            TypeSource::Exact,
            TypeSource::Nearest,
            TypeSource::NoChord,
            TypeSource::Manual,
        ] {
            let json = serde_json::to_string(&source).expect("serialises");
            let back: TypeSource = serde_json::from_str(&json).expect("deserialises");
            assert_eq!(back, source);
        }
        assert_eq!(
            serde_json::to_string(&TypeSource::Manual).unwrap(),
            "\"manual\""
        );
    }

    #[test]
    fn every_pitch_set_has_a_finite_distance() {
        for ty in ChordType::ALL {
            for other in ChordType::ALL {
                let d = symmetric_difference(ty.intervals(), other.intervals());
                assert!(d < 32, "{} vs {}", ty.label(), other.label());
            }
        }
    }

    #[test]
    fn intervals_are_derived_from_the_shape_flags() {
        assert_eq!(shape(0, 2, 1, 1, 1).intervals(), vec![0, 2, 4, 5, 7, 9, 10]);
        assert_eq!(shape(4, 3, 0, 0, 0).intervals(), vec![0, 3, 6, 9]);
        assert_eq!(shape(1, 1, 1, 0, 0).intervals(), vec![0, 2, 3, 7, 11]);
        // Absent flags, including the `-1` spelling, add nothing.
        assert_eq!(shape(0, -1, -1, -1, -1).intervals(), vec![0, 4, 7]);
    }
}
