# ChromaChord

Chord charts from audio, fully on-device. This repo has two main parts:

| Path | Contents |
| --- | --- |
| `chromachord/` | Android app: Kotlin + Jetpack Compose, package `id.chromachord` |
| `chordcore/` | chord engine: Rust workspace (CQT, ONNX, Viterbi, guitar voicing) |
| `docs/chord-detection/` | engine SPEC and design notes |

The chord engine is [`openmirlab/lv-chordia`](https://github.com/openmirlab/lv-chordia)
(MIT) together with librosa's DSP tables (ISC), running on top of ONNX Runtime
(MIT). All engine assets are taken as-is from that open release, and no weights
or code from other sources are shipped with it.

## Name and icon

The app is called **ChromaChord**, package `id.chromachord`. The previous name
and package (`Akord`, `id.akord`) are no longer used: because the package
changed, Android treats it as a different app, so the old version has to be
uninstalled manually.

The launcher icon is the wordmark from `ChromaChordLogo.jpg`, rasterised into
all five `mipmap-*` densities as an adaptive icon. The source and rebuild steps
are in [`chromachord/design/`](chromachord/design/).

## App features

Included, as needed:

- chord analysis from a user-picked audio file (SAF), with no upload, and a
  determinate progress bar with real pipeline stages
- large chord card + chord list with start times and durations, playhead during
  playback, and a short synthesized chord preview from the play button on the
  card or any chord row
- range loop across chords and playback speed from the menu, or custom speed 0.25×–2×, without changing pitch
- guitar chord diagrams (voicings searched at runtime, not bundled)
- transpose −6..+6 which also shifts audio pitch, capo 0..7 which shifts chord names, chord simplification, on-bass chords
- library of songs previously analyzed
- chromatic microphone tuner: nearest note, frequency, cents gauge, real dBFS
  input meter, in-tune indicator, and a configurable A4 reference (400–480 Hz,
  default 440 Hz); microphone audio is processed in memory and never recorded or
  uploaded

Bar, tempo, and beat detection is **not** included, deliberately: the only
rhythmic signal the engine has is when chords change, and from that, 4/4 time
cannot be distinguished from 3/4. The UI now shows only chord cards and the
raw chord-segment list. The reasoning is in
[`chordcore/README.md`](chordcore/README.md#why-there-is-no-beat-grid).

There is one deliberate limitation: song duration is capped by device RAM
(≈3.5 minutes on a 2 GB phone, ≈14 minutes on 8 GB), because inference loads
the whole song at once. The app refuses files that are too long with a message
stating the limit, instead of being killed by the system. Details and numbers
are in [`chromachord/README.md`](chromachord/README.md#duration-limits).

Not included, and deliberately removed: instrument connections
(BLE/USB/network MIDI), PDF export, recording, keyboard diagrams, demo songs,
MediaStore browser (Playlists/Artists/Albums/Genres).

## Build

Native libraries first, then Gradle. From `chordcore/`:

```powershell
$env:ANDROID_NDK_HOME = "$env:LOCALAPPDATA\Android\Sdk\ndk\28.2.13676358"
cargo ndk -t arm64-v8a -t x86_64 -o ..\chromachord\src\main\jniLibs build --release -p ct-jni
```

From the repo root:

```powershell
.\gradlew.bat :chromachord:assembleDebug
```

Requires JDK 21 (pinned in `gradle.properties`), Android SDK 36, and NDK
28.2.13676358. ABI details, release signing, and model assets are in
[`chromachord/README.md`](chromachord/README.md); engine pipeline,
measurements, and design decisions are in [`chordcore/README.md`](chordcore/README.md).

## Installable artifacts

`dist/` holds the latest build outputs (not committed):

| File | Size | For |
| --- | --- | --- |
| `ChromaChord-1.3.0-release.apk` | 26.5 MB | sideload on phone (arm64), signed |
| `ChromaChord-1.3.0-release.aab` | 27.3 MB | upload to Play Store |
| `mapping-1.3.0/mapping.txt` | 26.5 MB | deobfuscation for release crash reports |

Release builds are signed with `chromachord-upload.jks` at the repo root. That
key must be backed up; see the signing section in
[`chromachord/README.md`](chromachord/README.md#signing-releases).

## Play Store material

[`chromachord/store/`](chromachord/store/) holds everything Play Console asks
for:

| File | Contents |
| --- | --- |
| `play-icon-512.png` | 512 × 512 store icon |
| `play-feature-graphic-1024x500.png` | 1024 × 500 feature graphic |
| `screenshots/*.png` | 5 phone screenshots at 1200 × 2400 |
| `privacy-policy.md` | privacy policy (needs hosting) |
| `data-safety.md` | Data safety + App content answers |

The release APK has no `INTERNET` permission; its only runtime permission is
`RECORD_AUDIO` for the tuner, so the privacy policy can state without
reservation that no data is collected.

## Tests

```powershell
.\gradlew.bat :chromachord:testDebugUnitTest    # 114 Kotlin tests, no device
cd chordcore; cargo test --workspace      # 156 Rust tests
```

## Version control

This repo was `git init`ed on `main`. Tracked are source, native binaries,
models, fixtures, docs, and Play Store material — about 325 files, 95 MB, with
`libonnxruntime.so` x86_64 (42.9 MB) as the largest file.

Not tracked, because they can be rebuilt or are secret:

| Path | Reason |
| --- | --- |
| `dist/` | built APK/AAB artifacts |
| `build/`, `target/`, `.gradle/` | build outputs |
| `keystore.properties`, `*.jks` | signing keys |
| `chordcore/runtime/` | ONNX Runtime for the desktop CLI, downloaded |
| `chordcore/fixtures/*.wav`, `*.json` | synthetic audio and its analysis output |

Those excluded fixtures are made with `cargo run -p ct-cli --example synth`;
`cargo test --workspace` does not need them, so a fresh clone can still run the
156 Rust tests. One exception: `fixtures/song-300s.json` is committed (32 KB)
because the Kotlin `ReportTest` parses it as a JSON contract, and that test has
to run in a fresh clone without the ONNX model.

The first two commits: `75bbabc` saves the 1.0.0 state as-is, and `8594a71`
moves all UI text into `strings.xml`. The text did not change, so both can be
used as rollback points.

A built APK records its source commit in
`META-INF/version-control-info.textproto`; that is how binaries in `dist/` are
verified to come from the intended revision. The artifacts in `dist/` are
currently built from the commit tagged `v1.3.0`.

## Third-party licenses

The chord model, chord dictionary, and DSP tables come from the MIT/ISC
releases above. The full notices are in
[`chordcore/THIRD_PARTY_NOTICES.md`](chordcore/THIRD_PARTY_NOTICES.md) and ship
inside the APK (`chromachord/src/main/res/raw/licenses.txt`).
