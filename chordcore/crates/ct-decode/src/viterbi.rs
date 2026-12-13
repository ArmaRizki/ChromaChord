//! Frame-wise probability container and the Viterbi sequence decoder.
//!
//! This is a faithful port of `decodeRaw` from the reference `decoder.js`,
//! including its float32 rounding and its restricted transition rule.

use crate::dict::Dictionary;

/// Width of each probability head, in the order the graph returns them.
pub const HEAD_WIDTHS: [usize; 6] = [73, 13, 4, 4, 3, 3];

/// Head names, matching the ONNX output names.
pub const HEAD_NAMES: [&str; 6] = [
    "triad",
    "bass",
    "seventh",
    "ninth",
    "eleventh",
    "thirteenth",
];

/// Log-domain cost of changing chord between two frames.
pub const SWITCH_PENALTY: f32 = 30.0;

#[inline]
fn fround(x: f64) -> f32 {
    x as f32
}

/// Six frame-major probability matrices, one per head.
#[derive(Debug, Clone)]
pub struct HeadProbabilities {
    pub frames: usize,
    pub heads: [Vec<f32>; 6],
}

impl HeadProbabilities {
    /// Allocate zeroed matrices for `frames` frames.
    pub fn new(frames: usize) -> Self {
        Self {
            frames,
            heads: std::array::from_fn(|i| vec![0.0; frames * HEAD_WIDTHS[i]]),
        }
    }

    /// Build from six matrices, checking their lengths.
    pub fn from_heads(heads: [Vec<f32>; 6]) -> std::result::Result<Self, String> {
        let frames = heads[0].len() / HEAD_WIDTHS[0];
        for (i, head) in heads.iter().enumerate() {
            let want = frames * HEAD_WIDTHS[i];
            if head.len() != want {
                return Err(format!(
                    "head {} has {} values, expected {want} for {frames} frames",
                    HEAD_NAMES[i],
                    head.len()
                ));
            }
        }
        Ok(Self { frames, heads })
    }

    /// One probability value.
    #[inline]
    pub fn at(&self, head: usize, t: usize, k: usize) -> f32 {
        self.heads[head][t * HEAD_WIDTHS[head] + k]
    }

    /// Mutable access, used by tests and by the ONNX binding.
    #[inline]
    pub fn at_mut(&mut self, head: usize, t: usize, k: usize) -> &mut f32 {
        let width = HEAD_WIDTHS[head];
        &mut self.heads[head][t * width + k]
    }
}

/// A decoded chord segment in frame coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawSegment {
    /// First frame of the segment.
    pub start_frame: usize,
    /// One past the last frame of the segment.
    pub end_frame: usize,
    /// Index into [`Dictionary::entries`].
    pub entry: usize,
}

impl RawSegment {
    pub fn start_seconds(&self) -> f64 {
        self.start_frame as f64 * crate::FRAME_SECONDS
    }

    pub fn end_seconds(&self) -> f64 {
        self.end_frame as f64 * crate::FRAME_SECONDS
    }

    pub fn frames(&self) -> usize {
        self.end_frame - self.start_frame
    }
}

/// Observation log-score of `entry` at frame `t`.
///
/// Each present component contributes `log(p)`. Absent components (`-1`) are
/// skipped, and the bass head is offset by one because index 0 means "no bass".
fn observation(probs: &HeadProbabilities, entry: &[i32; 6], t: usize) -> f32 {
    let mut v = fround((probs.at(0, t, entry[0] as usize) as f64).ln());

    if entry[1] >= -1 {
        let k = (entry[1] + 1) as usize;
        v = fround(v as f64 + fround((probs.at(1, t, k) as f64).ln()) as f64);
    }
    for head in 2..6 {
        if entry[head] >= 0 {
            let k = entry[head] as usize;
            v = fround(v as f64 + fround((probs.at(head, t, k) as f64).ln()) as f64);
        }
    }
    v
}

