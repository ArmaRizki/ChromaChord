//! Guitar voicing search for the detected chords.
//!
//! The app draws a chord diagram next to every chord, for whatever capo the
//! player has set. Shipping a table of shapes would be another dataset to
//! license, and it would only cover the common chords; so the shapes are
//! searched instead.
//!
//! A query is a set of pitch classes. The search places one fret position per
//! string on standard tuning, keeps the combinations that sound exactly those
//! pitches with the requested note in the bass, and ranks them by playability:
//! open strings and low positions first, few fingers, no muted string between
//! two sounding ones.
//!
//! Fret numbers are **relative to the capo**: `0` is the capo itself, so a
//! capo-2 C major is drawn as a B♭ shape. The caller adds the capo when it
//! labels the diagram.

/// Six strings, low to high.
pub const STRINGS: usize = 6;

/// MIDI note of each open string in standard tuning, low to high.
pub const OPEN_MIDI: [u8; STRINGS] = [40, 45, 50, 55, 59, 64];

/// Highest capo the app offers.
pub const MAX_CAPO: u8 = 7;

/// Default highest fret the search may use.
pub const DEFAULT_MAX_FRET: u8 = 15;

/// Default widest stretch between the lowest and highest pressed fret.
pub const DEFAULT_MAX_SPAN: u8 = 4;

/// Default number of shapes returned per chord.
pub const DEFAULT_LIMIT: usize = 5;

/// A shape that uses an open string must stay in open position. Fret 10 on one
/// string with another string open is not a chord anyone can play: the hand
/// would have to hold a note while the open string rings under it.
pub const OPEN_POSITION_LIMIT: u8 = 4;

/// Four fretting fingers. A barre counts as one, which is how a six-string
/// chord is still playable.
pub const MAX_FINGERS: u8 = 4;

/// One fingering, in fret numbers relative to the capo.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Voicing {
    /// Fret per string, low to high. `-1` is a muted string, `0` an open (or
    /// capoed) one.
    pub frets: [i8; STRINGS],
    /// Lowest pressed fret, `0` when the shape uses no fretted note.
    pub min_fret: u8,
    /// Highest pressed fret.
    pub max_fret: u8,
    /// Number of fingers needed, counting a barre as one.
    pub fingers: u8,
    /// Fret the barre sits on, when the shape uses one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barre: Option<u8>,
    /// Playability cost; lower is better, and the list is sorted by it.
    pub cost: f64,
}

impl Voicing {
    /// Pitch class sounding on `string`, or `None` when it is muted.
    pub fn pitch_class(&self, string: usize, capo: u8) -> Option<u8> {
        let fret = *self.frets.get(string)?;
        if fret < 0 {
            return None;
        }
        Some(pitch_class(string, capo, fret))
    }

    /// Every pitch class the shape sounds, in string order.
    pub fn pitches(&self, capo: u8) -> Vec<u8> {
        (0..STRINGS).filter_map(|s| self.pitch_class(s, capo)).collect()
    }

    /// Pitch class of the lowest sounding string.
    pub fn bass(&self, capo: u8) -> Option<u8> {
        (0..STRINGS).find_map(|s| self.pitch_class(s, capo))
    }
}

/// What to search for.
#[derive(Debug, Clone)]
pub struct Query<'a> {
    /// Root pitch class, `0..11`.
    pub root: u8,
    /// Intervals above the root, in semitones.
    pub intervals: &'a [u8],
    /// Pitch class required in the bass. Defaults to the root.
    pub bass: Option<u8>,
    /// Capo fret, `0..=7`.
    pub capo: u8,
    /// Highest fret the search may use, relative to the capo.
    pub max_fret: u8,
    /// Widest stretch between the lowest and highest pressed fret.
    pub max_span: u8,
    /// How many shapes to return.
    pub limit: usize,
}

impl<'a> Query<'a> {
    /// A query at the nut with the default search bounds.
    pub fn new(root: u8, intervals: &'a [u8]) -> Self {
        Self {
            root: root % 12,
            intervals,
            bass: None,
            capo: 0,
            max_fret: DEFAULT_MAX_FRET,
            max_span: DEFAULT_MAX_SPAN,
            limit: DEFAULT_LIMIT,
        }
    }

    pub fn with_bass(mut self, bass: Option<u8>) -> Self {
        self.bass = bass.map(|b| b % 12);
        self
    }

