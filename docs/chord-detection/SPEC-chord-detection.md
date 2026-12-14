# Spesifikasi Desain — Deteksi Chord dari Audio

**Versi:** 1.0
**Status:** spesifikasi untuk implementasi (bukan dokumentasi produk)
**Asal:** rekonstruksi arsitektur dari aplikasi acuan 2.3.9.0 (analisis statis)
**Pembaca utama:** AI coding agent / engineer yang akan mengimplementasikan

---

## 0. Cara membaca dokumen ini

Setiap klaim diberi label sumber:

| Label | Arti |
|---|---|
| **[V]** | **Terverifikasi** dari binary/data asli (disassembly, tabel `.rodata`, isi `.npz`). Angka pasti. |
| **[I]** | **Inferensi** dari bukti tidak langsung. Masuk akal, belum dipastikan. |
| **[R]** | **Rekomendasi** desain. Bukan klaim tentang sistem asli — silakan ganti. |

Aturan untuk implementasi: **[V]** wajib diikuti jika ingin kompatibel. **[R]** adalah
default yang boleh diubah. **[I]** harus diperlakukan sebagai hipotesis dan diuji.

> **Catatan hukum.** Dokumen ini mendeskripsikan **arsitektur dan algoritma**, bukan
> menyalin aset. Bobot model (`.npz`) milik pihak ketiga tidak boleh didistribusikan ulang.
> Implementasi harus memakai model hasil latihan sendiri atau model terbuka, atau
> jalur tanpa model (Bagian 6A).

---

## 1. Tujuan dan non-tujuan

### Tujuan

1. Menerima satu berkas audio dan menghasilkan urutan chord berwaktu.
2. Hasil deterministik untuk input yang sama.
3. Jalan offline di Android (minSdk 31), tanpa jaringan.
4. Arsitektur yang bisa diuji per tahap (bukan satu blok monolitik).

### Non-tujuan

- Meniru keluaran aplikasi acuan persis (mustahil tanpa bobot aslinya).
- Deteksi real-time streaming (desain ini batch; lihat Bagian 8 untuk catatan).
- Notasi balok / score editing.
- UI/UX.

---

## 2. Model domain dan kontrak data

### 2.1 Taksonomi chord

