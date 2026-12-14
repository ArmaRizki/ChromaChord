# Audit implementasi LV-Chordia di ChromaChord

Dokumen ini membandingkan mesin deteksi akor ChromaChord dengan proyek rujukan
LV-Chordia, menjelaskan kenapa hasilnya terasa kurang akurat dan kurang detail,
dan mencatat apa yang sudah diperbaiki di versi 1.1.2 dan 1.1.3.

Rujukan yang dipakai: LV-Chordia `master` pada commit `91f77c5f`. Port JavaScript
(`js/`) adalah acuan langsung implementasi ChromaChord; versi Python adalah
implementasi aslinya. Semua klaim di bawah datang dari dua sumber: membaca kode
kedua sisi, dan menjalankan mesin ChromaChord pada berkas uji yang disediakan
proyek rujukan.

---

## 1. Ringkasan

Port-nya **setia**. CQT, penyelarasan tuning, arsitektur model, kamus, dan HMM
Viterbi bergerak dengan parameter yang sama seperti rujukan, dan keluaran pada
berkas uji resmi cocok sampai batas pembulatan. Jadi selisih yang dirasakan
pengguna **bukan** karena matematika deteksinya salah.

Penyebabnya ada empat, berurut menurut besar dampaknya:

| # | Penyebab | Akibat yang terlihat | Status |
|---|---|---|---|
| 1 | Taksonomi menyusut: `11` dan `13` dipaksa jadi `7/9` dan `7/13` | Akor terdengar lengkap, tulisan hanya 4–5 nada | **Diperbaiki di 1.1.2** |
| 2 | Jam pemutaran UI diperbarui tiap 100 ms | Sorotan akor tertinggal/tergeser saat lagu berjalan | **Diperbaiki di 1.1.3** |
| 3 | Grid frame 23,2 ms | Perpindahan akor membulat ke frame terdekat | Bawaan desain |
| 4 | Laporan lama tersimpan di cache | Perbaikan mesin tidak terlihat pada lagu yang sudah dianalisis | **Diperbaiki di 1.1.2** |

---

## 2. Yang dibandingkan

| Komponen | Rujukan | ChromaChord | Cocok? |
|---|---|---|---|
| CQT | `cqt.py`, hop 512 @ 22.050 Hz, 288 bin | `ct-cqt`, `HOP = 512`, `FRAME_SECONDS ≈ 23,22 ms` | ya |
| Irisan bin | `cqt[:, 18:270]` | irisan yang sama, dibekukan di dalam ONNX | ya |
| Model | 5 model ensemble, 6 head 2-D | `ct-model`, `[frames, 288]` → 6 head | ya |
| Kamus | `chords.json`, 301 entri, 17 bentuk | `ct-decode::dict`, 301 entri | ya |
| Decoder | HMM + Viterbi, `switch_penalty = 30` | `ct-decode::viterbi`, `SWITCH_PENALTY = 30` | ya |
| Tuning | estimasi per 0,1 semitone | `ct-cqt` histogram tuning | ya |

Bukti kesetiaan (dijalankan dengan `ct-cli analyze`):

- **Berkas uji resmi** (`tests/fixtures/yellow.wav`): 10 dari 10 label sama
  dengan `expected_chords_yellow.json`, batas segmen berbeda ≤ 5 ms setelah
  pembulatan 2 desimal. Satu-satunya selisih: `N` 0,02 detik di awal dibuang.
- **Grid setengah birama** (`fixtures/song-halfbar.wav`): 30 segmen dalam 30
  detik; batas segmen meleset 20–74 ms dari grid 1 detik, yaitu 1–3 frame.
- **Tuning**: nada uji ±10 dan ±25 sen terestimasi dalam 2,3 sen, dan histogram
  tuning cocok dengan keluaran librosa 0.11 termasuk pembungkusannya.
- **Stabilitas antar versi laporan**: berkas v2 (`out-plain.json`) dan v3
  (`fixtures/song-300s.json`) memuat 150 label yang sama; batasnya bergeser
  paling banyak 78,9 ms.

Kesimpulan: tidak ada bug aljabar yang perlu dikejar. Yang tersisa adalah
masalah presentasi dan cakupan kosakata.

---

## 3. Temuan 1 — taksonomi menyusut (diperbaiki)

Kamus model memakai 17 bentuk. Sebelas di antaranya punya padanan persis di
kosakata aplikasi; **dua tidak**: `11` dan `13`.

`ct-taxonomy` dulu memetakan:

- `11` (`0 2 4 5 7 10`) → `7/9` (`0 2 4 7 10`), jarak 1 nada
- `13` (`0 2 4 5 7 9 10`) → `7/13` (`0 4 7 10 9`), jarak 2 nada