    pub fn with_capo(mut self, capo: u8) -> Self {
        self.capo = capo.min(MAX_CAPO);
        self
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    pub fn with_max_fret(mut self, max_fret: u8) -> Self {
        self.max_fret = max_fret.min(24);
        self
    }

    pub fn with_max_span(mut self, max_span: u8) -> Self {
        self.max_span = max_span.max(1);
        self
    }

    fn required(&self) -> u16 {
        let mut mask = 0u16;
        for &interval in self.intervals {
            mask |= 1 << ((self.root as u16 + interval as u16) % 12);
        }
        mask
    }

    fn bass_pitch(&self) -> u8 {
        self.bass.unwrap_or(self.root) % 12
    }

    fn min_strings(&self) -> usize {
        match self.intervals.len() {
            0 => 1,
            1 => 2,
            2 => 2,
            _ => 3,
        }
    }
}

/// Pitch class sounding on `string` when pressed at `fret` with `capo`.
fn pitch_class(string: usize, capo: u8, fret: i8) -> u8 {
    let midi = OPEN_MIDI[string] as i32 + capo as i32 + fret as i32;
    midi.rem_euclid(12) as u8
}

/// Find playable fingerings for the query, best first.
///
/// Returns an empty list for a chord with no pitches (the "no chord" sentinel)
/// or when nothing fits the bounds.
pub fn voicings(query: &Query<'_>) -> Vec<Voicing> {
    let required = query.required();
    if required == 0 {
        return Vec::new();
    }

    let mut candidates: [Vec<i8>; STRINGS] = std::array::from_fn(|_| Vec::new());
    for (string, list) in candidates.iter_mut().enumerate() {
        for fret in 0..=query.max_fret as i8 {
            if required & (1 << pitch_class(string, query.capo, fret)) != 0 {
                list.push(fret);
            }
        }
        // A muted string is always an option; it just costs.
        list.push(-1);
    }

    // For each string, the pitch classes reachable from it and everything
    // above. A branch that can no longer cover a missing pitch is dropped.
    let mut reach = [0u16; STRINGS + 1];
    for string in (0..STRINGS).rev() {
        let mut mask = reach[string + 1];
        for &fret in &candidates[string] {
            if fret >= 0 {
                mask |= 1 << pitch_class(string, query.capo, fret);
            }
        }
        reach[string] = mask;
    }

    let mut search = Search {
        required,
        bass: query.bass_pitch(),
        capo: query.capo,
        max_span: query.max_span,
        min_strings: query.min_strings(),
        reach,
        found: Vec::new(),
    };

    let mut frets = [-1i8; STRINGS];
    search.walk(0, &mut frets, 0, 0, 0, 0, &candidates);

    search.found.sort_by(|a, b| {
        a.cost
            .total_cmp(&b.cost)
            .then_with(|| a.frets.cmp(&b.frets))
    });
    search.found.dedup_by(|a, b| a.frets == b.frets);
    search.found.truncate(query.limit);
    search.found
}

struct Search {
    required: u16,
    bass: u8,
    capo: u8,
    max_span: u8,
    min_strings: usize,
    reach: [u16; STRINGS + 1],
    found: Vec<Voicing>,
}

impl Search {
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        string: usize,
        frets: &mut [i8; STRINGS],
        covered: u16,
        sounding: usize,
        min_f: i8,
        max_f: i8,
        candidates: &[Vec<i8>; STRINGS],
    ) {
        if min_f > 0 && max_f > 0 && (max_f - min_f) as u8 > self.max_span {
            return;
        }
        // A pitch that no remaining string can reach dooms this branch.
        if self.required & !covered & !self.reach[string] != 0 {
            return;
        }

        if string == STRINGS {
            if sounding < self.min_strings || covered != self.required {
                return;
            }
            self.evaluate(frets);
            return;
        }

        for &fret in &candidates[string] {
            frets[string] = fret;
            let (next_min, next_max) = if fret >= 1 {
                (
                    if min_f <= 0 { fret } else { min_f.min(fret) },
                    if max_f <= 0 { fret } else { max_f.max(fret) },
                )
            } else {
                (min_f, max_f)
            };
            let next_covered = if fret >= 0 {
                covered | (1 << pitch_class(string, self.capo, fret))
            } else {
                covered
            };
            let next_sounding = sounding + usize::from(fret >= 0);
            self.walk(
                string + 1,
                frets,
                next_covered,
                next_sounding,
                next_min,
                next_max,
                candidates,
            );
        }
    }

