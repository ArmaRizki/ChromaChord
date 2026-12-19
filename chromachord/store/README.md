# Store assets

Everything Play Console asks for, generated from the same sources as the app so
the listing cannot drift from the icon inside the APK.

| File | Size | Where it goes |
| --- | --- | --- |
| `play-icon-512.png` | 512 × 512 | Play Console → Store listing → App icon |
| `play-feature-graphic-1024x500.png` | 1024 × 500 | Play Console → Store listing → Feature graphic |
| `screenshots/*.png` | 1200 × 2400 | Play Console → Store listing → Phone screenshots |
| `privacy-policy.md` | — | host at a public URL, then link it in the console |
| `data-safety.md` | — | answers for Data safety + App content |
| `listing-id.md` | — | title, short and full description, release notes (Indonesian) |

All of them are committed. There is no build step for the images; the commands
below regenerate them with `System.Drawing` (PowerShell on Windows), the same way
the launcher icon is made (see [`../README.md`](../README.md)).

## App icon, 512 × 512

Play shows this icon at several sizes, so it is **not** the adaptive icon
composited by the launcher. Google's spec wants a square with no transparency
and no rounded corners — the store applies its own mask.

The wordmark is redrawn at 352 px wide (68.75 % of the canvas) and centred, a
little larger than the 60 dp of 108 dp the launcher uses: a store icon is
never masked by a circle, so the extra room can be spent on legibility.

```powershell
Add-Type -AssemblyName System.Drawing
$logo = [System.Drawing.Bitmap]::FromFile("chromachord\design\logo-source.jpg")
$x0 = 185; $y0 = 1208; $w = 3719; $h = 1681
$size = 512
$dw = 352
$dh = [int][math]::Round($dw * $h / $w)
$bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.Clear([System.Drawing.Color]::White)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
$dx = [int](($size - $dw) / 2); $dy = [int](($size - $dh) / 2)
$g.DrawImage($logo, (New-Object System.Drawing.Rectangle($dx,$dy,$dw,$dh)),
  (New-Object System.Drawing.Rectangle($x0,$y0,$w,$h)), [System.Drawing.GraphicsUnit]::Pixel)
$g.Dispose()
$bmp.Save("chromachord\store\play-icon-512.png", [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
```

## Feature graphic, 1024 × 500

The wordmark on the left, and the app's own claim on the right in the two brand
colours: `#03A0D3` for the half of the name that carries the pitch ("Chroma"),
`#6B6A78` for the half that carries the instrument ("Chord"). The colours are
sampled from the logo, not chosen.

Text is drawn with Segoe UI Bold at 40 px, plus a 24 px second line, and a 3 px
brand rule between the wordmark and the claim. One wordmark only: an earlier
draft repeated it at two sizes and read as a logo collision.

## Screenshots

Taken from the `Medium_Phone_API_37.0` emulator (1080 × 2400, Android 17) with
the release build, so what the store shows is what the store ships. Two demo
files were copied into `/sdcard/Download/` under presentable names and picked
through the app's own SAF picker — the same path a user takes:

| File | Screen |
| --- | --- |
| `01-pustaka.png` | Library with three analysed songs |
| `02-bagan-akor.png` | Chord chart, current chord and guitar diagram |
| `03-daftar-akor.png` | Per-chord list with timestamps and durations |
| `04-tampilan.png` | Transpose / capo / simplify sheet, at +3 semitone |
| `05-pemutar.png` | Playback with the playhead on the chart |

`01`, `03` and `04` come from `Demo 4 Akor` (C–G–Am/C–F); `05` from
`Demo Ballad` (E–G#m–F#) so the store does not show the same chord chart five
times. `02` shows chord 1 selected, `05` shows the chart mid-song while playing.

The emulator screen is 1080 × 2400, which is **2.22 : 1** — Play rejects
anything above 2 : 1. The shots are therefore padded sideways onto a
1200 × 2400 canvas filled with the app's own background colour (`#FAF8FE`),
taken from a pixel of the screenshot itself. Cropping the status bar instead
would have been the obvious fix and was tried first, but it ate the top of the
title bar; padding keeps the whole screen and satisfies the ratio.

```powershell
Add-Type -AssemblyName System.Drawing
$bg = [System.Drawing.Color]::FromArgb(250, 248, 254)
$src = [System.Drawing.Bitmap]::FromFile("raw\02-bagan-akor.png")
$canvas = New-Object System.Drawing.Bitmap(1200, 2400, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
$g = [System.Drawing.Graphics]::FromImage($canvas)
$g.Clear($bg)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$g.DrawImage($src, (New-Object System.Drawing.Rectangle(60, 0, 1080, 2400)),
  (New-Object System.Drawing.Rectangle(0, 0, 1080, 2400)), [System.Drawing.GraphicsUnit]::Pixel)
$g.Dispose(); $src.Dispose()
$canvas.Save("chromachord\store\screenshots\02-bagan-akor.png", [System.Drawing.Imaging.ImageFormat]::Png)
$canvas.Dispose()
```

The emulator is **x86_64 with an ARM translation layer**
(`ro.dalvik.vm.native.bridge=libndk_translation.so`), and the arm64-only release
APK installs there but crashes on first analysis: `dlopen` of the ARM
`libonnxruntime.so` fails inside the translator. These shots therefore come from
`assembleRelease -PallAbis`, which has the same R8 configuration and the same
Kotlin code, with a native x86_64 `libonnxruntime.so`. The arm64-only APK is
still the one to ship, and still needs a physical ARM phone to verify.

Retake them with:

```powershell
$adb = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"
cmd /c "`"$adb`" exec-out screencap -p > `"chromachord\store\screenshots\02-bagan-akor.png`""
```

`adb exec-out ... > file` needs the `cmd /c` wrapper on Windows: PowerShell
would otherwise write UTF-16 and corrupt the PNG.

## Listing text

`listing-id.md` holds the copy for the console: title (23 of 30 characters),
short description (64 of 80), full description (1936 of 4000) and the 500-character
release notes, all in Indonesian because that is the app's only locale.

It is written from measured behaviour, not aspiration: the duration limits in it
are the per-RAM numbers from the "Duration limits" section of
[`../README.md`](../README.md), the transpose and capo ranges match
`ArrangementSheet.kt`, and the privacy paragraph rests on the release APK having
no `INTERNET` permission and using `RECORD_AUDIO` only ephemerally for the
tuner. If any of those change, the listing has to change with them — a store
description is a promise, and Play removes listings that do not keep it.

## Hosting the privacy policy

Play Console wants a URL, not a file. The policy has to stay reachable for as
long as the app is listed, so pick something you will keep:

- **GitHub Pages** — put `privacy-policy.md` in a public repo (or rename it
  `index.md`), enable Pages, and the URL is
  `https://<user>.github.io/<repo>/`. Free, and the revision history is public.
- **Google Sites / Notion public page** — paste the rendered text, publish, and
  use that link.

Whatever you choose, replace `GANTI_DENGAN_EMAIL_ANDA@contoh.com` in the policy
with an address you actually read: Play and users both use it.

The policy states that the app has no internet permission, so keep it in step
with the manifest. If a future version adds a network call, the policy and the
Data safety answers both have to change before that version ships.
