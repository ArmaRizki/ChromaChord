//! Chord dictionary and sequence decoder for the LV-Chordia frontend.
//!
//! The model emits six independent probability heads per frame. A chord in the
//! dictionary is a 6-tuple of head indices, so decoding is a search over which
//! dictionary entry explains each frame best.
//!
//! The reference decoder (`decoder.js`) is a restricted Viterbi: staying in the
//! current chord is free, switching to *any* other chord costs a flat 30 in log
//! space. That is why chord changes cluster on strong beats without any beat
//! information being present — but it also means this stage has no opinion about
//! bars or meter, and neither does the rest of the pipeline any more.
//!
//! Structure of the dictionary, recovered from `chords.json`:
//!
//! * head 0 (`triad`, 73 classes): `1 + 12 * quality + root`, with `0` reserved
//!   for "no chord",
//! * head 1 (`bass`, 13 classes): pitch class `0..11` plus a `-1` sentinel,
//!   read as `index + 1`,
//! * heads 2..5 (`seventh`, `ninth`, `eleventh`, `thirteenth`): component flags,
//!   `-1` meaning "absent".

pub mod dict;
pub mod viterbi;

pub use dict::{ChordEntry, Dictionary, DictError};
pub use viterbi::{
    decode, decode_with, DecoderConfig, HeadProbabilities, ObservationScale, RawSegment, StartMode,
    HEAD_NAMES, HEAD_WIDTHS, SWITCH_PENALTY,
};

/// Seconds between frames in the canonical grid.
pub const FRAME_SECONDS: f64 = 512.0 / 22_050.0;
