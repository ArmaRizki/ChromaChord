# Desain

| Berkas | Isi |
| --- | --- |
| `logo-source.jpg` | foto logo asli (4096 × 4096, dari `ChromaChordLogo.jpg`) |
| `wordmark.png` | potongan rapat di sekitar wordmark, dipakai untuk menghasilkan ikon |

## Ikon

Ikon launcher adalah wordmark itu sendiri, bukan gambar baru. Kelima kerapatan
`mipmap-*` berisi raster dari `wordmark.png` di atas bidang putih, dan
`mipmap-anydpi/ic_launcher.xml` merangkainya sebagai adaptive icon dengan
`@color/ic_launcher_background` (putih).

Kenapa putih: logo digambar di atas bidang putih, dan setengah kata ("Chord")
berwarna abu-abu. Latar berwarna akan membuat bagian itu tenggelam.

Kenapa wordmark hanya 60 dp dari 108 dp kanvas: safe zone adaptive icon adalah
lingkaran 66 dp. Pada 66 dp teksnya menyentuh tepi lingkaran; 60 dp menyisakan
sekitar 3 dp di sudut terlebar. Tinggi wordmark mengikuti rasio aslinya
(2,212 : 1), jadi hasilnya dua baris, bukan satu baris yang gepeng.

Ukuran per kerapatan (kanvas 108 dp):

| Kerapatan | Kanvas | Wordmark |
| --- | --- | --- |
| mdpi | 108 px | 60 × 27 px |
| hdpi | 162 px | 90 × 41 px |
| xhdpi | 216 px | 120 × 54 px |
| xxhdpi | 324 px | 180 × 81 px |
| xxxhdpi | 432 px | 240 × 108 px |

`ic_launcher_monochrome.png` adalah lapisan yang sama dengan alpha diambil dari
kegelapan piksel, untuk ikon bertema Android 13+. Tanpa lapisan ini ikon akan
dipaksa jadi siluet persegi oleh sistem.

### Membuat ulang

Tidak ada skrip build untuk ikon; kelima PNG itu di-commit. Kalau logonya
berubah, hasilkan ulang dengan `System.Drawing` (PowerShell di Windows):

```powershell
Add-Type -AssemblyName System.Drawing
$logo = [System.Drawing.Bitmap]::FromFile("chromachord\design\logo-source.jpg")
# Kotak rapat di sekitar wordmark, dengan 8 px napas.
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

Lapisan monokrom memakai loop piksel yang sama seperti saat ikon ini dibuat:
alpha = `(255 - min(R,G,B)) * 1.55`, piksel yang lebih terang dari 242 dibuat
transparan.

Ikon adaptif tidak bisa diuji dari kode, jadi periksa di perangkat: **Setelan →
Aplikasi → ChromaChord**. Launcher menyimpan cache ikon, jadi kalau masih
terlihat versi lama, pasang ulang aplikasinya.
