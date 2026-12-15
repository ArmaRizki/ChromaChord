//! Frame-wise probability container and the Viterbi sequence decoder.
//!
//! The decoder is a port of `decodeRaw` from the reference `decoder.js`,
//! including its float32 rounding and its restricted transition rule, with the
//! knobs that were measured to matter exposed as [`DecoderConfig`]. The default
//! config reproduces the reference exactly, so a build that changes nothing
//! behaves as it always did.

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

/// Whether the first frame may be any chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMode {
    /// Seed only the no-chord sentinel, as `decodeRaw` does. Every song then
    /// starts with a one-frame "N" that the caller has to clean up.
    Sentinelled,
    /// Let every entry start, scored by the first frame's evidence. This is the
    /// only moment in the sequence where "already playing a chord" must not be
    /// paid for.
    Free,
}

/// How the observation score combines the six heads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservationScale {
    /// Sum of `log(p)` over the heads an entry uses, as `decodeRaw` does.
    /// Entries with more components (7ths, extensions) therefore score below
    /// simple twins, because every extra term is negative.
    Sum,
    /// `Sum / components`: the geometric mean. Removes that structural bias at
    /// the cost of needing a larger switch penalty.
    Mean,
}

/// How the sequence decoder starts, scores and smooths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecoderConfig {
    pub start: StartMode,
    /// Log cost of changing chord between two frames.
    pub switch_penalty: f32,
    /// How the observation score combines the heads.
    pub observation: ObservationScale,
    /// Segments shorter than this many frames are merged into a neighbour.
    /// Zero keeps every segment the Viterbi path produced.
    pub min_segment_frames: usize,
    /// Multiplier per head, in `HEAD_NAMES` order.
    pub head_weights: [f32; 6],
}

impl DecoderConfig {
    /// The reference behaviour: sentinel start, summed heads, flat 30 penalty,
    /// no smoothing. Byte-identical to `decodeRaw`.
    pub const LEGACY: DecoderConfig = DecoderConfig {
        start: StartMode::Sentinelled,
        switch_penalty: SWITCH_PENALTY,
        observation: ObservationScale::Sum,
        min_segment_frames: 0,
        head_weights: [1.0; 6],
    };

    /// True when every knob is at its reference value.
    pub fn is_legacy(&self) -> bool {
        *self == DecoderConfig::LEGACY
    }
}

impl Default for DecoderConfig {
    fn default() -> Self {
        DecoderConfig::LEGACY
    }
}

/// Observation log-score of `entry` at frame `t`.
///
/// Each present component contributes `w * log(p)`. Absent components (`-1`)
/// are skipped, and the bass head is offset by one because index 0 means "no
/// bass".
fn observation(
    probs: &HeadProbabilities,
    entry: &[i32; 6],
    t: usize,
    config: &DecoderConfig,
) -> f32 {
    let weight = config.head_weights[0];
    let mut v = fround((weight as f64) * (probs.at(0, t, entry[0] as usize) as f64).ln());
    let mut components = 1.0f64;
    let mut sum = v as f64;

    if entry[1] >= -1 {
        let k = (entry[1] + 1) as usize;
        let term = fround((config.head_weights[1] as f64) * (probs.at(1, t, k) as f64).ln());
        v = fround(v as f64 + term as f64);
        sum += term as f64;
        components += 1.0;
    }
    for head in 2..6 {
        if entry[head] >= 0 {
            let k = entry[head] as usize;
            let term = fround((config.head_weights[head] as f64) * (probs.at(head, t, k) as f64).ln());
            v = fround(v as f64 + term as f64);
            sum += term as f64;
            components += 1.0;
        }
    }

    match config.observation {
        ObservationScale::Sum => v,
        ObservationScale::Mean => fround(sum / components),
    }
}

/// Decode a chord sequence with the reference settings.
///
/// Returns contiguous, non-overlapping segments covering every frame.
pub fn decode(probs: &HeadProbabilities, dict: &Dictionary) -> Vec<RawSegment> {
    decode_with(probs, dict, &DecoderConfig::LEGACY)
}

