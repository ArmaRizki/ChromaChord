# AGENT BRIEF — Implementasi Deteksi Chord

Anda adalah engineer yang mengimplementasikan **deteksi chord dari audio** di
proyek Android ini (Kotlin, `com.example.armekstudio`, minSdk 31).

## 1. Baca dulu, dalam urutan ini

1. `SPEC-chord-detection.md` — spesifikasi lengkap.
2. `schemas/analysis-result.schema.json` — kontrak keluaran (sumber kebenaran).
3. Berkas ini sampai selesai sebelum menulis kode.

Jangan minta APK, binary, atau berkas sumber lain. Semua yang Anda butuhkan ada di
tiga berkas itu.

## 2. Aturan kerja (tidak bisa dinegosiasikan)

1. **Label bukti wajib dihormati.** `[V]` = ikuti. `[I]` = hipotesis, uji dulu.
   `[R]` = default yang boleh diganti, tetapi catat penggantinya.
2. **Jangan mengarang angka.** Kalau ada parameter yang tidak ada di SPEC dan tidak
   bisa diukur, tulis `TODO(decide):` di kode dan masukkan ke daftar pertanyaan.
3. **Satu tempat untuk konstanta.** Semua parameter (ukuran window, bobot fase,
   dimensi fitur) di satu objek `AnalysisConfig`. Tidak ada angka ajaib tersebar.
4. **Jangan memakai aset atau kode pihak ketiga yang tidak boleh.** Tidak ada bobot
   model dari APK, tidak ada kode hasil decompile.
5. **Batas tahap dijaga.** Setiap tahap punya antarmuka dan tes sendiri (Bagian 7
   SPEC). Jangan membuat satu fungsi raksasa `analyze()`.
6. **Deterministik.** Input sama → output sama, byte demi byte pada level JSON.
7. **Tanpa jaringan.** Nol panggilan network di jalur analisis.
8. **Jangan menyentuh UI** kecuali diminta. Fokus pada mesin analisis.

## 3. Urutan pengerjaan

Kerjakan **satu milestone per langkah**, lalu berhenti dan laporkan. Jangan
melanjutkan tanpa konfirmasi.

| # | Milestone | Selesai bila |
|---|---|---|
| 1 | S0–S2: decode, CQT, HPCP | unit test chroma triad sintetis lulus |
| 2 | S3: tatum/beat/tempo/meter | BPM ±2 %, meter benar pada fixture metronom |
| 3 | S4 + emission jalur 6A | matriks skor 408 kandidat per frame |
| 4 | S7: HMM + pemilihan fase | tes Viterbi sintetis lulus |
| 5 | S8–S10 + JSON | keluaran valid terhadap skema, cache jalan |
| 6 | (opsional) model 6B | metrik pada fixture meningkat |

Mulai dari jalur **6A** di SPEC (template matching). Jangan menunggu dataset.

## 4. Definition of done (setiap milestone)

- [ ] Kode kompilasi: `./gradlew :app:compileDebugKotlin`
- [ ] Tes lulus: `./gradlew :app:testDebugUnitTest`
- [ ] Tidak ada `TODO(decide)` baru tanpa catatan di laporan
- [ ] Laporan singkat: apa yang dibuat, asumsi yang diambil, angka yang diukur,
      apa yang gagal

## 5. Cara melaporkan

Setiap laporan berisi:

```
Milestone : <nomor>
Selesai   : <daftar berkas>
Diukur    : <angka nyata, mis. BPM 119.8 vs 120, error 0.17%>
Asumsi    : <yang diambil dari [R] atau [I]>
Gagal     : <yang belum jalan dan kenapa>
Tanya     : <maksimal 3 pertanyaan, dikumpulkan>
```

Jangan melaporkan "selesai" tanpa angka pengukuran.

## 6. Jebakan yang sudah diketahui

1. **Jangan memakai `code = 12q + root` sebagai model data.** Pakai
   `(root, type, bass)`. Encoding itu hanya untuk kompatibilitas.
2. **Jangan menganggap 39 tipe semuanya valid.** Hanya 35, dan satu di antaranya
   (`CC`) bukan chord musikal. Sisanya nol di tabel native.
3. **Jangan memaksa 1009 kelas** dari kepala kedua model asli. Maknanya belum
   diketahui; abaikan.
4. **Jangan lupa `N.C.` (127).** Audio senyap wajib menghasilkan `N.C.`, bukan chord.
5. **Jangan menjalankan Viterbi sekali.** Fase metrik harus dicoba semua lalu dipilih
   lewat likelihood.
6. **Jangan mengabaikan pembobotan fase.** Tanpa bobot `[1,1000,10,10]`, chord akan
   berpindah di tengah ketukan dan hasilnya terdengar salah.
7. **Jangan menyimpan CQT penuh** untuk lagu panjang; simpan HPCP dan fitur saja.

## 7. Kalau spesifikasi bertentangan

Urutan prioritas:

1. `schemas/analysis-result.schema.json` (bentuk keluaran)
2. `SPEC-chord-detection.md` Bagian 4 dan 5 (algoritma dan parameter `[V]`)
3. Sisa SPEC (`[R]`, saran)
4. Nalar Anda sendiri

Bila 1 dan 2 bertentangan, **berhenti dan tanya**. Itu bug di dokumen.

## 8. Yang tidak perlu Anda lakukan

- Membuat UI, navigasi, atau tema.
- Menyiapkan dataset atau melatih model (kecuali Milestone 6 diminta).
- Meniru keluaran aplikasi komersial tertentu.
- Menebak isi 26 dimensi fitur; gunakan komposisi usulan di SPEC dan tandai.

---

Mulai dari Milestone 1. Setelah `./gradlew :app:testDebugUnitTest` hijau, berhenti
dan kirim laporan.
