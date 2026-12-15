//! Reference timelines: `.lab` files and in-memory spans.
//!
//! The format is the one MIREX uses and every annotation set can be exported
//! to: one span per line, `start end label`, times in seconds. A label may be
//! any spelling [`Chord::parse`] understands. A line whose label does not parse
//! becomes an *unlabelled* span, which keeps it out of the metrics instead of
//! silently counting as a miss.

use crate::chord::Chord;

/// One stretch of time with the chord that sounds during it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start: f64,
    pub end: f64,
    /// `None` means "the reference does not say", which is different from
    /// [`Chord::NONE`] ("nothing is playing").
    pub chord: Option<Chord>,
}

impl Span {
    pub fn duration(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    pub fn labelled(&self) -> bool {
        self.chord.is_some()
    }
}

/// Parse the text of a `.lab` file.
pub fn parse_lab(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('%') {
            continue;
        }
        let mut parts = line.splitn(3, char::is_whitespace);
        let (Some(start), Some(end), Some(label)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(start), Ok(end)) = (start.parse::<f64>(), end.parse::<f64>()) else {
            continue;
        };
        if end <= start {
            continue;
        }
        spans.push(Span {
            start,
            end,
            chord: Chord::parse(label.trim()),
        });
    }
    spans.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    spans
}

/// Render spans back to `.lab` text, for inspecting a derived timeline.
pub fn write_lab(spans: &[Span]) -> String {
    let mut out = String::new();
    for span in spans {
        out.push_str(&format!(
            "{:.3} {:.3} {}\n",
            span.start,
            span.end,
            span.chord.map(|c| c.to_string()).unwrap_or_else(|| "X".into())
        ));
    }
    out
}

impl std::fmt::Display for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
        ];
        let Some(root) = self.root else {
            return write!(f, "N");
        };
        write!(f, "{}", NAMES[root as usize])?;
        // Spell the interval set back as degrees, which `Chord::parse` reads.
        let mut degrees: Vec<String> = Vec::new();
        for step in 0..12u8 {
            if self.intervals & (1 << step) == 0 {
                continue;
            }
            degrees.push(match step {
                0 => "1".to_string(),
                1 => "b2".to_string(),
                2 => "2".to_string(),
                3 => "b3".to_string(),
                4 => "3".to_string(),
                5 => "4".to_string(),
                6 => "b5".to_string(),
                7 => "5".to_string(),
                8 => "b6".to_string(),
                9 => "6".to_string(),
                10 => "b7".to_string(),
                _ => "7".to_string(),
            });
        }
        write!(f, ":({})", degrees.join(","))?;
        if let Some(bass) = self.bass {
            write!(f, "/{}", NAMES[bass as usize])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lab_file_keeps_its_timeline() {
        let spans = parse_lab(
            "\
# start end label
0.000 1.500 C:maj
1.500 3.000 A:min
3.000 4.000 N
4.000 4.500 ???
",
        );
        assert_eq!(spans.len(), 4);
        assert_eq!(spans[1].chord, Some(Chord::parse("A:min").unwrap()));
        assert_eq!(spans[2].chord, Some(Chord::NONE));
        assert_eq!(spans[3].chord, None, "unparseable labels stay unlabelled");
        assert!(spans[3].labelled() == false);
    }

    #[test]
    fn malformed_lines_are_skipped_not_guessed() {
        let spans = parse_lab("0.0 1.0\nnonsense\n1.0 0.5 C:maj\n2.0 3.0 C:maj\n");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].start, 2.0);
    }

    #[test]
    fn writing_then_parsing_round_trips() {
        let spans = parse_lab("0.000 1.000 C:maj7\n1.000 2.000 A:min/b3\n");
        let again = parse_lab(&write_lab(&spans));
        assert_eq!(spans, again);
    }
}
