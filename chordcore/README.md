# chordcore

The chord engine behind the rewritten Chord Tracker app: a Rust workspace that
replaces Yamaha's DNN with [`openmirlab/lv-chordia`](https://github.com/openmirlab/lv-chordia)
(MIT), and replaces the proprietary `libChordTracker.so` with code we own.

Everything here is portable Rust. The Android app calls it through one thin JNI
entry point and never sees the pipeline's internals.

## Pipeline

```text
audio file ──decode──> mono PCM ──resample──> 22 050 Hz mono
                                                │
                        tuning estimate ────────┤  picks 1 of 100 CQT plans
                                                ▼
                        hybrid CQT ─────────────> [frames, 288]
                                                ▼
                        LV-Chordia ONNX ────────> 6 probability heads
                                                ▼
                        Viterbi decode ─────────> timed chord segments
                                                ▼
                        rhythm ─────────────────> meter, tempo, bar grid
```

## Crates

| Crate | Role |
| --- | --- |
| `ct-cqt` | FFT, windows, plan tables, 2:1 decimator, rational resampler, tuning estimator, hybrid CQT |
| `ct-decode` | `chords.json` dictionary and the restricted Viterbi decoder |
| `ct-model` | ONNX Runtime session around `lv_chordia.onnx`, with contract checks |
| `ct-rhythm` | Meter, tempo and bar grid inferred from chord change times |
| `ct-taxonomy` | Maps the model's 25-quality labels onto the app's 34 chord types |
| `ct-guitar` | Guitar voicing search: playable fingerings for any chord, at any capo |
| `ct-arrange` | Transpose, capo, simplify and slash-bass switches on a finished report |
| `ct-engine` | The whole pipeline behind `Engine::analyze_pcm`, plus the JSON report |
| `ct-audio` | File decoding (Symphonia), downmix, silence gate — desktop only |
| `ct-cli` | `ct-cli analyze <file>` driver and the test-song generator |

## Running

```bash
cargo test --release --workspace

# 5-minute synthetic progression, then analyse it
cargo run --release -p ct-cli --example synth -- fixtures/song-300s.wav 300
cargo run --release -p ct-cli -- analyze fixtures/song-300s.wav -o fixtures/song-300s.json

# 3/4 fixture: one chord per 1.5 s bar at 120 BPM
cargo run --release -p ct-cli --example synth -- fixtures/song-3-4.wav 30 1.5

# Display arrangement: transpose down a whole tone, capo 3, easy chords
cargo run --release -p ct-cli -- analyze fixtures/song-300s.wav \
    --transpose -2 --capo 3 --simplify -o fixtures/song-300s-arranged.json

# ONNX session settings: sweep threads, optimisation and memory pattern
cargo run --release -p ct-engine --example session_bench -- fixtures/song-300s.wav --seconds 60

# ... or one config at a time (0 = let ONNX Runtime choose)
cargo run --release -p ct-engine --example session_bench -- fixtures/song-300s.wav --seconds 60 --threads 4

# Operator histogram and weight budget of the model graph
cargo run --release -p ct-model --example graph -- assets/lv_chordia.onnx
```

The desktop build needs the ONNX Runtime shared library. It is loaded
dynamically, so no build-time linking happens:

- `ORT_DYLIB_PATH` if set, otherwise
- `chordcore/runtime/onnxruntime.dll` (or `.so`/`.dylib`).

On Android the runtime ships as `libonnxruntime.so` inside the APK and is
resolved by name.

## Assets

Pinned to Hugging Face revision `30ca3b290eeed981539a6c8a757da18613972b21`
(`openmirlab/lv-chordia-onnx`). Every file is byte-identical to the model card:

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `assets/lv_chordia.onnx` | 9 595 856 | `3ab5f4ca…58bfc0` |
| `assets/chords.json` | 12 441 | `8f5d25b6…b62b0b` |
| `assets/dsp/manifest.json` | 38 851 | `a3b8a5b7…cad9c` |
| `assets/dsp/plan-*.bin` (100) | 3 631 792 total | per-entry, see manifest |