    fn evaluate(&mut self, frets: &[i8; STRINGS]) {
        let Some(low) = frets.iter().position(|f| *f >= 0) else {
            return;
        };
        if pitch_class(low, self.capo, frets[low]) != self.bass {
            return;
        }

        let highest = frets.iter().rposition(|f| *f >= 0).expect("lowest exists");
        let mut muted = 0usize;
        let mut inner = 0usize;
        for (string, &fret) in frets.iter().enumerate() {
            if fret < 0 {
                muted += 1;
                if string > low && string < highest {
                    inner += 1;
                }
            }
        }

        let (fingers, barre) = fingering(frets);
        // A player has four fretting fingers; a fifth note must come from a
        // barre or from an open string.
        if fingers > MAX_FINGERS {
            return;
        }
        let min_fret = frets.iter().filter(|f| **f >= 1).min().copied().unwrap_or(0) as u8;
        let max_fret = frets.iter().filter(|f| **f >= 1).max().copied().unwrap_or(0) as u8;
        let span = max_fret.saturating_sub(min_fret);
        let open = frets.iter().filter(|f| **f == 0).count();

        // Open strings only belong in open position.
        if open > 0 && max_fret > OPEN_POSITION_LIMIT {
            return;
        }

        // Playability: a clean, low, open shape beats a crowded high one.
        let cost = 10.0 * inner as f64
            + 1.2 * muted as f64
            + 0.9 * fingers as f64
            + 0.35 * min_fret as f64
            + 0.6 * span as f64
            - 0.7 * open as f64;

        self.found.push(Voicing {
            frets: *frets,
            min_fret,
            max_fret,
            fingers,
            barre,
            cost,
        });
    }
}

/// Fingers needed and the barre fret, if any.
///
/// A barre is the lowest pressed fret held on two or more strings with no open
/// or muted string between them: the finger lies across all of them. It costs
/// one finger instead of one per string.
fn fingering(frets: &[i8; STRINGS]) -> (u8, Option<u8>) {
    let mut counts = [0u8; 32];
    let mut lowest: Option<u8> = None;
    for &fret in frets.iter() {
        if fret >= 1 {
            counts[fret as usize] += 1;
            lowest = Some(lowest.map_or(fret as u8, |l: u8| l.min(fret as u8)));
        }
    }

    let Some(lowest) = lowest else {
        return (0, None);
    };

    let barre = if counts[lowest as usize] >= 2 && !broken_by_open(frets, lowest) {
        Some(lowest)
    } else {
        None
    };

    let mut fingers = 0u8;
    for fret in 1..counts.len() {
        if counts[fret] == 0 {
            continue;
        }
        fingers += if Some(fret as u8) == barre {
            1
        } else {
            counts[fret]
        };
    }
    (fingers, barre)
}

