//! Chord labels, parsed into one canonical form.
//!
//! The harness has to compare three sources that each spell chords their own
//! way:
//!
//! * the dictionary the model emits (`C:min7`, `C:maj/3`, `C:sus4(b7)`),
//! * MIREX-style `.lab` files (`C:maj7`, `N`), and
//! * labels derived from MIDI note content.
//!
//! All three go through [`Chord::parse`], so a difference in spelling can never
//! be mistaken for a difference in harmony. A chord is stored as a root, the
//! set of intervals above that root, and an optional bass. Intervals are kept
//! as a bitmask over the 12 pitch classes, which makes "same third, any
//! extensions" a single mask test.

/// A chord in canonical form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    /// Pitch class of the root, or `None` for "no chord".
    pub root: Option<u8>,
    /// Bit `i` is set when the pitch class `root + i` belongs to the chord.
    /// Always contains bit 0 for a real chord.
    pub intervals: u16,
    /// Bass pitch class when it differs from the root.
    pub bass: Option<u8>,
}

/// How much of a chord two labels agree on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Granularity {
    /// Root only; "no chord" matches only "no chord".
    Root,
    /// Root and the third (major, minor, or neither).
    MajMin,
    /// Root and the seventh interval, including its absence.
    Seventh,
    /// Root, every interval, and the bass.
    Full,
}

impl Chord {
    /// The "no chord" sentinel.
    pub const NONE: Chord = Chord {
        root: None,
        intervals: 0,
        bass: None,
    };

    pub fn is_none(&self) -> bool {
        self.root.is_none()
    }

    /// Build from a root and intervals relative to it.
    pub fn new(root: u8, intervals: &[u8], bass: Option<u8>) -> Chord {
        let mut mask = 0u16;
        for step in intervals {
            mask |= 1 << (step % 12);
        }
        mask |= 1; // the root is always part of the chord
        Chord {
            root: Some(root % 12),
            intervals: mask,
            bass: bass.map(|b| b % 12).filter(|b| Some(*b) != Some(root % 12)),
        }
    }

    /// Third of the chord, as an interval above the root.
    pub fn third(&self) -> Option<u8> {
        match (self.has(4), self.has(3)) {
            (true, false) => Some(4),
            (false, true) => Some(3),
            (true, true) => Some(4), // "add b3" is not a third change; major wins
            (false, false) => None,
        }
    }

    /// Seventh of the chord, as an interval above the root.
    pub fn seventh(&self) -> Option<u8> {
        if self.has(11) {
            Some(11)
        } else if self.has(10) {
            Some(10)
        } else if self.has(9) {
            Some(9)
        } else {
            None
        }
    }

    fn has(&self, step: u8) -> bool {
        self.intervals & (1 << (step % 12)) != 0
    }

    /// Whether two labels agree at `granularity`.
    ///
    /// Frame accuracy is reported at these four levels because a decoder that
    /// finds the right root but the wrong extension is a different kind of
    /// failure from one that misses the chord entirely.
    pub fn agrees_with(&self, other: &Chord, granularity: Granularity) -> bool {
        match (self.root, other.root) {
            (None, None) => return true,
            (Some(_), None) | (None, Some(_)) => return false,
            (Some(a), Some(b)) if a != b => return false,
            _ => {}
        }
        match granularity {
            Granularity::Root => true,
            Granularity::MajMin => self.third() == other.third(),
            Granularity::Seventh => self.seventh() == other.seventh(),
            Granularity::Full => self.intervals == other.intervals && self.bass == other.bass,
        }
    }

    /// Parse a chord label.
    ///
    /// Accepts the dictionary's Harte-style labels (`C:min7`, `C:maj/3`,
    /// `C:sus4(b7)`), pitch-class lists (`F:(b3,5,b7,11)`) and the shorthand a
    /// person writes by hand (`Am`, `C`, `F#m7`, `C/G`, `N.C.`). Returns `None`
    /// for text that is not a chord, which callers treat as "unlabelled" and
    /// keep out of the metrics.
    pub fn parse(text: &str) -> Option<Chord> {
        let text = text.trim().trim_matches('|').trim();
        if text.is_empty() {
            return None;
        }
        let lower = text.to_ascii_lowercase();
        if matches!(lower.as_str(), "n" | "n.c." | "nc" | "none" | "silence" | "x" | "no_chord") {
            return Some(Chord::NONE);
        }

        // Root: letter with optional accidental.
        let bytes = text.as_bytes();
        let letter = bytes[0].to_ascii_uppercase();
        let mut root = match letter {
            b'C' => 0u8,
            b'D' => 2,
            b'E' => 4,
            b'F' => 5,
            b'G' => 7,
            b'A' => 9,
            b'B' => 11,
            _ => return None,
        };
        let mut at = 1usize;
        while at < bytes.len() {
            match bytes[at] {
                b'#' => root = (root + 1) % 12,
                b'b' => root = (root + 11) % 12,
                _ => break,
            }
            at += 1;
        }

        let rest = &text[at..];

        // Harte separates the quality with ':'; shorthand does not.
        let (quality, bass) = match rest.split_once('/') {
            Some((left, right)) => (left, Some(right)),
            None => (rest, None),
        };

        let quality = quality.strip_prefix(':').unwrap_or(quality);
        let intervals = parse_quality(quality)?;

        let bass = match bass {
            Some(token) => Some(parse_bass(token, root)?),
            None => None,
        };

        Some(Chord::new(root, &intervals, bass))
    }
}