Jadi saat model yakin sebuah akor adalah `C:11` atau `C:13`, aplikasi menulis
`C7/9` atau `C7/13` dan menandainya `typeSource: "nearest"` — pengguna melihat
akor yang "kurang detail" padahal mesinnya sudah benar.

**Perbaikan 1.1.2**: `ChordType` mendapat varian `Eleven` (`"11"`) dan
`Thirteen` (`"13"`) dengan interval `0 2 4 5 7 10` dan `0 2 4 5 7 9 10`. Hasilnya
**17 dari 17 bentuk kamus** kini `exact`; `nearest` hanya tersisa untuk himpunan
nada di luar kamus. `7/9` dan `7/13` dipertahankan agar laporan lama tetap
terbaca.

Konsekuensi yang diketahui: `13` memuat 7 pitch class, sedangkan gitar hanya
punya 6 senar, jadi diagram gitar untuk `13` memang tidak ada (bukan bug
pencarian voicing). Tes `ct-guitar` sekarang menyatakan batas ini secara
eksplisit.

---

## 4. Temuan 2 — jam pemutaran UI

`SongScreen.kt:342-348` memperbarui posisi tiap 100 ms:

```kotlin
while (playing) {
    positionSec = player.currentPosition / 1000f
    delay(100)
}
```

`segmentIndexAt` lalu memilih segmen dari `positionSec` itu. Konsekuensinya:

- sorotan akor bisa tertinggal sampai ~100 ms, ditambah latensi Compose;
- pada lagu cepat, satu akor pendek bisa terlewat sama sekali di layar;
- lompatan terlihat "acak" karena 100 ms bukan kelipatan 23,2 ms.

Ini murni masalah tampilan: data laporannya sudah tepat. Rekomendasi ada di §6.

---

## 5. Temuan 3 dan 4 — kuantisasi frame dan cache

**Kuantisasi.** Semua batas segmen adalah kelipatan frame 23,22 ms
(`HOP = 512` pada 22.050 Hz). Model tidak punya resolusi lebih halus dari itu,
jadi batas akor yang "meleset" 20–70 ms dari grid musikal adalah perilaku
normal, bukan kesalahan pembacaan. Angka ini konsisten dengan benchmark §2.

**Cache.** Sebelum 1.1.2, laporan disimpan di `SongStore` dan tidak pernah
divalidasi ulang terhadap versi mesin. Lagu yang dianalisis dengan mesin lama
tetap menampilkan `7/9`/`7/13` selamanya. Basis data kini naik ke versi 3 dan
migrasinya hanya menghapus laporan yang label mentahnya berakhir `:11` atau
`:13`, jadi lagu lain tidak perlu dianalisis ulang.

---

## 6. Rekomendasi lanjutan

Berurut menurut rasio manfaat/biaya, tanpa mengubah arsitektur Rust:

1. **Ikuti posisi pemutar, jangan polling.** ~~Ganti `delay(100)` dengan
   `player.currentPosition` yang dibaca di dalam animasi/frame callback, atau
   pakai `withFrameNanos`.~~ **Selesai di 1.1.3**: posisi dibaca lewat
   `withFrameMillis` setiap ±33 ms, indeks segmen dihitung dengan
   `derivedStateOf` (jadi layar tidak dikomposisi ulang tiap frame), dan bar
   kemajuan serta bingkai berpendar membaca posisi di fase gambar. Efek
   sampingnya: bar kemajuan, sisa waktu akor, dan penanda akor yang diedit
   manual, semuanya butuh angka yang sama.
2. **Tampilkan `typeSource` sebagai informasi, bukan peringatan.** Setelah 1.1.2,
   `nearest` praktis hanya muncul untuk himpunan nada aneh; teks "perkiraan
   terdekat" bisa tetap ada tetapi tidak perlu menonjol.
3. **Perhalus batas di lapisan tampilan bila diminta.** Interpolasi silang antar
   segmen tidak disarankan karena mengarang waktu; lebih baik biarkan 23,2 ms.
4. **Segmentasi berbasis birama tidak dikembalikan.** Desain 1.1.x sengaja
   tanpa beat detection; setiap akor membawa durasinya sendiri.

---

## 7. Cara mereproduksi

```powershell
# dari chordcore/
$env:ORT_DYLIB_PATH = (Resolve-Path "runtime\onnxruntime.dll").Path
cargo test --workspace
cargo run --release -p ct-cli -- analyze ..\chordcore\fixtures\song-halfbar.wav --out out.json
```

Berkas uji resmi (`yellow.wav`, `expected_chords_yellow.json`) berasal dari
repositori rujukan dan tidak ikut disimpan di repo ini; unduh dari sana untuk
mengulang benchmark §2.