- **Root**: 12 pitch class `0..11`, dengan `0 = C`. Nama enharmonik ditentukan
  belakangan oleh lapisan penamaan (C# vs Db), bukan oleh detektor. **[V]**
- **N.C.**: sentinel `127` berarti "tidak ada chord". Detektor wajib mendukungnya. **[V]**
- **Tipe chord**: aplikasi acuan mendeklarasikan 39 nilai di UI, tetapi hanya
  **35 yang valid** di mesinnya (indeks `0..34`); indeks `35..38` dideklarasikan
  tapi tabel native-nya nol. Dari 35 itu, **34 tipe musikal** + satu penanda `CC`
  (indeks 34) yang bukan chord musikal. ChromaChord memakai **36 tipe**: 34 itu
  ditambah `11` dan `13` (Bagian 2.1a). **[V]**
- **On-bass**: pitch class `0..11` sebagai slash bass, atau `None`. **[V]**

Tabel lengkap 39 tipe ada di **Lampiran A**.

#### 2.1a Ekstensi ChromaChord: `11` dan `13`

Aplikasi acuan berhenti di `7/9` dan `7/13`, padahal kamus model LV-Chordia
punya kualitas `11` (pitch `0 2 4 5 7 10`) dan `13` (`0 2 4 5 7 9 10`). Dulu
keduanya dipaksa menjadi `7/9` / `7/13` (`typeSource: "nearest"`), sehingga
tujuh nada terdengar tapi hanya empat yang tertulis.

ChromaChord menambahkan dua tipe musikal, jadi **36 tipe** di `ChordType::ALL`:

| Tipe | Interval dari root | `typeSource` untuk kamus |
|---|---|---|
| `11` | `0 2 4 5 7 10` | `exact` |
| `13` | `0 2 4 5 7 9 10` | `exact` |

Nama tampilan: `C11`, `C13`. `7/9` dan `7/13` tetap ada supaya laporan lama
tetap terbaca. Hasilnya: **17 dari 17 bentuk kamus** kini memetakan secara
`exact`; `nearest` hanya muncul untuk himpunan nada di luar kamus. **[V]**

### 2.2 Struktur keluaran (kontrak utama)

```jsonc
{
  "version": 1,
  "audio": { "durationSec": 213.4, "sampleRate": 44100 },
  "tempo": { "bpm": 120.0, "type": "normal" },       // normal | half | double
  "meter": { "numerator": 4, "denominator": 4 },
  "key":   { "root": 9, "mode": "major", "confidence": 0.81 },
  "beats": [ 0.51, 1.02, 1.53 ],                      // detik
  "segments": [
    {
      "startSec": 0.51, "endSec": 2.04,
      "startBeat": 0, "endBeat": 3,
      "root": 9, "type": "min", "bass": null,
      "confidence": 0.93
    }
  ],
  "sections": [ { "startSec": 0.0, "endSec": 64.2, "label": "A" } ]
}
```

Skema formal: `schemas/analysis-result.schema.json`.

Aturan:

- `segments` **tidak tumpang tindih** dan menutupi seluruh durasi lagu.
- `type` memakai nama kanonik dari Lampiran A (mis. `"min7"`, `"7sus4"`).
- `bass` hanya diisi bila bass ≠ root.
- `confidence` ∈ [0,1]; bila model tidak menghasilkan probabilitas, isi `null`.
- `typeSource` ∈ `exact | nearest | no-chord | manual` mencatat asal tipe chord.
  `manual` ditulis oleh aplikasi saat pengguna menyunting chord sendiri; sejak
  itu label kamus tidak berlaku lagi dan `rawLabel` menjadi `"manual"`.

### 2.3 Encoding kode chord (opsional, untuk kompatibilitas)

Mesin asli mengemas chord menjadi satu bilangan: **[V]**

```
code = 12 * q + root          q ∈ 0..384, root ∈ 0..11
root = code % 12
```

`q` adalah indeks "bentuk chord" dan **belum diketahui** pemetaannya ke tipe
(Lampiran A). `0..4609` adalah ruang kode; hanya 3518 yang dipakai.

**Jangan** menjadikan `code` sebagai model data internal. Pakai tuple
`(root, type, bass)`. Encoding ini hanya untuk impor/ekspor atau kompatibilitas.

---

## 3. Arsitektur pipeline

```
            +---------------------------------------------------------------+
 audio ---> | S0 decode/resample  -> mono PCM 44.1 kHz                     |
            +---------------------------------------------------------------+
                    |
                    v
            +---------------------------------------------------------------+
            | S1 CQT  (window 4096, hop 1024, 84 bin)  -> |CQT|            |
            +---------------------------------------------------------------+
                    |                                   |
                    v                                   v
            +-------------------------+        +------------------------------+
            | S2 HPCP 12 bin          |        | S3 ritme: tatum, beat,       |
            | (chroma per frame)      |        | tempo, meter (4/4 | 3/4)     |
            +-------------------------+        +------------------------------+
                    |                                   |
                    +----------------+------------------+
                                     v
            +---------------------------------------------------------------+
            | S4 Features per beat-slice: 26 dim, konteks 2 frame = 52      |
            +---------------------------------------------------------------+
                                     |
                    +----------------+----------------+
                    v                                 v
            +--------------------+          +------------------------------+
            | S5 Acoustic model  |          | S6 Key model (25 kelas)      |
            | -> 3518 kelas      |          | -> key + mode                |
            +--------------------+          +------------------------------+
                    |                                 |
                    +----------------+----------------+
                                     v
            +---------------------------------------------------------------+
            | S7 HMM: log-domain, transisi berbobot fase metrik, Viterbi    |
            |      + pemilihan fase terbaik (maximum likelihood)            |
            +---------------------------------------------------------------+
                                     |
                                     v
            +---------------------------------------------------------------+
            | S8 Estimasi bass (jalur terpisah)                             |
            +---------------------------------------------------------------+
                                     |
                                     v
            +---------------------------------------------------------------+
            | S9 Segmentasi (boundary classifier) + struktur lagu           |
            +---------------------------------------------------------------+
                                     |
                                     v
            +---------------------------------------------------------------+
            | S10 Pasca-proses: simplifikasi, transpose, cache JSON         |
            +---------------------------------------------------------------+
```

Prinsip desain yang harus dipertahankan:

1. **Grid berbasis beat/tatum, bukan frame tetap.** Fitur disusun per irisan beat,
   sehingga satu vektor = satu posisi musikal. **[V]**
2. **Klasifikasi dan urutan dipisah.** Model memberi probabilitas per kelas;
   urutan waktu dipaksakan oleh HMM. **[V]**
3. **Semua di domain log.** Transisi HMM = `log(bobot)`, penjumlahan bukan perkalian. **[V]**
4. **Fase metrik adalah dimensi orde pertama**, bukan hiasan: transisi berbeda
   untuk tiap posisi dalam bar. **[V]**

---

## 4. Tahapan rinci

### S0 — Ingest **[R]**

| Item | Nilai |
|---|---|
| Input | `.wav`, `.mp3`, `.m4a`, `.aac`, `.flac` |
| Output | `FloatArray` mono, 44100 Hz, rentang −1..1 |
| Decode | `MediaExtractor` + `MediaCodec` (Android) |
| Downmix | rata-rata kanal |
| Normalisasi | bagi dengan peak absolut, hindari clip |

**Kriteria terima:** durasi keluaran ±1 % dari durasi sumber; RMS > 0 untuk audio
yang tidak senyap.

### S1 — CQT **[V untuk parameter, R untuk implementasi]**

Konstanta asli (dari `config.json`): **window 4096, hop 1024, 84 bin**.

- Rasio frekuensi per bin: 2^(1/12) (satu semitone), mulai dari sekitar C1.
- Setiap frame menghasilkan vektor 84 magnitudo.
- Implementasi: STFT + pemetaan ke bin CQT, atau CQT langsung (NSGT).
  Untuk prototipe, STFT 4096/hop 1024 dengan pemetaan semitone sudah cukup.

**Kriteria terima:** puncak spektrum untuk nada A4 (440 Hz) jatuh di bin yang
konsisten dengan bin C1 + 57 semitone.

### S2 — HPCP (chroma 12 bin) **[V untuk dimensi, I untuk detail]**

- Ringkas 84 bin CQT → 12 kelas pitch.
- Tiap kelas = jumlah energi bin yang berada di pitch class tersebut (bobot
  opsional menurut jarak ke pusat kelas).
- Normalisasi tiap frame: `v / max(v)` atau norm-L2. Pilih satu, konsisten.
- Opsional: kompresi log `log(1 + λ·v)` sebelum normalisasi.

**Kriteria terima:** untuk triad C mayor murni, tiga bin tertinggi adalah 0, 4, 7.

### S3 — Ritme: tatum, beat, tempo, meter **[V untuk meter, I untuk metode]**

Keluaran:

- `tatumTime[i]` — grid terhalus.
- `beatTime[j]` — subset tatum.
- `bpm` + `tempoType ∈ {half, normal, double}`.
- `meter ∈ {4/4, 3/4}` — **hanya dua ini** yang didukung sistem asli. **[V]**

Implementasi yang disarankan:

1. Onset envelope dari energi spectral flux.
2. Autokorelasi / comb filter untuk tempo kandidat.
3. Pilih antara `bpm`, `bpm/2`, `bpm*2` lewat skor periodisitas. **[V]** (sistem
   asli punya tiga tipe tempo ini.)
4. Beat tracking (DP) pada envelope.
5. Klasifikasi meter: bandingkan akumulasi aksen pada hipotesis 3 dan 4 ketukan.

**Kriteria terima:** pada metronom 120 BPM 4/4, `bpm` dalam ±2 %, dan jumlah beat
per bar = 4.

### S4 — Fitur per beat-slice **[V untuk 26/52, I untuk isi]**

- Setiap irisan beat menghasilkan **26 nilai**.
- Model akustik dan model key memakai **52 nilai** = dua frame berurutan
  (konteks kiri/kanan). **[V]**
- Implementasi konkret: buffer 26-dim, gabungkan frame `t-1` dan `t`. Untuk frame
  pertama, ulangi frame itu sendiri.

**Isi 26 dimensi tidak diketahui.** **[I]** Usulan komposisi (boleh diganti, yang
penting jumlahnya tetap 26 agar sesuai bentuk model):

| Rentang | Isi usulan |
|---|---|
| 0..11 | HPCP 12 bin (S2) |
| 12..23 | chroma bass (HPCP pada register rendah) |
| 24 | energi onset |
| 25 | delta energi (frame ini − frame sebelumnya) |

**Kriteria terima:** panjang vektor tepat 26; `assert` di kode, bukan asumsi.

### S5 — Model akustik **[V untuk bentuk, R untuk arsitektur]**

Bentuk asli (terverifikasi dari `.npz`):

```
input 52
  -> BatchNorm(256)
  -> Dense(256, 512)  + bias
  -> Dense(512, 3518) + bias      <-- kepala 1: 3518 kelas chord
  -> BatchNorm(256)
  -> Dense(52, 256)
  -> BatchNorm(256)
  -> Dense(256, 1009)             <-- kepala 2: 1009 kelas, makna belum diketahui
```

Catatan penting:

- **3518** = jumlah entri kamus chord. Ini kepala utama. **[V]**
- **1009** belum terpetakan ke taksonomi mana pun. **[I]** Jangan dipaksa dipakai;
  implementasi baru boleh mengabaikannya.
- Model asli bukan TFLite/ONNX. Operator ditulis tangan di C++ di atas Eigen:
  `Fc`, `BatchNorm`, `Lstm`, `NStepLstm`, `NStepBiLstm`, `NStepBiGRU`,
  `Convolution2D`, `maxpool_2d`, `Embed`, `concatenate`, `softmax`. **[V]**

**Rekomendasi implementasi [R]:** jangan menulis operator sendiri. Latih model
kecil (2–4 lapis BiLSTM/TCN) dan ekspor ke **ONNX**, jalankan dengan ONNX Runtime
Android. Bentuk I/O tetap: `[batch, 52] -> [batch, V]` dengan `V` = ukuran kamus.

**Kriteria terima:** output berupa log-probabilitas `[T, V]`, `V` = ukuran kamus,
setiap baris ter-normalisasi (`logsumexp ≈ 0`).

### S6 — Model key **[V]**

- Input 52, output **25** kelas.
- 25 = 12 mayor + 12 minor + 1 "tidak diketahui". **[I]** (pembagian ini sangat
  standar; jumlah totalnya yang terverifikasi.)
- Key dipakai untuk memilih matriks transisi HMM. **[V]**

**Kriteria terima:** untuk lagu A minor, `root = 9`, `mode = "minor"` dengan
confidence tertinggi.

### S7 — HMM dan pemilihan fase **[V]**

Inti sistem. Semua dalam log-domain.

**State:** satu state per entri kamus (`V = 3518`), atau kamus yang dipangkas ke
36 tipe × 12 root = 432 bila memakai jalur [R] tanpa model besar.

**Transisi:**

```
logA[key][i][j][phase]
```

- Tabel bobot fase **terverifikasi**:

| Meter | Bobot per fase |
|---|---|
| 4/4 | `[1, 1000, 10, 10]` |
| 3/4 | `[1, 1000, 10]` |

- Arti: pergantian chord pada fase 0 (ketukan pertama) sangat dipihakkan
  (**1000×**), fase 2 dan 3 sedang (**10×**), fase 1 hampir tidak (**1×**).
- Disimpan sebagai `log(weight)`, dijumlahkan dengan skor dasar transisi.

**Kriteria terima (uji sintetis):** beri emission yang mendukung chord berubah tiap
4 frame, dengan bobot fase di atas. Viterbi harus menempatkan perubahan pada frame
`0, 4, 8, ...`, bukan `1, 5, 9, ...`.

**Viterbi + fase:** jalankan Viterbi terpisah untuk tiap offset fase (4 hipotesis di
4/4, 3 di 3/4), lalu pilih fase dengan **total likelihood tertinggi**. **[V]**
Fungsi asli: `determineMlPhase` memanggil `estimateChordWithPhase` per fase. **[V]**

**Inisialisasi:** distribusi awal seragam atau dari beberapa frame pertama. **[R]**

### S8 — Estimasi bass **[V untuk keberadaan, I untuk metode]**

- Jalur terpisah dari chord (`estimate_bass`), dijalankan setelah Viterbi. **[V]**
- Masukan: urutan chord hasil Viterbi + fitur. Keluaran: pitch class bass per segmen.
- Implementasi [R]: dari chroma register rendah, pilih pitch class dengan energi
  maksimum yang merupakan anggota chord; bila sama dengan root, isi `bass = null`.

**Kriteria terima:** pada rekaman C/E, `root = 0`, `bass = 4`.

### S9 — Segmentasi dan struktur **[V untuk model, R untuk pemakaian]**

- Model `cseg` punya **2 keluaran** (klasifikasi biner) dan input 26. **[V]**
  Fungsi yang paling wajar: "frame ini batas segmen atau bukan". **[I]**
- Gabungkan dengan perubahan chord dari Viterbi: batas final = perubahan chord
  **atau** batas hasil classifier, lalu haluskan (buang segmen < 1 beat).
- Struktur lagu (section A/B/…) opsional; sistem asli memakai GMM/HMM. **[V]**
  Untuk versi pertama, lewati saja.

**Kriteria terima:** tidak ada segmen lebih pendek dari satu beat; jumlah segmen
stabil terhadap dua kali analisis.

### S10 — Pasca-proses **[V]**

- **Simplifikasi**: mode default hanya `Maj` dan `min`; semua tipe lain dipetakan
  ke kerabat terdekat (mis. `min7 -> min`, `7 -> Maj`). Opsi `onBass` menyalakan
  slash bass. **[V]**
- **Transpose/capo**: rentang **−7..0** semitone. **[V]** Terapkan sebagai rotasi
  root: `root' = (root + t) mod 12`. Tipe chord tidak berubah. **[V]**
- **Cache**: hasil disimpan sebagai JSON per lagu, dipakai ulang saat dibuka. **[V]**

**Kriteria terima:** transpose 0 menghasilkan output identik dengan tanpa transpose.

---

## 5. Parameter terverifikasi (ringkas)

| Parameter | Nilai | Sumber |
|---|---|---|
| CQT window / hop / bin | 4096 / 1024 / 84 | [V] config |
| HPCP | 12 bin | [V] tabel |
| Dimensi fitur per frame | 26 | [V] bobot `W(128,26)` |
| Konteks fitur | 52 (2×26) | [V] bobot `W(256,52)` |
| Kelas kepala akustik | 3518 | [V] `W(3518,256)` |
| Kelas kepala kedua | 1009 | [V] `W(1009,256)` |
| Kelas model key | 25 | [V] `W(25,256)` |
| Keluaran model segmen | 2 | [V] `W(2,256)` |
| Ukuran kamus | 3518 (subset 3506) | [V] `acdict_*.npz` |
| Ruang kode chord | 0..4609, `code = 12q+root` | [V] |
| Tipe chord valid | 35 (dari 39 deklarasi) | [V] `.rodata` |
| Meter didukung | 4/4, 3/4 | [V] |
| Bobot fase 4/4 | 1, 1000, 10, 10 | [V] `.rodata` |
| Bobot fase 3/4 | 1, 1000, 10 | [V] `.rodata` |
| Tipe tempo | half / normal / double | [V] enum |
| Transpose | −7..0 | [V] config |
| Analisis | Audio / MIDI / Sum | [V] enum |
| Mix weight | 0.78 / 0.23 | [V] config |

---

## 6. Dua jalur implementasi

### 6A. Tanpa model besar (disarankan untuk mulai)

Tidak butuh dataset berlabel maupun bobot pihak ketiga.

1. S0–S4 seperti di atas, tetapi fitur = HPCP 12 (+ bass chroma).
2. **Emission** = pencocokan template: untuk tiap `(root, type)` hitung korelasi
   antara chroma frame dan vektor template triad/seventh.
   36 tipe × 12 root = 432 kandidat.
3. **HMM** dengan bobot fase persis seperti Bagian S7.
4. S8–S10.

Kualitas: cukup baik untuk lagu pop dengan triad jelas; lemah pada inversi dan
tensi. Ini titik awal yang bisa diuji dalam hitungan hari, bukan bulan.

### 6B. Dengan model terlatih

1. Siapkan dataset chord berlabel (mis. Isophonics, RWC, Billboard, ChoCo).
2. Latih model `[52 -> V]` (BiLSTM/TCN), `V` = 432 atau 3518.
3. Ekspor ONNX, integrasikan lewat ONNX Runtime Android.
4. Latih model key `[52 -> 25]` dan segmen `[26 -> 2]` bila perlu.
5. Sisa pipeline sama.

Jangan mulai dari 6B. 6A memberi pipeline end-to-end yang bisa diukur lebih dulu.

---

## 7. Struktur modul (Android, Kotlin)

```
app/src/main/java/<pkg>/chord/
  audio/
    AudioDecoder.kt        // S0
    PcmBuffer.kt
  features/
    Cqt.kt                 // S1
    Hpcp.kt                // S2
    RhythmAnalyzer.kt      // S3: tatum, beat, tempo, meter
    FeatureAssembler.kt     // S4: 26 / 52
  model/
    AcousticModel.kt       // S5 (antarmuka)
    OnnxAcousticModel.kt   // implementasi 6B
    TemplateAcousticModel.kt // implementasi 6A
    KeyModel.kt            // S6
  hmm/
    TransitionTable.kt     // bobot fase, log-domain
    Viterbi.kt             // S7
    PhaseSelector.kt
  chord/
    ChordVocabulary.kt     // Lampiran A
    ChordNamer.kt          // root+tipe -> string
    Simplifier.kt          // S10
    BassEstimator.kt       // S8
  analysis/
    ChordAnalyzer.kt       // orkestrator, progres, cancel
    AnalysisResult.kt      // model kontrak 2.2
    ResultCache.kt         // S10
```

Antarmuka yang mengunci batas tahap:

```kotlin
interface AcousticModel {
    /** @return [T][V] log-probabilitas */
    fun logProbs(features: Array<FloatArray>): Array<FloatArray>
}

interface ChordDecoder {
    fun decode(
        logProbs: Array<FloatArray>,
        meterNumerator: Int,
        keyIndex: Int
    ): IntArray   // satu kelas per frame
}

interface RhythmAnalyzer {
    fun analyze(pcm: FloatArray, sampleRate: Int): Rhythm
}
```

Aturan: **tidak ada tahap yang memanggil UI**, dan tiap tahap punya tes sendiri.

---

## 8. Kinerja dan platform

- Batch, bukan streaming. Target: lagu 4 menit selesai < 30 detik di perangkat
  mid-range untuk jalur 6A, < 60 detik untuk 6B.
- Jalankan di coroutine/`Dispatchers.Default`; laporkan progres per tahap.
- Batas memori: jangan menyimpan seluruh CQT 84 bin × N frame sebagai float 32
  bila lagu panjang; pakai streaming per blok dan hanya simpan HPCP + fitur.
- Determinisme: hindari paralelisme yang mengubah urutan penjumlahan float.

---

## 9. Test plan dan kriteria terima

### Unit test (wajib)

| Tes | Harapan |
|---|---|
| `root = code % 12` untuk 0..4609 | selalu benar |
| Nama chord dari (root, tipe) | cocok dengan Lampiran A |
| Viterbi sintetis | memulihkan urutan yang ditanam |
| Bobot fase | perubahan chord jatuh di fase 0 |
| Transpose 0 | output identik |
| Simplifikasi | hanya `Maj`/`min` yang tersisa |

### Integration test

Siapkan 3 fixture:

1. **Sintetis**: progres `C - G - Am - F`, tiap chord 2 detik, triad sine.
   Target: ≥ 90 % segmen benar (jalur 6A).
2. **Rekaman akustik**: gitar + vokal, progres sama.
   Target: ≥ 70 % pada metrik majmin.
3. **Kasus sulit**: lagu 3/4 dan lagu dengan modulasi.
   Target: meter benar; key berubah terdeteksi.

### Metrik

- **majmin recall** (root + mayor/minor benar, abaikan tension).
- **segment boundary F1** (toleransi ±50 ms).
- **root accuracy**.

Semua tes harus jalan dengan `./gradlew test` tanpa perangkat.

---

## 10. Milestone

| # | Keluaran | Selesai bila |
|---|---|---|
| 1 | S0–S2 + HPCP | chroma benar untuk triad sintetis |
| 2 | S3 ritme | BPM ±2 %, meter benar pada fixture |
| 3 | S4 + emission 6A | matriks skor 432 kandidat per frame |
| 4 | S7 HMM | Viterbi sintetis lulus; output segmen |
| 5 | S8–S10 + JSON | skema valid, cache jalan |
| 6 | Model 6B | metrik pada fixture 2 meningkat |

Milestone 1–5 sudah menghasilkan aplikasi yang berguna. Jangan menunda ke model
besar.

---

## 11. Lampiran A — 39 tipe chord

`base`/`acc`/`num` adalah metadata penamaan dari tabel native: chord ditampilkan
sebagai `base` dengan accidental (`1 = sharp`, `2 = flat`) pada derajat `num`.
`valid = 0` berarti tipe itu tidak didukung mesin asli. **[V]**

| # | Nama | base | acc | num | valid |
|---|---|---|---|---|---|
| 0 | Maj | 0 | 0 | 0 | 1 |
| 1 | Maj6 | 1 | 0 | 0 | 1 |
| 2 | Maj7 | 2 | 0 | 0 | 1 |
| 3 | Maj7#11 | 2 | 1 | 11 | 1 |
| 4 | MajAdd9 | 4 | 0 | 0 | 1 |
| 5 | Maj9 | 2 | 0 | 9 | 1 |
| 6 | 6/9 | 1 | 0 | 9 | 1 |
| 7 | aug | 7 | 0 | 0 | 1 |
| 8 | min | 8 | 0 | 0 | 1 |
| 9 | min6 | 9 | 0 | 0 | 1 |
| 10 | min7 | 10 | 0 | 0 | 1 |
| 11 | min7b5 | 10 | 2 | 5 | 1 |
| 12 | minAdd9 | 12 | 0 | 0 | 1 |
| 13 | min9 | 10 | 0 | 9 | 1 |
| 14 | min11 | 10 | 0 | 11 | 1 |
| 15 | minMaj7 | 15 | 0 | 0 | 1 |
| 16 | minMaj9 | 15 | 0 | 9 | 1 |
| 17 | dim | 17 | 0 | 0 | 1 |
| 18 | dim7 | 18 | 0 | 0 | 1 |
| 19 | 7 | 19 | 0 | 0 | 1 |
| 20 | 7sus4 | 20 | 0 | 0 | 1 |
| 21 | 7b5 | 19 | 2 | 5 | 1 |
| 22 | 7/9 | 19 | 0 | 9 | 1 |
| 23 | 7#11 | 19 | 1 | 11 | 1 |
| 24 | 7/13 | 19 | 0 | 13 | 1 |
| 25 | 7b9 | 19 | 2 | 9 | 1 |
| 26 | 7b13 | 19 | 2 | 13 | 1 |
| 27 | 7#9 | 19 | 1 | 9 | 1 |
| 28 | Maj7aug | 28 | 0 | 0 | 1 |
| 29 | 7aug | 29 | 0 | 0 | 1 |
| 30 | 1+8 | 30 | 0 | 0 | 1 |
| 31 | 1+5 | 31 | 0 | 0 | 1 |
| 32 | sus4 | 32 | 0 | 0 | 1 |
| 33 | 1+2+5 | 33 | 0 | 0 | 1 |
| 34 | CC | 34 | 0 | 0 | 1 |
| 35 | Asterisk | — | — | — | 0 |
| 36 | Maj7b5 | — | — | — | 0 |
| 37 | Majb5 | — | — | — | 0 |
| 38 | minMaj7b5 | — | — | — | 0 |

Catatan: `CC` (34) adalah penanda Crowd Chord di aplikasi asli, bukan chord
musikal. Jangan dipakai. **[V]**

`11` dan `13` **tidak ada** di tabel aplikasi asli di atas; keduanya tambahan
ChromaChord (lihat Bagian 2.1a) dan hanya muncul dari kamus model.

---

## 12. Lampiran B — Kontrak JSON

Lihat `schemas/analysis-result.schema.json`. Dokumen itu adalah **sumber
kebenaran** untuk bentuk output; bila bertentangan dengan Bagian 2.2, skema menang.

---

## 13. Lampiran C — Glosarium

| Istilah | Arti |
|---|---|
| HPCP | Harmonic Pitch Class Profile; chroma 12 dimensi |
| CQT | Constant-Q Transform; resolusi logaritmik |
| Tatum | grid waktu terhalus, sub-beat |
| Fase metrik | posisi dalam bar (0..3 untuk 4/4) |
| Emission | skor kesesuaian state dengan frame |
| Viterbi | DP untuk urutan state paling mungkin |
| majmin | metrik evaluasi: hanya root + mayor/minor |

---

## 14. Yang **tidak** boleh dilakukan

1. Menyalin kode, tabel, atau bobot dari APK apa pun ke dalam repo ini.
2. Mengklaim hasil sebagai aplikasi acuan atau merek pihak ketiga.
3. Menghardcode 385 blok kode `q` sebagai taksonomi tanpa verifikasi.
4. Memakai `code = 12q + root` sebagai model data internal (lihat 2.3).
5. Mengabaikan `N.C.` (127) — audio senyap harus menghasilkan `N.C.`.

---

## 15. Ringkasan untuk agent

Jika hanya satu paragraf yang dibaca:

> Bangun pipeline offline: decode → CQT → chroma 12 → grid beat/tatum + meter
> (hanya 4/4 dan 3/4) → vektor fitur 26 (konteks 52) → skor chord per kelas →
> HMM log-domain dengan transisi berbobot fase `[1,1000,10,10]` (4/4) yang
> di-Viterbi per fase lalu dipilih lewat likelihood → estimasi bass → segmentasi →
> simplifikasi ke Maj/min → JSON. Mulai dari jalur template matching (6A), bukan
> model besar.