/// True when an open or muted string sits between two strings pressed at
/// `fret`, so the finger cannot span them.
fn broken_by_open(frets: &[i8; STRINGS], fret: u8) -> bool {
    let at: Vec<usize> = frets
        .iter()
        .enumerate()
        .filter(|(_, f)| **f == fret as i8)
        .map(|(index, _)| index)
        .collect();
    let (Some(&first), Some(&last)) = (at.first(), at.last()) else {
        return true;
    };
    frets[first..=last].iter().any(|f| *f < fret as i8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const MAJOR: [u8; 3] = [0, 4, 7];
    const MINOR: [u8; 3] = [0, 3, 7];
    const DOM7: [u8; 4] = [0, 4, 7, 10];

    fn best(root: u8, intervals: &[u8]) -> Voicing {
        *voicings(&Query::new(root, intervals))
            .first()
            .expect("a voicing exists")
    }

    #[test]
    fn c_major_uses_the_open_shape() {
        let v = best(0, &MAJOR);
        assert_eq!(v.frets, [-1, 3, 2, 0, 1, 0]);
        assert_eq!(v.fingers, 3);
        assert_eq!(v.barre, None);
        assert_eq!(v.min_fret, 1);
        assert_eq!(v.max_fret, 3);
    }

    #[test]
    fn f_major_uses_the_barre_shape() {
        let v = best(5, &MAJOR);
        assert_eq!(v.frets, [1, 3, 3, 2, 1, 1]);
        assert_eq!(v.barre, Some(1));
        assert_eq!(v.fingers, 4, "barre + middle + two ring fingers");
    }

    #[test]
    fn g_major_uses_the_open_shape() {
        let v = best(7, &MAJOR);
        assert_eq!(v.frets, [3, 2, 0, 0, 0, 3]);
        assert_eq!(v.fingers, 3);
        assert_eq!(v.barre, None);
    }

    #[test]
    fn a_minor_uses_the_open_shape() {
        let v = best(9, &MINOR);
        assert_eq!(v.frets, [-1, 0, 2, 2, 1, 0]);
        assert_eq!(v.fingers, 3);
    }

    #[test]
    fn d_major_mutes_the_two_low_strings() {
        let v = best(2, &MAJOR);
        assert_eq!(v.frets, [-1, -1, 0, 2, 3, 2]);
    }

    #[test]
    fn e_major_uses_the_open_shape() {
        let v = best(4, &MAJOR);
        assert_eq!(v.frets, [0, 2, 2, 1, 0, 0]);
        assert_eq!(v.fingers, 3);
    }

    #[test]
    fn b7_needs_four_fingers() {
        let v = best(11, &DOM7);
        assert_eq!(v.frets, [-1, 2, 1, 2, 0, 2]);
        assert_eq!(v.fingers, 4);
    }

    #[test]
    fn the_shape_sounds_exactly_the_chord() {
        let v = best(0, &MAJOR);
        let pitches: BTreeSet<u8> = v.pitches(0).into_iter().collect();
        assert_eq!(pitches, BTreeSet::from([0, 4, 7]));
        assert_eq!(v.bass(0), Some(0));
    }

    #[test]
    fn a_slash_bass_moves_the_lowest_note() {
        let v = voicings(&Query::new(0, &MAJOR).with_bass(Some(4)))
            .first()
            .copied()
            .expect("a first inversion exists");

        assert_eq!(v.bass(0), Some(4));
        let pitches: BTreeSet<u8> = v.pitches(0).into_iter().collect();
        assert_eq!(pitches, BTreeSet::from([0, 4, 7]));
    }

    #[test]
    fn every_returned_shape_satisfies_the_invariants() {
        let intervals: [&[u8]; 8] = [
            &[0, 4, 7],
            &[0, 3, 7],
            &[0, 4, 7, 10],
            &[0, 4, 7, 11],
            &[0, 3, 7, 10],
            &[0, 3, 6],
            &[0, 5, 7],
            &[0, 4, 8],
        ];

        for intervals in intervals {
            for root in 0u8..12 {
                for capo in 0u8..=2 {
                    let query = Query::new(root, intervals).with_capo(capo);
                    let required: BTreeSet<u8> = intervals
                        .iter()
                        .map(|i| (root + i) % 12)
                        .collect();
                    let bass = root % 12;

                    for voicing in voicings(&query) {
                        let pitches: BTreeSet<u8> =
                            voicing.pitches(capo).into_iter().collect();
                        assert_eq!(
                            pitches, required,
                            "root {root} capo {capo} frets {:?}",
                            voicing.frets
                        );
                        assert_eq!(voicing.bass(capo), Some(bass));
                        assert!(
                            voicing.max_fret - voicing.min_fret <= DEFAULT_MAX_SPAN,
                            "span too wide: {:?}",
                            voicing.frets
                        );
                        assert!(voicing.frets.iter().all(|f| (-1..=15).contains(f)));
                        assert!(voicing.fingers <= MAX_FINGERS, "{} fingers", voicing.fingers);
                    }
                }
            }
        }
    }

    #[test]
    fn a_capo_keeps_the_sounding_chord() {
        // A capo does not change the chord, only the shape used to play it.
        for capo in 0u8..=5 {
            let query = Query::new(0, &MAJOR).with_capo(capo);
            let v = voicings(&query).first().copied().expect("exists");
            let pitches: BTreeSet<u8> = v.pitches(capo).into_iter().collect();
            assert_eq!(pitches, BTreeSet::from([0, 4, 7]), "capo {capo}");
            assert_eq!(v.bass(capo), Some(0), "capo {capo}");
        }
    }

    #[test]
    fn a_capo_changes_the_shape() {
        let open = best(0, &MAJOR);
        let capoed = *voicings(&Query::new(0, &MAJOR).with_capo(2))
            .first()
            .expect("exists");
        assert_ne!(open.frets, capoed.frets);
    }

    #[test]
    fn results_are_sorted_by_cost_and_capped() {
        for root in 0u8..12 {
            let found = voicings(&Query::new(root, &MAJOR));
            assert!(!found.is_empty(), "root {root} has no shape");
            assert!(found.len() <= DEFAULT_LIMIT);
            for pair in found.windows(2) {
                assert!(pair[0].cost <= pair[1].cost, "root {root} is unsorted");
            }
        }
    }

    #[test]
    fn the_limit_is_respected() {
        assert_eq!(voicings(&Query::new(0, &MAJOR).with_limit(1)).len(), 1);
        assert!(voicings(&Query::new(0, &MAJOR).with_limit(0)).is_empty());
    }

    #[test]
    fn the_same_query_always_gives_the_same_answer() {
        let first = voicings(&Query::new(3, &DOM7));
        let second = voicings(&Query::new(3, &DOM7));
        assert_eq!(first, second);
    }

    #[test]
    fn a_chord_with_no_pitches_has_no_shapes() {
        assert!(voicings(&Query::new(0, &[])).is_empty());
    }

    #[test]
    fn no_shape_has_a_muted_string_between_two_sounding_ones() {
        // Not every chord allows this, but the common ones must not need an
        // inner mute: it is unplayable without a spare finger.
        for root in 0u8..12 {
            let v = best(root, &MAJOR);
            let low = v.frets.iter().position(|f| *f >= 0).unwrap();
            let high = v.frets.iter().rposition(|f| *f >= 0).unwrap();
            assert!(
                v.frets[low..=high].iter().all(|f| *f >= 0),
                "root {root} mutes inside {:?}",
                v.frets
            );
        }
    }

    #[test]
    fn no_shape_needs_more_than_four_fingers() {
        let shapes: [&[u8]; 6] = [
            &[0, 4, 7],
            &[0, 3, 7],
            &[0, 4, 7, 10],
            &[0, 3, 6, 9],
            &[0, 4, 7, 11, 2],
            &[0, 2, 4, 5, 7, 9, 10],
        ];
        for intervals in shapes {
            for root in 0u8..12 {
                for voicing in voicings(&Query::new(root, intervals)) {
                    assert!(
                        voicing.fingers <= MAX_FINGERS,
                        "root {root} {:?} needs {} fingers",
                        voicing.frets,
                        voicing.fingers
                    );
                }
            }
        }
    }

    #[test]
    fn a_barre_is_not_counted_when_an_open_string_breaks_it() {
        // 3 x 0 x x 3 would look like a barre at 3, but the open D string is
        // between the two pressed strings, so it is two fingers.
        let frets = [3, -1, 0, -1, -1, 3];
        let (fingers, barre) = fingering(&frets);
        assert_eq!(barre, None);
        assert_eq!(fingers, 2);
    }

    #[test]
    fn open_shapes_need_no_fingers_counted_for_open_strings() {
        let (fingers, barre) = fingering(&[0, 0, 0, 0, 0, 0]);
        assert_eq!(fingers, 0);
        assert_eq!(barre, None);
    }

    #[test]
    fn the_pitch_class_helper_handles_the_capo() {
        assert_eq!(pitch_class(0, 0, 0), 4, "low E is E");
        assert_eq!(pitch_class(0, 2, 0), 6, "capo 2 turns the low E into F#");
        assert_eq!(pitch_class(1, 0, 3), 0, "A string fret 3 is C");
    }

    #[test]
    fn every_app_chord_type_fits_the_six_strings() {
        use ct_taxonomy::ChordType;

        let mut missing = Vec::new();
        for chord_type in ChordType::ALL {
            // A six-string guitar cannot sound seven different pitch classes
            // with every tone present, so `13` has no complete shape. That is
            // a property of the instrument, not a search bug.
            let expect_shape = chord_type.intervals().len() <= STRINGS;
            for root in 0u8..12 {
                let found = !voicings(&Query::new(root, chord_type.intervals())).is_empty();
                if found != expect_shape {
                    missing.push(format!("{} root {root}", chord_type.label()));
                }
            }
        }
        assert!(missing.is_empty(), "wrong shape availability for: {}", missing.join(", "));
    }
}