/// Decode a chord sequence.
///
/// Returns contiguous, non-overlapping segments covering every frame.
pub fn decode_with(
    probs: &HeadProbabilities,
    dict: &Dictionary,
    config: &DecoderConfig,
) -> Vec<RawSegment> {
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
        *slot = match config.start {
            StartMode::Sentinelled if c != 0 => f32::NEG_INFINITY,
            _ => observation(probs, &dict.entries[valid[c]].indices, 0, config),
        };
    }

    for t in 1..n {
        // A switch always costs the same, whatever it switches to, so the best
        // state to switch *from* is the best state overall. That is why the
        // reference can keep this loop restricted and still be exact.
        let change = fround(prev[best] as f64 - config.switch_penalty as f64);
        let mut next_best = 0usize;

        for c in 0..nc {
            let same = prev[c];
            let base = if same > change { same } else { change };
            let score = observation(probs, &dict.entries[valid[c]].indices, t, config);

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

    if config.min_segment_frames > 1 {
        merge_short(&mut segments, probs, dict, config);
    }

    segments
}

/// Absorb segments shorter than `config.min_segment_frames` into the neighbour
/// that explains their frames better.
///
/// A chart that flickers between two candidates for a handful of frames is
/// wrong in a way frame accuracy barely sees but a reader notices immediately.
/// The merge is iterative because absorbing one short segment can leave another
/// one short, and it is deterministic: ties go to the earlier neighbour, then a
/// single remaining segment is left alone.
fn merge_short(
    segments: &mut Vec<RawSegment>,
    probs: &HeadProbabilities,
    dict: &Dictionary,
    config: &DecoderConfig,
) {
    let min = config.min_segment_frames;
    loop {
        if segments.len() < 2 {
            return;
        }
        let Some(index) = segments.iter().position(|s| s.frames() < min) else {
            return;
        };
        let segment = segments[index];

        let before = index.checked_sub(1).map(|i| segments[i].entry);
        let after = segments.get(index + 1).map(|s| s.entry);

        // Score both neighbours on exactly the frames in dispute.
        let affinity = |entry: usize| -> f32 {
            let mut total = 0.0f64;
            for t in segment.start_frame..segment.end_frame {
                total += observation(probs, &dict.entries[entry].indices, t, config) as f64;
            }
            total as f32
        };

        let keep = match (before, after) {
            (Some(b), Some(a)) => {
                if affinity(a) > affinity(b) {
                    a
                } else {
                    b
                }
            }
            (Some(b), None) => b,
            (None, Some(a)) => a,
            (None, None) => return,
        };

        // Extend the chosen neighbour across the short segment. Because the
        // segments are contiguous, that means dropping the short one and
        // widening the neighbour's edge towards it.
        let target = if before == Some(keep) { index - 1 } else { index + 1 };
        if target < index {
            segments[target].end_frame = segment.end_frame;
        } else {
            segments[target].start_frame = segment.start_frame;
        }
        segments.remove(index);

        // Absorbing can leave two neighbours holding the same entry.
        let mut merged: Vec<RawSegment> = Vec::with_capacity(segments.len());
        for segment in segments.drain(..) {
            match merged.last_mut() {
                Some(last) if last.entry == segment.entry => last.end_frame = segment.end_frame,
                _ => merged.push(segment),
            }
        }
        *segments = merged;
    }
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

    /// The reference decoder, kept verbatim so "legacy" has something to be
    /// equal to.
    fn decode_raw_reference(probs: &HeadProbabilities, dict: &Dictionary) -> Vec<(usize, usize, usize)> {
        let valid: Vec<usize> = dict
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.indices
                    .iter()
                    .zip(HEAD_WIDTHS.iter())
                    .all(|(v, w)| *v >= -1 && *v < *w as i32)
            })
            .map(|(i, _)| i)
            .collect();
        let n = probs.frames;
        let nc = valid.len();
        let obs = |t: usize, c: usize| -> f32 {
            let a = dict.entries[valid[c]].indices;
            let mut v = fround((probs.at(0, t, a[0] as usize) as f64).ln());
            if a[1] >= -1 {
                v = fround(v as f64 + fround((probs.at(1, t, (a[1] + 1) as usize) as f64).ln()) as f64);
            }
            for j in 2..6 {
                if a[j] >= 0 {
                    v = fround(v as f64 + fround((probs.at(j, t, a[j] as usize) as f64).ln()) as f64);
                }
            }
            v
        };

        let mut back = vec![0i32; n * nc];
        let mut prev = vec![0f32; nc];
        let mut curr = vec![0f32; nc];
        let mut best = 0usize;
        for c in 0..nc {
            prev[c] = if c == 0 { obs(0, c) } else { f32::NEG_INFINITY };
        }
        for t in 1..n {
            let change = fround(prev[best] as f64 - 30.0f64);
            let mut next_best = 0usize;
            for c in 0..nc {
                let same = prev[c];
                curr[c] = fround((if same > change { same } else { change }) as f64 + obs(t, c) as f64);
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
        let mut out = Vec::new();
        let mut start = 0usize;
        for t in 0..n {
            if t + 1 == n || labels[t + 1] != labels[t] {
                out.push((start, t + 1, valid[labels[t] as usize]));
                start = t + 1;
            }
        }
        out
    }

    /// Deterministic pseudo-random probabilities: a tiny xorshift keeps this
    /// test free of a dependency and reproducible.
    fn noisy(dict: &Dictionary, frames: usize, seed: u64) -> HeadProbabilities {
        let mut state = seed | 1;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % 1_000_003) as f32 / 1_000_003.0
        };
        let mut probs = HeadProbabilities::new(frames);
        for t in 0..frames {
            for head in 0..6 {
                let width = HEAD_WIDTHS[head];
                let mut row: Vec<f32> = (0..width).map(|_| next().powi(2) + 1e-4).collect();
                let sum: f32 = row.iter().sum();
                for value in row.iter_mut() {
                    *value /= sum;
                }
                for k in 0..width {
                    *probs.at_mut(head, t, k) = row[k];
                }
            }
        }
        let _ = dict;
        probs
    }

    #[test]
    fn legacy_config_reproduces_the_reference_decoder() {
        let d = dict();
        let cases = [
            ("C:maj", 60usize, 7u64),
            ("A:min7", 120, 11),
            ("N", 40, 3),
        ];
        for (name, frames, seed) in cases {
            let probs = favour(&d, name, frames);
            let got: Vec<(usize, usize, usize)> = decode_with(&probs, &d, &DecoderConfig::LEGACY)
                .into_iter()
                .map(|s| (s.start_frame, s.end_frame, s.entry))
                .collect();
            assert_eq!(got, decode_raw_reference(&probs, &d), "favoured {name}");

            let probs = noisy(&d, frames, seed);
            let got: Vec<(usize, usize, usize)> = decode_with(&probs, &d, &DecoderConfig::LEGACY)
                .into_iter()
                .map(|s| (s.start_frame, s.end_frame, s.entry))
                .collect();
            assert_eq!(got, decode_raw_reference(&probs, &d), "noise seed {seed}");
        }
    }

    #[test]
    fn a_free_start_does_not_need_the_sentinel() {
        let d = dict();
        let probs = favour(&d, "C:maj", 40);
        let config = DecoderConfig {
            start: StartMode::Free,
            ..DecoderConfig::LEGACY
        };
        let segs = decode_with(&probs, &d, &config);

        assert_eq!(segs.len(), 1, "{segs:?}");
        assert_eq!(d.entries[segs[0].entry].name, "C:maj");
        assert_eq!(segs[0].start_frame, 0);
        assert_eq!(segs[0].end_frame, 40);
    }

    #[test]
    fn a_free_start_still_finds_silence() {
        let d = dict();
        let probs = favour(&d, "N", 40);
        let config = DecoderConfig {
            start: StartMode::Free,
            ..DecoderConfig::LEGACY
        };
        let segs = decode_with(&probs, &d, &config);
        assert_eq!(segs.len(), 1);
        assert!(d.entries[segs[0].entry].is_no_chord());
    }

    #[test]
    fn the_mean_scale_removes_the_component_count_bias() {
        let d = dict();
        // C:maj7 and C:maj are equally likely per head, but the seventh entry
        // has one more component to pay for.
        let seven = favour(&d, "C:maj7", 20);
        let legacy = decode(&seven, &d);
        let mean = decode_with(
            &seven,
            &d,
            &DecoderConfig {
                observation: ObservationScale::Mean,
                switch_penalty: 4.0,
                start: StartMode::Free,
                ..DecoderConfig::LEGACY
            },
        );
        assert_eq!(d.entries[legacy.last().unwrap().entry].name, "C:maj7");
        assert_eq!(
            d.entries[mean[0].entry].name,
            "C:maj7",
            "mean scale must still name the seventh"
        );
    }

    #[test]
    fn short_segments_are_merged_into_the_better_neighbour() {
        let d = dict();
        let frames = 200;
        let a = favour(&d, "C:maj", frames);
        let b = favour(&d, "G:maj", frames);
        let flicker = favour(&d, "D:min", frames);

        let mut probs = HeadProbabilities::new(frames);
        for t in 0..frames {
            for head in 0..6 {
                let width = HEAD_WIDTHS[head];
                for k in 0..width {
                    let source = if (100..104).contains(&t) {
                        flicker.at(head, t, k)
                    } else if t < 100 {
                        a.at(head, t, k)
                    } else {
                        b.at(head, t, k)
                    };
                    *probs.at_mut(head, t, k) = source;
                }
            }
        }

        let raw = decode_with(
            &probs,
            &d,
            &DecoderConfig {
                start: StartMode::Free,
                ..DecoderConfig::LEGACY
            },
        );
        assert!(
            raw.iter().any(|s| d.entries[s.entry].name == "D:min"),
            "the flicker should reach the raw path: {raw:?}"
        );

        let merged = decode_with(
            &probs,
            &d,
            &DecoderConfig {
                start: StartMode::Free,
                min_segment_frames: 8,
                ..DecoderConfig::LEGACY
            },
        );
        assert!(
            merged.iter().all(|s| d.entries[s.entry].name != "D:min"),
            "the flicker should be absorbed: {merged:?}"
        );
        // Coverage is still complete and contiguous.
        assert_eq!(merged.first().unwrap().start_frame, 0);
        assert_eq!(merged.last().unwrap().end_frame, frames);
        for pair in merged.windows(2) {
            assert_eq!(pair[0].end_frame, pair[1].start_frame);
        }
    }

    #[test]
    fn merging_leaves_a_single_segment_alone() {
        let d = dict();
        let probs = favour(&d, "C:maj", 3);
        let segs = decode_with(
            &probs,
            &d,
            &DecoderConfig {
                start: StartMode::Free,
                min_segment_frames: 50,
                ..DecoderConfig::LEGACY
            },
        );
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].end_frame, 3);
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
