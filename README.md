# ChromaChord

Chord chart dari audio, seluruhnya di perangkat. Repo ini berisi dua bagian utama:

| Path | Isi |
| --- | --- |
| `chromachord/` | aplikasi Android: Kotlin + Jetpack Compose, package `id.chromachord` |
| `chordcore/` | mesin akor: workspace Rust (CQT, ONNX, Viterbi, voicing gitar) |
| `docs/chord-detection/` | SPEC dan catatan desain mesin akor |

Mesin akornya [`openmirlab/lv-chordia`](https://github.com/openmirlab/lv-chordia)
(MIT) beserta tabel DSP librosa (ISC), dijalankan di atas ONNX Runtime (MIT).
Semua aset mesin diambil apa adanya dari rilis terbuka itu, dan tidak ada bobot
atau kode dari sumber lain yang ikut dikirim.

## Nama dan ikon

Aplikasi bernama **ChromaChord**, package `id.chromachord`. Nama dan package
sebelumnya (`Akord`, `id.akord`) sudah tidak dipakai: karena package berubah,
Android memperlakukannya sebagai aplikasi lain, jadi versi lama harus dicopot
manual.

Ikon launcher adalah wordmark dari `ChromaChordLogo.jpg`, diraster ke kelima
kerapatan `mipmap-*` sebagai adaptive icon. Sumber dan cara membuat ulangnya ada
di [`chromachord/design/`](chromachord/design/).

## Isi aplikasi

Ada, sesuai kebutuhan:

- analisis akor dari berkas audio pilihan pengguna (SAF), tanpa unggah
- kartu akor besar + daftar akor berisi waktu mulai dan durasi, playhead saat diputar
- loop rentang beberapa akor dan kecepatan putar dari menu, atau kecepatan khusus 0,25×–2×, tanpa mengubah nada
- diagram akor gitar (voicing dicari saat runtime, bukan dibundel)
- transpose −6..+6 yang ikut menggeser nada audio, capo 0..7 yang ikut menggeser nama akor, penyederhanaan akor, akor on-bass
- pustaka lagu yang pernah dianalisis

Deteksi birama, tempo, dan ketukan **tidak ada**, dan itu disengaja: satu-satunya
sinyal ritmis yang dimiliki mesin adalah kapan akor berganti, dan dari situ
meter 4/4 tidak bisa dibedakan dari 3/4. Tampilannya sekarang hanya kartu akor
dan daftar segmen akor apa adanya. Alasannya di
[`chordcore/README.md`](chordcore/README.md#why-there-is-no-beat-grid).

Ada satu batasan yang disengaja: durasi lagu dibatasi menurut RAM perangkat
(≈3,5 menit di ponsel 2 GB, ≈14 menit di 8 GB), karena inferensi memuat seluruh
lagu sekaligus. Aplikasi menolak berkas yang terlalu panjang dengan pesan yang
menyebut batasnya, alih-alih dibunuh sistem. Rincian dan angkanya di
[`chromachord/README.md`](chromachord/README.md#batas-durasi).

Tidak ada, dan memang dihapus: koneksi instrumen (BLE/USB/network MIDI), ekspor
PDF, rekaman, diagram keyboard, lagu demo, penjelajah MediaStore
(Playlist/Artis/Album/Genre).

## Build

Native library dulu, lalu Gradle. Dari `chordcore/`:

```powershell
$env:ANDROID_NDK_HOME = "$env:LOCALAPPDATA\Android\Sdk\ndk\28.2.13676358"
cargo ndk -t arm64-v8a -t x86_64 -o ..\chromachord\src\main\jniLibs build --release -p ct-jni
```

Dari root repo:

```powershell
.\gradlew.bat :chromachord:assembleDebug
```

Butuh JDK 21 (dipatok di `gradle.properties`), Android SDK 36, dan NDK
28.2.13676358. Detail ABI, penandatanganan rilis, dan aset model ada di
[`chromachord/README.md`](chromachord/README.md); pipeline mesin, pengukuran, dan keputusan
desain ada di [`chordcore/README.md`](chordcore/README.md).

## Artefak siap pasang

`dist/` berisi hasil build terakhir (tidak di-commit):

| Berkas | Ukuran | Untuk |
| --- | --- | --- |
| `ChromaChord-1.1.6-release.apk` | 26,3 MB | dipasang di ponsel (arm64), bertanda tangan |
| `ChromaChord-1.1.6-release.aab` | 27,1 MB | unggah ke Play Store |
| `mapping-1.1.6/mapping.txt` | 24,7 MB | deobfuscation crash report rilis |

Versi rilis ditandatangani `chromachord-upload.jks` di root repo. Kunci itu
harus dicadangkan; lihat bagian penandatanganan di
[`chromachord/README.md`](chromachord/README.md#menandatangani-rilis).

## Materi Play Store

[`chromachord/store/`](chromachord/store/) berisi semua yang diminta Play
Console:

| Berkas | Isi |
| --- | --- |
| `play-icon-512.png` | ikon toko 512 × 512 |
| `play-feature-graphic-1024x500.png` | feature graphic 1024 × 500 |
| `screenshots/*.png` | 5 tangkapan layar 1200 × 2400 |
| `privacy-policy.md` | kebijakan privasi (perlu di-hosting) |
| `data-safety.md` | jawaban Data safety + App content |

APK rilis tidak punya izin `INTERNET`, jadi kebijakan privasinya bisa menyatakan
tanpa ragu bahwa tidak ada data yang dikumpulkan.

## Tes

```powershell
.\gradlew.bat :chromachord:testDebugUnitTest    # 42 tes Kotlin, tanpa perangkat
cd chordcore; cargo test --workspace      # 117 tes Rust
```

## Versi kontrol

Repo ini di-`git init` pada `main`. Yang dilacak adalah source, biner native,
model, fixture, docs, dan materi Play Store — sekitar 325 berkas, 95 MB, dengan
`libonnxruntime.so` x86_64 (42,9 MB) sebagai berkas terbesar.

Yang **tidak** dilacak, karena bisa dibuat ulang atau memang rahasia:

| Path | Alasan |
| --- | --- |
| `dist/` | APK/AAB hasil build |
| `build/`, `target/`, `.gradle/` | keluaran build |
| `keystore.properties`, `*.jks` | kunci tanda tangan |
| `chordcore/runtime/` | ONNX Runtime untuk CLI desktop, diunduh |
| `chordcore/fixtures/*.wav`, `*.json` | audio sintetis dan keluaran analisisnya |

Fixture yang dikecualikan itu dibuat dengan `cargo run -p ct-cli --example
synth`; `cargo test --workspace` tidak membutuhkannya, jadi clone baru tetap
bisa menjalankan 117 tes Rust. Satu pengecualian: `fixtures/song-300s.json`
ikut di-commit (32 KB) karena `ReportTest` di sisi Kotlin mem-parse-nya sebagai
kontrak JSON, dan tes itu harus jalan di clone baru tanpa model ONNX.

Dua commit pertama: `75bbabc` menyimpan keadaan 1.0.0 apa adanya, dan `8594a71`
memindahkan seluruh teks antarmuka ke `strings.xml`. Teksnya tidak berubah, jadi
keduanya bisa dipakai sebagai titik balik.

APK yang dibangun mencatat commit asalnya di
`META-INF/version-control-info.textproto`; itulah cara memastikan biner di
`dist/` berasal dari revisi yang dimaksud. Artefak di `dist/` sekarang dibangun
dari `830bfff`.

## Lisensi pihak ketiga

Model akor, kamus akor, dan tabel DSP berasal dari rilis MIT/ISC di atas. Teks
lengkap notice-nya ada di
[`chordcore/THIRD_PARTY_NOTICES.md`](chordcore/THIRD_PARTY_NOTICES.md) dan ikut
dikirim di dalam APK (`chromachord/src/main/res/raw/licenses.txt`).
