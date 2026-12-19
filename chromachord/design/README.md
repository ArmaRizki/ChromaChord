# Design

| File | Contents |
| --- | --- |
| `logo-source.jpg` | original logo photo (4096 × 4096, from `ChromaChordLogo.jpg`) |
| `wordmark.png` | tight crop around the wordmark, used to generate the icon |

## Icon

The launcher icon is that wordmark itself, not a new drawing. The five
`mipmap-*` densities hold rasters of `wordmark.png` on a white field, and
`mipmap-anydpi/ic_launcher.xml` composes them as an adaptive icon with
`@color/ic_launcher_background` (white).

Why white: the logo is drawn on a white field, and half the word ("Chord") is
gray. A colored background would make that part sink.

Why the wordmark is only 60 dp of the 108 dp canvas: the adaptive icon safe
zone is a 66 dp circle. At 66 dp the text touches the circle's edge; 60 dp
leaves about 3 dp at the widest corner. The wordmark height follows its
original ratio (2.212 : 1), so it ends up on two lines, not one flattened line.

Size per density (108 dp canvas):

| Density | Canvas | Wordmark |
| --- | --- | --- |
| mdpi | 108 px | 60 × 27 px |
| hdpi | 162 px | 90 × 41 px |
| xhdpi | 216 px | 120 × 54 px |
| xxhdpi | 324 px | 180 × 81 px |
| xxxhdpi | 432 px | 240 × 108 px |

`ic_launcher_monochrome.png` is the same layer with alpha taken from pixel
darkness, for Android 13+ themed icons. Without this layer the system would
force the icon into a square silhouette.

### Rebuilding

There is no build script for the icons; the five PNGs are committed. If the
logo changes, rebuild them with `System.Drawing` (PowerShell on Windows):

```powershell
Add-Type -AssemblyName System.Drawing
$logo = [System.Drawing.Bitmap]::FromFile("chromachord\design\logo-source.jpg")
# Tight box around the wordmark, with 8 px breathing room.
$x0 = 185; $y0 = 1208; $w = 3719; $h = 1681
$aspect = $w / $h
$res = "chromachord\src\main\res"
foreach ($d in @(@('mipmap-mdpi',1.0), @('mipmap-hdpi',1.5), @('mipmap-xhdpi',2.0),
                 @('mipmap-xxhdpi',3.0), @('mipmap-xxxhdpi',4.0))) {
  $canvas = [int][math]::Round(108 * $d[1])
  $dw = [int][math]::Round($canvas * 60.0 / 108.0)
  $dh = [int][math]::Round($dw / $aspect)
  $dx = [int][math]::Round(($canvas - $dw) / 2)
  $dy = [int][math]::Round(($canvas - $dh) / 2)
  $bmp = New-Object System.Drawing.Bitmap($canvas, $canvas, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.Clear([System.Drawing.Color]::White)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.DrawImage($logo, (New-Object System.Drawing.Rectangle($dx,$dy,$dw,$dh)),
    (New-Object System.Drawing.Rectangle($x0,$y0,$w,$h)), [System.Drawing.GraphicsUnit]::Pixel)
  $g.Dispose()
  $bmp.Save((Join-Path $res "$($d[0])\ic_launcher_foreground.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}
```

The monochrome layer uses the same pixel loop as when the icon was created:
alpha = `(255 - min(R,G,B)) * 1.55`, pixels brighter than 242 become
transparent.

The adaptive icon cannot be tested from code, so check it on a device:
**Settings → Apps → ChromaChord**. The launcher caches icons, so if the old
version still shows, reinstall the app.
