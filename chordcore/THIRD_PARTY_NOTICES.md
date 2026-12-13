# Third-party notices

This workspace replaces a proprietary chord engine. It ships no code, model
weights, string resources or branding from that engine.

## Model and DSP assets

**LV-Chordia** — <https://github.com/openmirlab/lv-chordia>
License: MIT. Used for the ONNX chord model, the `chords.json` dictionary and
the DSP plan tables published at `openmirlab/lv-chordia-onnx` (revision
`30ca3b290eeed981539a6c8a757da18613972b21`).

**librosa** — <https://librosa.org>
License: ISC. The `dsp/plan-*.bin` tables are CQT coefficients generated with
librosa 0.11.0. They are algorithmic DSP output, redistributed as part of the
LV-Chordia release.

## Rust dependencies

| Crate | License | Notes |
| --- | --- | --- |
| `ort` / `ort-sys` | MIT OR Apache-2.0 | ONNX Runtime bindings; runtime loaded dynamically |
| ONNX Runtime | MIT | Loaded from `onnxruntime.dll` / `libonnxruntime.so`, not vendored |
| `symphonia` | MPL-2.0 | Desktop CLI only; not part of the Android app |
| `serde`, `serde_json` | MIT OR Apache-2.0 | |

MPL-2.0 is file-level copyleft: if a desktop build is distributed, the
corresponding `symphonia` sources must be made available. The Android app does
not link it — Kotlin decodes with `MediaExtractor`/`MediaCodec` and passes PCM
to the engine — so this does not affect the mobile binary.

## Deliberately not used

- **soxr** (LGPL): replaced by an own Kaiser half-band decimator and a
  Kaiser-windowed polyphase resampler in `ct-cqt`.
- **The original app's native library and `dnn_models/*.npz`**: not referenced,
  linked or copied by anything in this workspace.