/// Decode a chord sequence.
///
/// Returns contiguous, non-overlapping segments covering every frame.
pub fn decode(probs: &HeadProbabilities, dict: &Dictionary) -> Vec<RawSegment> {
    let n = probs.frames;
    if n == 0 {
        return Vec::new();
    }

    let valid = dict.valid_indices();
    let nc = valid.len();
    assert!(nc > 0, "dictionary has no emittable entries");

    let mut back = vec![0i32; n * nc];
    let mut prev = vec![0f32; nc];
    let mut curr = vec![0f32; nc];
    let mut best = 0usize;

    for (c, slot) in prev.iter_mut().enumerate() {
        *slot = if c == 0 {
            observation(probs, &dict.entries[valid[c]].indices, 0)
        } else {
            f32::NEG_INFINITY
        };
    }

    for t in 1..n {
        let change = fround(prev[best] as f64 - SWITCH_PENALTY as f64);
        let mut next_best = 0usize;

        for c in 0..nc {
            let same = prev[c];
            let base = if same > change { same } else { change };
            let score = observation(probs, &dict.entries[valid[c]].indices, t);

            curr[c] = fround(base as f64 + score as f64);
            back[t * nc + c] = if same > change { c as i32 } else { best as i32 };

            if curr[c] > curr[next_best] {
                next_best = c;
            }
        }

        std::mem::swap(&mut prev, &mut curr);
        best = next_best;
    }

    let mut labels = vec![0i32; n];
    labels[n - 1] = best as i32;
    for t in (0..n - 1).rev() {
        labels[t] = back[(t + 1) * nc + labels[t + 1] as usize];
    }

    let mut segments = Vec::new();
    let mut start = 0usize;
    for t in 0..n {
        if t + 1 == n || labels[t + 1] != labels[t] {
            segments.push(RawSegment {
                start_frame: start,
                end_frame: t + 1,
                entry: valid[labels[t] as usize],
            });
            start = t + 1;
        }
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dict::default_asset_path;

    fn dict() -> Dictionary {
        Dictionary::load(default_asset_path()).expect("dictionary loads")
    }

    /// Build probabilities that strongly favour one dictionary entry.
    ///
    /// Background is set very low so the wanted components dominate: a uniform
    /// background would make "no chord" artificially competitive, because it
    /// has only two components to score instead of six.
    fn favour(dict: &Dictionary, entry_name: &str, frames: usize) -> HeadProbabilities {
        let entry = dict.find(entry_name).expect("entry exists");
        let mut probs = HeadProbabilities::new(frames);
        for t in 0..frames {
            for head in 0..6 {
                let width = HEAD_WIDTHS[head];
                for k in 0..width {
                    *probs.at_mut(head, t, k) = 1e-6;
                }
            }
            for head in 0..6 {
                let idx = entry.indices[head];
                if head == 1 {
                    if idx >= -1 {
                        *probs.at_mut(1, t, (idx + 1) as usize) = 0.9;
                    }
                } else if idx >= 0 {
                    *probs.at_mut(head, t, idx as usize) = 0.9;
                }
            }
        }
        probs
    }

    #[test]
    fn first_frame_is_the_sentinel() {
        // The reference seeds only state 0 with a finite score, so the very
        // first frame always belongs to the dictionary's no-chord entry and
        // every later state traces back through it. This is a property of
        // `decodeRaw`, not a bug in the port: post-processing decides whether
        // to keep a one-frame "no chord" prefix.
        let d = dict();
        let probs = favour(&d, "C:maj", 50);
        let segs = decode(&probs, &d);
        assert_eq!(segs[0].start_frame, 0);
        assert_eq!(segs[0].end_frame, 1);
        assert!(d.entries[segs[0].entry].is_no_chord());
    }

    #[test]
    fn constant_evidence_settles_into_the_chord() {
        let d = dict();
        let probs = favour(&d, "C:maj", 100);
        let segs = decode(&probs, &d);

        assert_eq!(segs.len(), 2, "{segs:?}");
        assert!(d.entries[segs[0].entry].is_no_chord());
        assert_eq!(d.entries[segs[1].entry].name, "C:maj");
        assert_eq!(segs[1].start_frame, 1);
        assert_eq!(segs[1].end_frame, 100);
    }

    #[test]
    fn segments_cover_every_frame_without_overlap() {
        let d = dict();
        let probs = favour(&d, "A:min7", 250);
        let segs = decode(&probs, &d);

        assert_eq!(segs.first().unwrap().start_frame, 0);
        assert_eq!(segs.last().unwrap().end_frame, 250);
        for pair in segs.windows(2) {
            assert_eq!(pair[0].end_frame, pair[1].start_frame);
        }
        for s in &segs {
            assert!(s.end_frame > s.start_frame, "empty segment at {}", s.start_frame);
        }
    }

    #[test]
    fn silence_decodes_to_no_chord() {
        let d = dict();
        let probs = favour(&d, "N", 120);
        let segs = decode(&probs, &d);
        assert_eq!(segs.len(), 1);
        assert!(d.entries[segs[0].entry].is_no_chord());
    }

    #[test]
    fn a_confident_change_is_found_near_the_flip() {
        let d = dict();
        let frames = 200;
        let flip = 100;

        let a = favour(&d, "C:maj", frames);
        let b = favour(&d, "G:maj", frames);

        let mut probs = HeadProbabilities::new(frames);
        for t in 0..frames {
            for head in 0..6 {
                let width = HEAD_WIDTHS[head];
                for k in 0..width {
                    *probs.at_mut(head, t, k) = if t < flip {
                        a.at(head, t, k)
                    } else {
                        b.at(head, t, k)
                    };
                }
            }
        }

        let segs = decode(&probs, &d);
        // Frame 0 is the forced sentinel, so the sequence is N.C. -> C:maj ->
        // G:maj.
        assert_eq!(segs.len(), 3, "expected two changes, got {segs:?}");
        assert!(d.entries[segs[0].entry].is_no_chord());
        assert_eq!(d.entries[segs[1].entry].name, "C:maj");
        assert_eq!(d.entries[segs[2].entry].name, "G:maj");
        // The switch penalty can delay a change, but not by much on this input.
        let boundary = segs[2].start_frame;
        assert!(
            boundary.abs_diff(flip) <= 2,
            "boundary {boundary} vs flip {flip}"
        );
    }

    #[test]
    fn a_single_frame_decodes() {
        let d = dict();
        let probs = favour(&d, "C:maj", 1);
        let segs = decode(&probs, &d);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].start_frame, 0);
        assert_eq!(segs[0].end_frame, 1);
    }

    #[test]
    fn segment_times_follow_the_frame_grid() {
        let d = dict();
        let probs = favour(&d, "C:maj", 10);
        let segs = decode(&probs, &d);
        let last = segs.last().unwrap();

        assert!((last.end_seconds() - 10.0 * 512.0 / 22_050.0).abs() < 1e-12);
        assert_eq!(last.end_frame, 10);
        // The sentinel eats frame 0, so the chord body covers 1..10.
        assert_eq!(last.start_frame, 1);
        assert_eq!(last.frames(), 9);
        assert!((last.start_seconds() - 512.0 / 22_050.0).abs() < 1e-12);
    }
}
