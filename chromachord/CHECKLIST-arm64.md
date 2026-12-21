# Cek rilis arm64 di ponsel fisik

Seluruh verifikasi runtime sejauh ini berjalan di emulator **x86_64** dengan
lapisan terjemahan ARM. APK rilis hanya memuat `arm64-v8a`, dan `libonnxruntime.so`
versi ARM belum pernah dieksekusi di perangkat ARM sungguhan. Berkas ini adalah
daftar periksa untuk menutup celah itu.

Perkirakan 15–20 menit, dan siapkan berkas uji yang belum pernah dianalisis:
analisis yang sudah tersimpan di cache tidak menjalankan model lagi.

## Yang dibutuhkan

- Ponsel Android 11 ke atas dengan `arm64-v8a` (hampir semua ponsel sejak 2017).
- USB debugging aktif, dan `adb` bisa melihat perangkat (`adb devices`).
- `dist/ChromaChord-1.3.0-release.apk` — build arm64-only, bukan `-PallAbis`.
- Berkas uji dari `chordcore/fixtures/` (dibuat ulang dengan
  `cargo run -p ct-cli --example synth` kalau belum ada).

## 1. Salin berkas uji ke ponsel

```powershell
$adb = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"
& $adb push chordcore\fixtures\song-halfbar.wav /sdcard/Download/halfbar.wav
& $adb push chordcore\fixtures\song-3-4.wav     /sdcard/Download/tiga-per-empat.wav
& $adb push chordcore\fixtures\song-300s.wav    /sdcard/Download/lima-menit.wav
```

Untuk uji batas durasi, siapkan satu berkas yang lebih panjang dari batas
perangkat itu. Batasnya 0,60 × RAM total ÷ 5,6 MB/s, jadi ponsel 6 GB menolak
berkas di atas ±10 menit.

## 2. Jalankan skrip

```powershell
powershell -ExecutionPolicy Bypass -File tools\check-arm64.ps1
```

Skrip memasang APK, memastikan `primaryCpuAbi=arm64-v8a`, membersihkan log,
membuka aplikasi, lalu memantau sendiri: persentase analisis di layar dan
puncak memori PSS. Yang tetap manual hanya memilih berkas, karena pemilih
berkas adalah UI sistem.

## 3. Yang harus cocok

| Cek | Harapan |
| --- | --- |
| ABI proses | `primaryCpuAbi=arm64-v8a` — kalau bukan, hasil lain tidak sah |
| Halaman memori | `adb shell getconf PAGESIZE` → 4096 atau 16384; 16384 berarti uji 16 KB lolos |
| `halfbar.wav` | `30 akor · C · G · Am/C · F`, tiap akor ±1 dtk |
| `tiga-per-empat.wav` | `20 akor · C · G · Am/C · F`, tiap akor ±1,5 dtk |
| `lima-menit.wav` | `150 akor · C · G · Am/C · F`, tiap akor ±2 dtk |
| Waktu analisis | 5 menit audio: puluhan detik, bukan menit. Emulator x86_64 butuh ±4,8 detik inferensi + DSP |
| Transpose +3 | Akor naik 3 semitone (C → D#) dan nada audio ikut naik saat diputar |
| Transpose −6 | Akor turun 6 semitone (C → F#), audio ikut turun |
| Capo 3 | Nama akor turun 3 semitone (C → A), audio tidak berubah, bentuk gitar digambar untuk nada tertulis |
| Capo 7 | Label berubah jadi `7`, tidak ada crash |
| Dialog lisensi | Terbuka dari Setelan › Tentang › Lisensi, teksnya terbaca |
| Putar lagu | Playhead bergerak; ketuk baris akor mana pun untuk melompat ke situ |
| Progres analisis | Bilah dan persentase naik bertahap sampai 100%, lalu bagan akor muncul |
| Pratinjau akor | Tombol putar di kartu/baris membunyikan strum singkat; segmen `No chord` tanpa tombol putar |
| Loop dua akor | Tekan loop, ketuk akor kedua: pemutar kembali ke awal rentang terus-menerus |
| Kecepatan dari menu | Pilih 0,75×: tempo turun, nada tidak berubah; menu menandai pilihan dengan centang |
| Kecepatan khusus | Pilih "Kecepatan khusus…", geser ke 1,35×, tekan Pakai: angka di tombol ikut berubah |
| Berkas terlalu panjang | Ditolak dengan pesan batas perangkat, aplikasi tetap hidup, baris pustaka jadi `Belum dianalisis · 8:00` |
| Rotasi saat analisis | Analisis tidak dimulai ulang |
| Pindah aplikasi saat analisis | Kembali ke aplikasi: analisis masih berjalan atau sudah selesai, bukan crash |

## 4. Kalau ada yang gagal

Kumpulkan tiga hal ini sebelum menyimpulkan apa pun:

```powershell
$adb = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"
& $adb shell getprop ro.product.model
& $adb shell getprop ro.build.version.release
& $adb shell dumpsys meminfo | Select-String "Total RAM"
& $adb logcat -b crash -d
& $adb logcat -d | Select-String "Fatal signal|dlopen|libonnxruntime|libct_jni"
```

Yang paling mungkin: `dlopen` gagal pada `libonnxruntime.so` (native library tidak
terekstrak — cek `extractNativeLibs="true"` di manifest), atau proses dimatikan
`lowmemorykiller` saat analisis berkas panjang (bukan bug aplikasi; turunkan
batas durasi kalau sering terjadi).

## 5. Catat hasilnya

Isi tabel ini di [`README.md`](README.md), bagian "What is not here yet", lalu hapus
baris itu:

| Ponsel | Android | RAM | Analisis 5 menit | Puncak PSS | Catatan |
| --- | --- | --- | --- | --- | --- |
| | | | | | |