/// Intervals for a quality token, relative to the root.
fn parse_quality(quality: &str) -> Option<Vec<u8>> {
    let q = quality.trim();
    if q.is_empty() {
        return Some(vec![0, 4, 7]);
    }
    if let Some(inner) = q.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        return parse_degrees(inner);
    }
    quality_table(q)
}

fn quality_table(q: &str) -> Option<Vec<u8>> {
    // Case matters for "M" (major) and "m" (minor), so the short forms are
    // matched on the literal text before any lowercasing.
    let case_sensitive: Option<&[u8]> = match q {
        "M" => Some(&[0, 4, 7]),
        "m" => Some(&[0, 3, 7]),
        "M7" => Some(&[0, 4, 7, 11]),
        "M9" => Some(&[0, 4, 7, 11, 2]),
        "m7" => Some(&[0, 3, 7, 10]),
        "m9" => Some(&[0, 3, 7, 10, 2]),
        "m6" => Some(&[0, 3, 7, 9]),
        "m11" => Some(&[0, 3, 7, 10, 2, 5]),
        "m13" => Some(&[0, 3, 7, 10, 2, 5, 9]),
        "mM7" | "mMaj7" => Some(&[0, 3, 7, 11]),
        _ => None,
    };
    if let Some(intervals) = case_sensitive {
        return Some(intervals.to_vec());
    }

    let lower = q.to_ascii_lowercase();
    let intervals: &[u8] = match lower.as_str() {
        "maj" | "" => &[0, 4, 7],
        "min" => &[0, 3, 7],
        "dim" | "o" => &[0, 3, 6],
        "aug" | "+" => &[0, 4, 8],
        "sus4" | "sus" => &[0, 5, 7],
        "sus2" => &[0, 2, 7],
        "5" => &[0, 7],
        "maj7" => &[0, 4, 7, 11],
        "min7" => &[0, 3, 7, 10],
        "7" => &[0, 4, 7, 10],
        "hdim7" | "m7b5" | "\u{f8}7" | "0" => &[0, 3, 6, 10],
        "dim7" | "o7" => &[0, 3, 6, 9],
        "minmaj7" | "mmaj7" => &[0, 3, 7, 11],
        "6" => &[0, 4, 7, 9],
        "min6" => &[0, 3, 7, 9],
        "maj9" => &[0, 4, 7, 11, 2],
        "min9" => &[0, 3, 7, 10, 2],
        "9" => &[0, 4, 7, 10, 2],
        "min11" => &[0, 3, 7, 10, 2, 5],
        "11" => &[0, 4, 7, 10, 2, 5],
        "min13" => &[0, 3, 7, 10, 2, 5, 9],
        "13" => &[0, 4, 7, 10, 2, 5, 9],
        "add9" => &[0, 4, 7, 2],
        "7sus4" => &[0, 5, 7, 10],
        "sus4(b7)" => &[0, 5, 7, 10],
        "aug7" | "7#5" => &[0, 4, 8, 10],
        _ => return None,
    };
    Some(intervals.to_vec())
}

