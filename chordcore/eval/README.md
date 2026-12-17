# Accuracy harness

`ct-eval` scores the pipeline against songs whose chords are known, and
`ct-cli eval` runs it. This directory is where the corpus, the reports and the
notes live. Only the notes are committed: the audio is derived and large, and
the labels come from datasets that are not vendored in this repository.

```text
corpus/<track>/audio.wav     any format `ct-audio` decodes, mono or stereo
corpus/<track>/labels.lab    "start end label", seconds, one span per line
corpus/<track>/chords.mid    alternative: labels derived from the MIDI notes
reports/<label>.json         one file per run, comparable with --baseline
```

Nothing in `corpus/` or `reports/` is tracked (see `.gitignore`).

## Where the songs come from

Reference labels for pop music (`Billboard`, `Isophonics`, `RWC`) are research
licences that do not allow redistribution, and `JAAH` ships labels without audio
because the audio rights are held elsewhere. So the corpus is **rendered from
MIDI**, which is the one route where both the audio and the labels can be
produced locally:

| Dataset | Licence | What it gives |
| --- | --- | --- |
| BabySlakh (Zenodo 4603870) | CC BY 4.0 | 882 MB, 16 kHz mix + source MIDI per song |
| Slakh2100 (Zenodo 4599666) | CC BY 4.0 | 104 GB, 44.1 kHz, same layout |
| Lakh MIDI / LPD (Zenodo 5646574) | CC BY 4.0 | MIDI only; needs a soundfont render |

`examples/make_corpus.rs` turns a Slakh-style directory into clips:

```powershell
cargo run --release -p ct-eval --example make_corpus -- `
    --dataset <dir with TrackXXXXX/> --out ../eval/corpus --limit 24 --seconds 45
```

`--without Bass` builds each clip by summing the stems and leaving out every
stem of the named instrument classes (`--without Bass,Drums` for both), instead
of using `mix.wav`. The reference labels stay those of the full MIDI, so the
twin has the same harmony minus one instrument — that is how the question "what
if the mix has no bass" is measured. Per track the builder prints how the sum of
all stems compares to `mix.wav` (signal to residual, in dB; 50–60 dB on
BabySlakh). Below about 40 dB the stems are not a faithful reproduction and the
clips should not be trusted.

## Reading the numbers

```powershell
cargo run --release -p ct-cli -- eval ../eval/corpus --label baseline --json ../eval/reports/baseline.json
cargo run --release -p ct-cli -- eval ../eval/corpus --label trial --baseline ../eval/reports/baseline.json
```

* **root / majmin / 7th / full** — frame accuracy on a 50 ms grid, pooled by
  frame. `majmin` is the MIREX-comparable number: same root and same third.
* **bnd F** — chord-change agreement within ±0.5 s.
* **seg/min, flicker** — how often the chart changes, and how often it emits a
  segment shorter than 0.3 s. Flicker is the first symptom of an unstable
  decoder, and it is visible long before it shows up in frame accuracy.

A change is only kept when `majmin` rises and `bnd F` does not fall, and when it
does not regress any single track by more than 2 points.

`sweep.ps1` runs the decoder variants in one pass and writes `reports/sweep.csv`,
so a knob's effect is one table rather than one rebuild. What has been measured
so far, including the changes that were rejected, is in
[`docs/chord-detection/EVAL.md`](../../docs/chord-detection/EVAL.md).

`examples/frame_confusion.rs` answers a different question: not "how many frames
are wrong" but "wrong how". It reads a corpus and the `.lab` files that
`ct-cli eval --dump-labels <dir>` wrote for the same tracks — no model run — and
splits the wrong frames into wrong third, root moved to another chord tone, and
the rest, with the most common reference-to-prediction pairs.

## Two known differences from produced pop

* The corpus is rendered, so its timbre is a sampler, not a record. A number
  from here is a comparison between two builds, **never** an absolute claim
  about real songs.
* BabySlakh audio is 16 kHz, so everything above 8 kHz is missing and the
  resampler to 22.05 kHz has nothing to add. Slakh2100 at 44.1 kHz avoids this
  and is the right corpus once a 104 GB download is acceptable.