The plan tables are DSP coefficients generated from librosa 0.11.0 (ISC), not
fixture data, which is why porting them is both cheaper and more faithful than
rebuilding the CQT construction.

## Measured performance (M0 gate)

Laptop, `--release`, 300 s mono 44.1 kHz source:

| Stage | Time |
| --- | --- |
| Resample 44.1 → 22.05 kHz | 5 ms |
| Tuning | 704 ms |
| Plan load | 0.5 ms |
| Hybrid CQT | 2 423 ms |
| ONNX inference | 24 626 ms |
| Viterbi decode | 220 ms |
| **Total** | **27 985 ms** (10.7× realtime) |

Gate was "5-minute song under 60 s"; this is comfortably inside it. Inference
is 88 % of the time, so that is where mobile optimisation has to start — see
[Inference tuning (M5)](#inference-tuning-m5).

That table is the gate as it was measured, before the session settings were
tuned. The same file with the shipped M5 settings (four threads) runs in
31 408 ms (9.6×), 28 020 ms of it inference — the machine was busier on the day,
which is the point of the section below: these numbers drift by 15 %.

Functional check on the synthetic I–V–vi–IV progression: 150 segments over
300 s, one per 2 s chord change, in the right order (`C:maj`, `G:maj`,
`A:min/b3`, `F:maj`), boundaries within ~30 ms of the true change.

## Inference tuning (M5)

Inference is about 90 % of the pipeline on both the laptop and the emulator, so
the ONNX session settings are the only lever worth measuring.
`ct-model::SessionConfig` makes them explicit (intra-op threads, graph
optimisation level, memory pattern), and `ct-engine/examples/session_bench.rs`
measures them: the CQT is computed once and shared, so only inference time
moves.

Laptop (Ryzen 5 1600: 6 cores / 12 threads), 60 s slice of `song-300s.wav`,
best of four runs, each row measured after a throwaway session has warmed the
process:

| Session config | Best | × realtime |
| --- | --- | --- |
| 1 thread | 8 562 ms | 7.0× |
| 2 threads | 5 842 ms | 10.3× |
| **4 threads — shipped** | **4 948 ms** | **12.1×** |
| 6 threads (physical cores) | 4 767 ms | 12.6× |
| ONNX Runtime's own thread count | 4 728 ms | 12.7× |
| 8 threads | 5 188 ms | 11.6× |
| 12 threads (logical cores) | 5 696 ms | 10.5× |
| 4 threads, no graph optimisation | 5 451 ms | 11.0× |
| 4 threads, no memory pattern | 6 021 ms | 10.0× |

A second pass on the same machine ran 10–15 % slower in every row — clock state,
not a config effect — and inside it four threads, six threads and ONNX Runtime's
own count were within 6 % of each other (5 780 / 5 823 / 5 745 ms). So the
desktop can rank the *shape* of the curve but not the top three, and only
within-pass comparisons are worth reading.

The device can, because the gap that matters repeated in every sweep.
`Medium_Phone_API_37.0` (x86_64, 6 vCPU, 2 GB), same fixture cut to 30 s, best
of three per config, best observed over repeated sweeps:

| Session config | Best observed | × realtime |
| --- | --- | --- |
| 1 thread | 4 812 ms | 6.2× |
| 2 threads | 3 035 ms | 9.9× |
| **4 threads — shipped** | **2 338 ms** | **12.8×** |
| 6 threads (physical cores) | 2 299 ms | 13.0× |
| 8 threads | 2 296 ms | 13.1× |
| 12 threads (logical cores) | 2 324 ms | 12.9× |
| ONNX Runtime's own thread count | 2 556 ms | 11.7× |
| 4 threads, no graph optimisation | 2 289 ms | 13.1× |
| 4 threads, no memory pattern | 2 404 ms | 12.5× |

Every explicit count from four up lands within 3 % of the others — 2 289–2 338 ms
— while ONNX Runtime's own choice is 2 556 ms: 9 % behind four threads, and
behind every explicit row. That is the only difference the emulator resolves,
and it held in every sweep: **setting the thread count at all is worth about
9 % on Android**, and where on the plateau it lands does not matter. A single
sweep can be 20 % slower in any row, so a range per config would only describe
the machine's mood; the minima are the comparable numbers.

The config measured first in a sweep also pays a one-off warm-up — an ONNX
Runtime row that ran first read 2 835 ms — which is why the benchmark now warms
the process with a throwaway session.

The thread count changes only the clock. Analysing `song-300s.wav` with
`--intra-threads 1` and with `--intra-threads 4` gives byte-identical reports
apart from `diagnostics.timings`, and both still match the committed
`fixtures/song-300s.json`.

Three findings:

- **Threads stop paying at four.** The graph is 50 `Conv` (parallel over frames,
  which is why 1 → 4 threads is a 1.7× win) followed by five `LSTM` layers that
  are sequential over time and cannot use a second core. Four, six, eight and
  twelve threads are within 3 % of each other; one and two are 2× and 1.3×
  behind. Nothing past four buys anything, which is why the default does not
  chase the core count.
- **Graph optimisation makes no measurable difference.** It ranged from 10 %
  behind to 4 % ahead of the same config unoptimised, with no consistent sign
  across machines and passes. It costs only session creation time, so it stays
  on.
- **Memory pattern is at best neutral.** Level with the same config without it
  on the emulator, and 1–20 % behind on the desktop passes — never ahead. It is
  ONNX Runtime's default, and nothing here justifies moving it either way.

The shipped default is therefore four intra-op threads, with full graph
optimisation and the memory pattern on. The desktop cannot separate four, six
and ONNX Runtime's own count, so the choice rests on the two things that are
clear: the emulator says an explicit count beats letting ONNX Runtime size the
pool by about 9 %, and the curve says four is the smallest count that reaches
the plateau (1 → 4 is a 1.7× win, 4 → 12 adds nothing, because the `LSTM` stack
is sequential). Four also keeps the worker count off the little cores of a
big.LITTLE phone, which is where the eighth and ninth threads would land.

Four is still a guess about the device, so `builder()` clamps it to
`std::thread::available_parallelism()`: a two-core phone gets two threads, and a
16-core tablet still gets four. `SessionConfig` keeps the fields explicit so the
choice is recorded and re-measurable; `--intra-threads <n>` on `ct-cli` and
`--threads <n>` on the benchmark override it for A/B runs (`0` means "let ONNX
Runtime choose", the control arm).

One warning for anyone re-running the desktop numbers: the sweep needs the
machine to itself. With the Android emulator running its six vCPUs in the
background, the same configs came out 10–15 % slower and the ranking changed.

The same fixture re-analysed inside the app (30 s, new default) took 6 179 ms of
inference and 6 973 ms for the whole native pipeline, with the chart unchanged;
the 4:04 fixture took 50 280 / 55 698 ms. App-level timings sit ~2.5× above the
shell numbers and move by ±15 % between runs, so only the shell bench is used
for comparisons.

Two levers were considered and rejected:

- **int8 quantisation.** ORT's dynamic quantiser covers `MatMul`/`Gemm`, not the
  five `LSTM` layers, and static int8 needs calibration data plus a Python
  toolchain that is not installed here. The `Conv` half, the part that does
  scale, already scales with threads.
- **NNAPI / XNNPACK execution providers.** The Android runtime exports NNAPI,
  but NNAPI is deprecated on current Android releases, has no drivers on the
  emulator, and does not accelerate an LSTM stack. Any execution provider would
  also change the numerics, so the M1–M3 gates would have to be re-established
  against a different backend.

What is left is structural: 12 920 frames through five sequential LSTM layers is
about 90 % of the time, and no session option changes that.

## Rhythm (M1 gate)

`ct-rhythm` turns the change times into a bar grid. It does not look at the
audio: the decoder's only rhythmic signal is *when* a chord starts.

1. Search every beat period in 300..1200 ms, and both meters, on a 4 ms grid.
2. Score each hypothesis as
   `strong × tempo_prior × chord_prior × meter_bonus`:
   - `strong`: circular concentration of the changes at the bar period, with
     the half-bar at 0.9 weight in 4/4 (a change on beat 3 is common, one on
     beat 1 of 3/4 is not);
   - `tempo_prior`: log-normal around 110 BPM, σ 0.30;
   - `chord_prior`: chords start on bar lines or half-bars, so a length that
     is a whole number of bars is favoured over e.g. 1.5 bars;
   - `meter_bonus`: ×1.12 for 4/4, the documented default.
3. Refit the period by least squares on the change times. The 1 ms search
   grid alone would drift half a second over five minutes; the regression
   removes that bias. It is clamped to ±5 % of the searched period.
4. Anchor the phase on the first change when it sits within 20 % of a bar.
5. Notate: a change within 20 % of a beat of a beat line is moved onto it, so
   a 30 ms decoder jitter does not split a bar into two chords.
6. Bars tile `0..duration`; a remainder under a quarter bar is absorbed by the
   last bar instead of becoming a sliver.

Measured on the fixtures (tempo gate is ±2 %):

| Fixture | Meter | Tempo | Error | Bars | Fit (beat / bar) |
| --- | --- | --- | --- | --- | --- |
| `song-300s.wav` (2 s chords) | 4/4 | 120.001 | 0.0007 % | 150 | 0.96 / 1.00 |
| `song-halfbar.wav` (1 s chords) | 4/4 | 120.065 | 0.05 % | 15 | 0.93 / 1.00 |
| `song-3-4.wav` (1.5 s chords) | 3/4 | 120.079 | 0.07 % | 20 | 1.00 / 1.00 |

The rhythm stage costs about 4 ms on a five-minute song.

## Chord types (M2)

The model emits 25 qualities per root; the app shows the 34 types the original
Chord Tracker used. They do not line up one-to-one, so `ct-taxonomy` maps by
pitch content rather than by name: each dictionary entry becomes the app type
whose pitch-class set is closest by symmetric difference.

| Dictionary label | App type | How |
| --- | --- | --- |
| `C:maj`, `C:min`, `C:7`, `C:maj7`, `C:min7`, `C:dim`, `C:dim7`, `C:aug` | same | exact |
| `C:hdim7` | `min7b5` | exact (same pitches, different name) |
| `C:sus2` | `1+2+5` | exact (the app has no `sus2`) |
| `C:9` | `7/9` | exact (the app has no bare `9`) |
| `C:11` | `7/9` | nearest — drops the 11th, one tone away |
| `C:13` | `7/13` | nearest — two tones, but keeps the 13th |

Two types can be equally close; `ChordType::ALL` is ordered by preference and
the first minimum wins. That is the whole rule: `13` is two tones from `7/13`,
`7/9` and `6/9`, and a musician writes `7/13`.

`typeSource` in the JSON says which case applied (`exact`, `nearest`,
`no-chord`), so a chord chart can be audited against the raw label.

The output is the schema-v2 report from `Analysis::report()`: `version`,
`audio`, `rhythm` (meter, tempo, bars), `segments` (`startSec`, `endSec`,
`root`, `type`, `bass`, `rawLabel`, `typeSource`), `diagrams` and optional
`diagnostics`. `ct-engine/tests/schema.rs` validates a real report against
`docs/chord-detection/schemas/analysis-result.schema.json`.

## Guitar diagrams and arrangement (M3)

Analysing a song is expensive and its result does not change while the player
moves the transpose and capo controls, so the pipeline is split in two:

```text
analyze(path) -> report          ct-engine, ~28 s for five minutes, cached per song
arrange(report, options) -> report   ct-arrange, microseconds, every control move
```

### Voicing search

`ct-guitar` does not ship a table of chord shapes. A table would be another
dataset to license and would only cover the common chords, so the shapes are
searched on standard tuning (E A D G B E, frets 0..15):

- one fret position or a mute per string, covering exactly the chord's pitch
  classes, with the requested bass on the lowest sounding string;
- no muted string between two sounding ones (unplayable without a spare
  finger), at most four fingers, a barre counting as one;
- open strings only in open position (max fret 4): a fretted note at fret 10
  over a ringing open string is not a chord;
- stretch between the lowest and highest pressed fret ≤ 4;
- ranked by a playability cost: inner mute ≫ mute > fingers > position > span,
  with open strings as a bonus.

Frets in a `voicing` are **relative to the capo**. A capo 3 C major is drawn as
the A shape at the nut, and the caller adds the capo when it labels the neck.

Checked against the shapes players know: C `x32010`, G `320003`, Am `x02210`,
D `xx0232`, E `022100`, F barre `133211`, B7 `x21202`, and C/E `x32210`. Every
one of the app's 34 types has at least one shape for every root, and every
returned shape is verified to sound exactly the chord.

`report()` emits one diagram per *distinct* chord, in order of first appearance,
with three shapes each. A four-chord song carries four diagrams, not 150.

### Transpose, capo, simplify

| Control | Range | Effect |
| --- | --- | --- |
| Transpose | −7..0 | `root' = (root + t) mod 12`; the type does not change |
| Capo | 0..7 | Chord names unchanged; only the fingering is redrawn |
| Simplify | on/off | Every type collapses to `Maj` or `min` |
| On-bass | on/off | Keeps or drops slash basses |

Transpose 0 must be a no-op, and it is checked two ways: `ct-arrange` compares
the serialised report against the original, and the CLI gate hashes the JSON of
`analyze` against `analyze --transpose 0 --capo 0`. The only difference is
`diagnostics.timings`, which records measured wall time and is not part of the
chart.

The raw label and `typeSource` are the audit trail for the audio as analysed;
they do not follow the transpose or the simplification.

## Android build (M4)

The app module lives in `../chromachord` (Kotlin + Compose). Only `ct-jni` crosses the
FFI boundary; it exposes four functions, all of which return or take JSON or raw
PCM:

```text
init(assetDir) -> version string, loading the model and plan tables
analyzePcm16(shorts, count, sampleRate, channels) -> JSON report
arrangeReport(json, transpose, capo, simplify, onBass) -> JSON report
version() -> int
```

`analyzePcm16` takes **interleaved 16-bit PCM** and does the downmix and
resampling itself, so the Kotlin side only has to run `MediaExtractor` +
`MediaCodec` (`chromachord/.../audio/PcmDecoder.kt`).

Build the native libraries with `cargo-ndk` (4.1.2), from `chordcore/`:

```powershell
$env:ANDROID_NDK_HOME = "$env:LOCALAPPDATA\Android\Sdk\ndk\28.2.13676358"
cargo ndk -t arm64-v8a -t x86_64 -o ..\chromachord\src\main\jniLibs build --release -p ct-jni
```

Then `./gradlew :chromachord:assembleDebug` from the repo root (needs
`JAVA_HOME` at JDK 21; it is also pinned in `gradle.properties`). App-side
details — ABIs, signing, assets, tests — are in [`../chromachord/README.md`](../chromachord/README.md).

Two things in the app module are load-bearing:

- **`android:extractNativeLibs="true"`** in `AndroidManifest.xml`. `ort` is
  built with `load-dynamic` and resolves `libonnxruntime.so` by bare name, which
  only works when the file is extracted to the native library directory rather
  than left inside the APK.
- **`libonnxruntime.so` is checked into `jniLibs/`**, taken from the
  `onnxruntime-android` 1.32.0 AAR (arm64 36 MB, x86_64 45 MB). The debug APK is
  about 73 MB as a result: the native libraries are stored compressed and
  unpacked at install, which `extractNativeLibs` requires anyway. The release
  APK drops x86_64, runs R8 over the dex (21 MB → 1.8 MB) and comes out at
  about 26 MB.

Measured on the `Medium_Phone_API_37.0` emulator (x86_64, 6 vCPU, 2 GB RAM). The
`diagnostics.timings` the engine reports for the native pipeline alone:

| Audio | Native analysis | Share of realtime |
| --- | --- | --- |
| 30 s fixture | 6.2–7.6 s | 3.9–4.8× |
| 4:04 fixture | 53–67 s | 3.6–4.6× |

The ranges are run-to-run spread on one emulator, not a configuration effect —
with one exception. Letting ONNX Runtime size the thread pool instead of setting
it explicitly costs about 9 % there, which is the one session setting the device
does resolve (see [Inference tuning](#inference-tuning-m5)). Wall clock for the
4:04 file was 20–30 s above the native time, the rest being `MediaCodec`
decoding and the JSON round trip. Inference is about 90 % of the native time, so
the mobile work is the ONNX session, not the DSP. A physical ARM device is
expected to be faster; that measurement is still outstanding.

## Design notes worth knowing

- **No soxr.** The reference uses soxr (LGPL). The early-downsampling chain here
  uses an own MIT Kaiser half-band 2:1 decimator with the same √2 gain, so the
  gate is *chord-interval parity*, not float parity.
- **`Math.fround` matters.** The reference rounds through `float32` at every
  accumulation step of the sparse matmul, in the tuning residual binning and in
  the Viterbi score. `fround()` helpers reproduce that, because the tuning
  histogram sits on 0.01-wide edges and a dropped rounding step changes which
  plan gets selected.
- **The decoder is not an HMM.** `decoder.js` is a restricted Viterbi: flat −30
  log switch penalty, 301 states, no transition matrix, no phase weights. It
  seeds only state 0, so frame 0 is always the no-chord sentinel. `ct-engine`
  drops a leading one-frame `N` and pulls the next chord back to zero so the
  timeline stays contiguous.
- **Dictionary layout.** 301 entries = 1 sentinel + 25 qualities × 12 roots.
  `triad = 1 + 12*quality + root` (0 = no chord); bass is `index + 1` with
  `-1` meaning none; heads 2..5 are component flags with `-1` absent. There are
  17 distinct `(quality, 7th, 9th, 11th, 13th)` shapes, not 16.
- **Tuning bins are 1/36 of an octave**, i.e. a third of a semitone, so a
  histogram value of 0.03 is about 1.7 cents.
- **The rhythm layer is a heuristic, not beat tracking.** There is no onset
  envelope or DP beat tracker, because the decoder discards everything except
  chord boundaries. Chord changes alone cannot separate 4/4 at 160 BPM from
  3/4 at 120 BPM — both change every 1.5 s — so the tempo prior decides, and
  thin evidence defaults to 4/4 at 120 BPM.
- **One snapping rule, two consumers.** The decoder's change times carry 20..80
  ms of jitter. `ct-rhythm::snap_time` pulls a change onto the nearest beat line
  when it is within 0.2 beat, and both the bar builder and the engine's
  `notate_segments` call it. Without that, `segments` would keep the raw times
  while `bars` held the snapped ones, and the app — which intersects the two to
  draw the chart — would show a two-millisecond fragment of the next chord at
  the end of every bar. That is what a bar with two chords looked like with
  four.
- **Bar lines are `grid_start + (slot * beats) * beat_seconds`, not
  `slot * bar_seconds`.** With `beat = bar / 4` the two products differ in the
  last bit, which is enough for `bar.end` to fall one ulp short of the change
  that starts on it, and for a zero-length chord to appear in the next bar.
  Computing both from the same expression makes the joins bit-identical.

## Licensing

See `THIRD_PARTY_NOTICES.md`. No Yamaha code, weights, strings or branding are
used or shipped.