/// Parse a comma or space separated list of scale degrees (`b3,5,b7,11`).
fn parse_degrees(inner: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for token in inner.split(|c: char| c == ',' || c.is_whitespace()) {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        out.push(parse_degree(token)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Semitones above the root for a degree like `b3`, `#9`, `11`.
fn parse_degree(token: &str) -> Option<u8> {
    let mut shift = 0i16;
    let mut digits = String::new();
    for ch in token.chars() {
        match ch {
            '#' | '\u{266f}' => shift += 1,
            'b' | '\u{266d}' => shift -= 1,
            c if c.is_ascii_digit() => digits.push(c),
            _ => return None,
        }
    }
    let number: i16 = digits.parse().ok()?;
    let base = match number {
        1 => 0,
        2 => 2,
        3 => 4,
        4 => 5,
        5 => 7,
        6 => 9,
        7 => 11,
        8 => 0,
        9 => 2,
        10 => 4,
        11 => 5,
        12 => 7,
        13 => 9,
        _ => return None,
    };
    Some((((base + shift) % 12 + 12) % 12) as u8)
}

/// Absolute pitch class of a bass token: a note name (`G`, `Bb`) or a degree
/// (`b7`, `3`).
fn parse_bass(token: &str, root: u8) -> Option<u8> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    // A note name is a letter A..G with optional accidentals and nothing else.
    // That must be decided before degrees, because "b7" also starts with a
    // letter that looks like B.
    let mut chars = token.chars();
    let letter = chars.next()?;
    let is_note = matches!(letter.to_ascii_uppercase(), 'A'..='G')
        && chars.all(|c| c == '#' || c == 'b' || c == '\u{266f}' || c == '\u{266d}');
    if is_note {
        return Chord::parse(token).and_then(|c| c.root);
    }
    parse_degree(token).map(|step| (root + step) % 12)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcs(chord: &Chord) -> Vec<u8> {
        let root = chord.root.unwrap();
        (0..12u8)
            .filter(|i| chord.intervals & (1 << i) != 0)
            .map(|i| (root + i) % 12)
            .collect()
    }

    #[test]
    fn dictionary_labels_parse_to_their_intervals() {
        let maj7 = Chord::parse("C:maj7").unwrap();
        assert_eq!(maj7.root, Some(0));
        assert_eq!(pcs(&maj7), vec![0, 4, 7, 11]);

        let slash = Chord::parse("C:min/b7").unwrap();
        assert_eq!(slash.bass, Some(10), "b7 bass of C is Bb");
        assert_eq!(pcs(&slash), vec![0, 3, 7]);

        let sus = Chord::parse("C:sus4(b7)").unwrap();
        assert_eq!(pcs(&sus), vec![0, 5, 7, 10]);

        let thirteenth = Chord::parse("C:13").unwrap();
        assert!(thirteenth.has(10) && thirteenth.has(2) && thirteenth.has(5) && thirteenth.has(9));
    }

    #[test]
    fn every_dictionary_label_parses() {
        let text = std::fs::read_to_string(ct_decode_asset()).expect("chords.json");
        let raw: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
        let mut failures = Vec::new();
        for entry in raw {
            let name = entry["name"].as_str().unwrap();
            if Chord::parse(name).is_none() {
                failures.push(name.to_string());
            }
        }
        assert!(failures.is_empty(), "unparsed dictionary labels: {failures:?}");
    }

    fn ct_decode_asset() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/chords.json")
    }

    #[test]
    fn harte_pitch_lists_parse() {
        let chord = Chord::parse("F:(b3,5,b7,11)").unwrap();
        assert_eq!(chord.root, Some(5));
        let mut sounding = pcs(&chord);
        sounding.sort_unstable();
        assert_eq!(sounding, vec![0, 3, 5, 8, 10], "C, Eb, F, Ab, Bb");
    }

    #[test]
    fn shorthand_parses_like_a_person_writes_it() {
        assert_eq!(Chord::parse("Am").unwrap(), Chord::parse("A:min").unwrap());
        assert_eq!(Chord::parse("C").unwrap(), Chord::parse("C:maj").unwrap());
        assert_eq!(Chord::parse("F#m7").unwrap(), Chord::parse("F#:min7").unwrap());
        assert_eq!(Chord::parse("C/G").unwrap().bass, Some(7));
        assert_eq!(Chord::parse("Bb").unwrap().root, Some(10));
        assert_eq!(Chord::parse("N.C.").unwrap(), Chord::NONE);
        assert_eq!(Chord::parse("N").unwrap(), Chord::NONE);
    }

    #[test]
    fn unknown_text_is_not_a_chord() {
        assert!(Chord::parse("???").is_none());
        assert!(Chord::parse("").is_none());
        assert!(Chord::parse("H:min").is_none());
    }

    #[test]
    fn a_bass_equal_to_the_root_is_not_a_slash() {
        let chord = Chord::parse("C:maj/1").unwrap();
        assert_eq!(chord.bass, None, "C/E is still a slash, C/C is not");
    }

    #[test]
    fn granularities_separate_the_kinds_of_error() {
        let c_maj = Chord::parse("C:maj").unwrap();
        let c_maj7 = Chord::parse("C:maj7").unwrap();
        let c_7 = Chord::parse("C:7").unwrap();
        let a_min = Chord::parse("A:min").unwrap();

        assert!(c_maj.agrees_with(&c_maj7, Granularity::Root));
        assert!(c_maj.agrees_with(&c_maj7, Granularity::MajMin));
        assert!(!c_maj.agrees_with(&c_maj7, Granularity::Seventh));
        assert!(!c_maj.agrees_with(&c_maj7, Granularity::Full));

        assert!(c_maj7.agrees_with(&c_maj7, Granularity::Full));
        assert!(!c_7.agrees_with(&c_maj7, Granularity::Seventh));
        assert!(!c_maj.agrees_with(&a_min, Granularity::Root));

        // "No chord" is its own class at every level.
        assert!(Chord::NONE.agrees_with(&Chord::NONE, Granularity::Full));
        assert!(!Chord::NONE.agrees_with(&c_maj, Granularity::Root));
    }
}
