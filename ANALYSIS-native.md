# Chord Tracker — Analisis Native (`libChordTracker.so`)

Dokumen ini melanjutkan `README.md` dan analisis Java. Fokus: hasil *static reverse
engineering* atas `app/src/main/jniLibs/arm64-v8a/libChordTracker.so`.

Konvensi penandaan:

- **[FAKTA]** — langsung terbaca dari bytecode/data di APK (disassembly, tabel `.rodata`, isi `.npz`).
- **[HIPOTESIS]** — inferensi yang masuk akal tetapi belum diverifikasi runtime.

Semua alamat di bawah adalah **vaddr** (alamat virtual hasil `rabin2 -E`, kolom kedua).
Catatan: `rabin2 -E` mencetak `paddr` lalu `vaddr`; di `.text` berlaku `vaddr = paddr + 0x4000`.
Menggunakan kolom pertama akan menghasilkan disassembly yang salah.

---

## 1. Identitas berkas

| Properti | Nilai |
|---|---|
| Format | ELF64, AArch64, PIE (`ET_DYN`) |
| Toolchain | Android clang 18.0.1 + LLD 18.0.1 |
| Static symtab | di-strip (`lsyms = false`) |
| Export / dynsym | ± 7.639 entri (nama C++ ter-mangle tetap ada) |
| `.text` | vaddr `0x3130c0`, size `0x3dd444` |
| `.rodata` | vaddr `0x182860`, size `0x1161e4` |
| `.data` | vaddr `0x72d658` |
| `.bss` | vaddr `0x731f10` |
| Build ID | `.note.gnu.build-id` ada |

Karena binary dioptimasi dengan BOLT/LTO, sebagian fungsi terpecah menjadi blok yang
tidak berurutan sehingga `pdf` (analisis fungsi otomatis) sering salah batas. Pendekatan
yang dipakai: ukuran fungsi dari tabel export + `pD`, lalu resolusi manual `bl` → PLT →
GOT → relocation.

Komponen pihak ketiga yang terkonfirmasi ada di dalam `.so`:
MAHA / `maha::` (mesin analisis chord), `Hpcp::CHpcp` (chroma), `MzMir` (beat phase),
`STELA` (music style recommender), `cchord::` (jaringan saraf), `ysyn::`/`yeff::`
(sintesis & efek), chromaprint (fingerprint Crowd Chord), `AMediaCodec` (decode).

---

## 2. Temuan inti: bagaimana chord "dikodekan"

### 2.1 Skema `id = 12 * q + root`  **[FAKTA]**

Fungsi `getChordRootData(int code, int w1, int w2, int transpose)`
(vaddr `0x412728`) melakukan:

```
root = (code + transpose) mod 12      ; normalisasi modulo-12 (magic 0xaaaaaaab)
```

Bukti: instruksi `adds w8, w3, w0` lalu pembagian dengan konstanta `12`
(`mov w10, 0xaaab; movk w10, 0xaaaa, lsl 16` → `0xaaaaaaab`, pola modulo-12),
dan hasil dikembalikan sebagai `root | accidental << 32`.

Konsekuensinya:

- **`root = code % 12`** — 12 pitch class, persis.
- **`q = code / 12`** — indeks "bentuk chord" (bukan root).

### 2.2 Tabel ejaan (accidental)  **[FAKTA]**

`getChordRootData` mengambil nilai `0/1/2` (natural / sharp / flat) dari tabel
12×12 `int32` di `.rodata:0x214448`. Baris dipilih lewat dua tabel permutasi
12 entri:

| Alamat | Isi (12 × int32) |
|---|---|
| `0x2143e8` | 6, 1, 8, 3, 10, 5, 0, 7, 2, 9, 4, 11 |
| `0x214418` | 3, 10, 5, 0, 7, 2, 9, 4, 11, 6, 1, 8 |

Pemilihan baris ditentukan oleh `w2 == 0`. Artinya ada **dua mode ejaan**
(mis. sharps vs flats, atau "chord root" vs "bass note"), dan keduanya memakai
permutasi circle-of-fifths yang sama. **[HIPOTESIS]** parameter `w2` adalah flag
"prefer flat".

### 2.3 Tabel 39 tipe chord  **[FAKTA]**

`getChordTypeData(int type, bool flag)` (vaddr `0x4128a0`):

- `type > 0x26` (38) → kembalikan nol.
- `type == 0 && flag` → kembalikan nol (tipe 0 bisa dinonaktifkan).
- Selain itu ambil record 16 byte dari `.rodata:0x214748` (array `CIChordTypeData`).

Isi awal tabel (int32 per field, 4 field per record):

```
[0] {1, 0, 0, 0}    -> valid=1, baseType=0,  accidental=0,  number=0
[1] {1, 1, 0, 0}
[2] {1, 2, 0, 0}
[3] {1, 2, 1, 11}
```

Cocok dengan `CIChordTypeData` di Java (`ChordDefine.java`), yaitu
`{valid, baseType, accidental, number}`.

### 2.4 Konversi ke Java  **[FAKTA]**

- `nativeGetChordRoot` (`0x35da88`) dan `nativeGetChordRootWithoutTranspose`
  (`0x35dacc`) membaca `ChordInfoWrapper::transpose()` (`0x413844`, hanya `ret`)
  dan `ChordInfoWrapper::getCapoTranspose()`, menjumlahkannya, lalu memanggil
  `getChordRootData(code, 0, 0, ±sum)`.
- Artinya **transpose/capo diterapkan murni sebagai rotasi pitch class**, bukan
  perubahan bentuk chord.
- `getChordRootDataFromExChordRoot` (`0x412708`, 32 byte) menangani kasus
  "extended chord root" (mis. `C/E`, `N.C.`).

### 2.5 Pointer fungsi global untuk konversi  **[FAKTA]**

`AnalyzedChordData::rootData()` (`0x3cf1cc`) dan
`AnalyzedChordData::onBassDataForMIDI()` (`0x3cf438`) **tidak** menghitung sendiri.
Keduanya memanggil lewat pointer global:

| Global | Isi |
|---|---|
| `0x71e310` | guard (byte) |
| `0x71e318` | pointer konverter `rootData` |
| `0x71e320` | pointer konverter `onBassData` |

Pointer ini diisi saat inisialisasi aplikasi. Relokasi di `.data.rel.ro` mengarah ke
`getChordRootData` dan `convertJavaCIChordRootData` (`.data.rel.ro` `0x72e858` /
`0x72e860` → `0x1d4606` / `0x1b2d2c`). Jadi **pemetaan `code → (root, type, bass)`
final memang lewat tabel di atas**, bukan lewat logika tersembunyi.

### 2.6 MIDI note → pitch class  **[FAKTA]**

`AnalyzedChordData::setupMidiChordData(uint8, uint8, uint8, uint8)` (`0x3cf03c`):

```
pc = table[note & 0xf] + (note >> 4) - 3      ; table @ 0x209be0 = [0,0,1,1,2,2,3,3]
if pc >= 12: pc -= 12
```

Tabel `[0,0,1,1,2,2,3,3]` adalah konversi nomor oktaf → jumlah semitone
(C=0, C#=1, D=2, …), lalu `(note >> 4) - 3` menambahkan oktaf relatif terhadap C3.
Field hasil disimpan di offset `+8, +0xc, +0x10, +0x14, +0x18, +0x1c, +0x20, +0x24, +0x28, +0x30`.

### 2.7 Layout `AnalyzedChordData`  **[FAKTA]**

`AnalyzedInfo::setAccelChordData(AnalyzedChordData, int)` (vaddr `0x3d21c4`)
membongkar struct itu secara eksplisit:

```asm
ldp  w20, w19, [x1, 8]    ; w20 = +0x08, w19 = +0x0c
ldr  w21,     [x1, 0x10]  ; w21 = +0x10
bl   ChordData::setRoot(w20)
bl   ChordData::setType(w19)
bl   ChordData::setOnBass(w21)
```

Jadi layout yang terkonfirmasi:

| Offset | Isi |
|---|---|
| `+0x08` | root (`CIChordRoot`, pitch class 0..11) |
| `+0x0c` | type (`CIChordType`, 0..38) |
| `+0x10` | onBass (`CIChordRoot`) |
| `+0x20` | accidental (0/1/2) — dibaca `rootData()` sebagai override |

Ini penting: **tipe chord bukan diturunkan dari kode**, melainkan field tersendiri
yang sudah terisi sebelum `setAccelChordData` dipanggil. Titik konversi
`kode → (root, type, bass)` karena itu berada di antara keluaran MAHA dan
pemanggilan fungsi ini — dan itulah yang divalidasi oleh hook Frida
(`tools/frida/chordtracker-hooks.js`).


---

## 3. Kamus label DNN (`acdict_*.npz`)

### 3.1 Isi berkas  **[FAKTA]**

Ketiga berkas (`acdict_full.npz`, `acdict_om.npz`, `decode_dict.npz`) berisi satu
array `int64` bernama `x`. Tidak ada metadata lain.

| Berkas | Jumlah | Rentang | Sifat |
|---|---|---|---|
| `acdict_full` | 3.518 | 0 – 4.609 | strictly increasing |
| `acdict_om` | 3.506 | 0 – 4.609 | **subset** `full` |
| `decode_dict` | 3.518 | 0 – 4.609 | **himpunan sama** dengan `full` |

- `full` − `om` = tepat **12 kode**: `94, 479, 864, 1237, 1622, 2007, 2392, 2777, 3162, 3547, 3932, 4317`.
- 12 kode itu punya **residu mod 12 lengkap 0..11** (satu per pitch class) dan berada
  di blok `q = 7, 39, 72, 103, 135, 167, 199, 231, 263, 295, 327, 359`.
- Dari 0..4.609 hanya **3.518** yang terpakai (1.092 kode kosong).

### 3.2 Struktur blok  **[FAKTA]**

- `q = code / 12` menempati **seluruh** nilai `0..384` → tepat **385 blok**, tanpa lubang.
- 123 blok berisi 12 root lengkap; sisanya parsial (2–11 root).
- Distribusi jumlah root per blok: 2:3, 3:14, 4:15, 5:14, 6:23, 7:38, 8:47, 9:42, 10:20, 11:46, 12:123.
- 366 kode berada di `q < 39`, yaitu relevan dengan 39 tipe chord UI.

**[HIPOTESIS]** Blok parsial terjadi karena kode dengan bentuk yang secara teori
identik (enharmonik/duplikat) tidak didaftarkan dua kali, sehingga tiap `q`
adalah "bentuk chord" dan `root` hanya rotasi. Blok `q ≥ 39` kemungkinan besar
adalah varian lanjutan (slash bass / tension / inversi) yang dipakai model
akustik tetapi dipetakan ke tipe dasar saat tampil di UI.

### 3.3 `DictParser`  **[FAKTA]**

| Simbol | vaddr | Peran |
|---|---|---|
| `cchord::DictParser::DictParser(std::string const&)` | `0x57d9cc` | memuat npz, membangun `std::map<int,int>` |
| `cchord::DictParser::getId(int)` | `0x57dfc8` | lookup index → id; **menyisipkan nilai 0** bila kunci tidak ada |
| `cchord::DictParser::getLastId()` | `0x57e0b0` | lookup kunci `size-1` → `4609` |

Detail ctor: membaca array `"x"` dari npz, lalu untuk setiap elemen membuat node
`std::map` 40 byte dengan payload di `node+0x20` (pasangan index → chord id).

Detail `getId`: traversal pohon RB; jika tidak ditemukan, alokasi node baru dengan
`stp w20, wzr, [x0, 0x1c]` → nilai default **0**. Implikasi penting:

> Setiap indeks keluaran DNN yang tidak ada di kamus akan dipetakan ke chord id **0**
> (bukan error). Chord id 0 sendiri = `q=0, root=0`.

`getLastId()` mengembalikan `4609`, yaitu kode terakhir di kamus `full`.

---

## 4. Model jaringan saraf

### 4.1 Mesin inferensi  **[FAKTA]**

Tidak ada TFLite / ONNX / NNAPI. `cchord::Numeric` mengimplementasikan operator
sendiri di atas Eigen:

`Fc`, `BatchNorm`, `Lstm`, `NStepLstm`, `NStepBiLstm`, `NStepBiGRU`,
`Convolution2D`, `maxpool_2d`, `Embed`, `concatenate`, `softmax`, `padImage`, `asMatrix`.

Bobot dibaca langsung dari `.npz` (lewat `cnpy::NpyArray`, terlihat di signature
`NStepLstm(int, std::map<std::string, cnpy::NpyArray>, std::string)`).

### 4.2 Bentuk layer  **[FAKTA]**

`acmodel_alm.npz` — model akustik (urutan entri = urutan pemakaian):

```
BN(256)                                   beta, gamma, avg_mean, N, avg_var
Fc  W(256,512) b(256)
Fc  W(3518,256) b(3518)                   <-- kepala klasifikasi 3518 kelas
BN(256)
Fc  W(256,52) b(256)
BN(256)
Fc  W(1009,256)                           <-- kepala kedua, 1009 kelas
```

`decode_model.npz` — 6 lapis FC 128, ditambah:

```
W(128,26)  input   (26 = dimensi fitur per frame)
W(3518,256) head
```

`cseg_model.npz` — stack 128 yang sama:

```
W(128,26) input
W(2,256) + b(2)   head  -> klasifikasi biner (segment boundary?)
```

`ksig_model1.npz` — deteksi key signature:

```
W(128,52) input  (52 = 2 x 26, konteks dua frame)
W(25,256) + b(25) head  -> 25 kelas key (12 mayor + 12 minor + 1 "unknown")
```

**[FAKTA]** Dimensi fitur: **26** per frame; model akustik & ksig memakai **52**
(dua frame berurutan sebagai konteks).

### 4.3 `FeatureExtractor`  **[FAKTA]**

- `cchord::FeatureExtractor::createFeatures(std::vector<float>&, std::vector<int>&,
  std::vector<int>&, Eigen::Tensor<float,2>, Eigen::Tensor<int,1>, int, int)`
  (`0x5b6ff8`) — merakit tensor fitur.
- `cchord::FeatureExtractor::shiftVec(std::vector<float>&, int)` (`0x5b7ac8`) —
  pergeseran vektor (dipakai untuk konteks 26 → 52 dan augmentasi waktu).
- `cchord::AccelDnn_alm::operator()(Eigen::Tensor<float,2>, Eigen::Tensor<int,1>)`
  (`0x5854f8`) — inferensi batch: banyak `memcpy` + alokasi Eigen, tanpa operator
  khusus lain.
- `cchord::AccelDnn_alm` ctor (`0x581ad4`, 14.884 byte) — memuat semua bobot;
  string literal `l_`, `/W`, `/b`, `x` berulang menandakan pola nama array npz.

**[HIPOTESIS]** Kepala 3.518 kelas = kamus `acdict_full`; kepala 1.009 kelas =
ruang label yang lebih kecil (mungkin `om` versi lain, atau kelas bas/augmentasi).
1.009 belum berhasil dipetakan ke kamus mana pun.

---

## 5. Pipeline MAHA (estimasi chord)

### 5.1 `MahaOffline::estimate()` (`0x5da06c`)  **[FAKTA]**

Urutan pemanggilan yang ter-resolusi:

```
analyzeMeter(int&, int&)                                      0x5dba74
instantiateHmm(Hpcp::CHpcp::FeatureType, string, int)         0x5d8fdc
BeatSliceFeatureGenerator::getSpectrumSequence(...)           0x5ccd58
MzMir::BeatPhaseIdentifier::BeatPhaseIdentifier()             0x5eba7c
PathManager::getSettingsRootPath
...::loadPath(...)
...::setArray(Eigen::Array)
MzMir::BeatPhaseIdentifier::getBeatPhaseOffset()              0x5ebe08
estimateChordWithPhase(int, int, int*, MahaEstParam*)         0x5dac6c
determineMlPhase(int, int, int, int*, MahaEstParam*)          0x5db8bc
segment_data(unsigned, unsigned)                              0x5daf88
```

Catatan: `setDnnBeatPhaseIdentifier(bool)` (`0x5d8a6c`) mengaktifkan jalur
`MzMir::BeatPhaseIdentifier`. Dengan `config.json` berisi
`"beat_phase_estimator": "chord"`, jalur `MzMir` (yang memuat path setting dari
disk) kemungkinan dilewati. **[HIPOTESIS]**

### 5.2 `analyzeMeter(int&, int&)` (`0x5dba74`)  **[FAKTA]**

```
BeatSliceFeatureGenerator::getFeatureSequence(..., FeatureType, uint, uint,
                                              t_smoothingMode, int)
BeatMeterAnalyzer::BeatMeterAnalyzer(int)          0x5e1524
Eigen::PlainObjectBase<Array<double,-1,-1>>::resize(long,long)
BeatMeterAnalyzer::setTatumTolerance(float)
BeatMeterAnalyzer::setPrior(Eigen::Array<double,-1,-1> const&)
BeatMeterAnalyzer::analyze(std::vector<ublas::vector<double>> const&)
BeatMeterAnalyzer::getEstimate(int&, int&)         0x5e2040
```

`getEstimate` mengembalikan `(numerator, denominator)` tanda birama → hanya
**4/4** dan **3/4** yang dipakai (konsisten dengan `MRACATimeSignature` di Java).

### 5.3 `instantiateHmm(...)` (`0x5d8fdc`)  **[FAKTA]**

```
MahaPlainTextResourceStreamReader::MahaPlainTextResourceStreamReader()
MahaPlainTextFileStreamReader::MahaPlainTextFileStreamReader(string, string)
MahaHmmPlainTextFactory::MahaHmmPlainTextFactory(
    IMahaPlainTextStreamReader*,
    boost::shared_ptr<IMahaHmm> (*)(int,int,void*),
    void*)
boost::detail::shared_count::shared_count<MahaHmm>(MahaHmm*)
```

Jadi objek HMM dibangun oleh **factory** dengan callback pembuat
`shared_ptr<IMahaHmm>`; pembacaan model teks (`readChordHMM`
`0x5e7414`, `getChordLabelLists` `0x5e7e2c`, `getStreamForChordGmm` `0x5e8e5c`)
terjadi di balik callback itu, bukan langsung di `instantiateHmm`.

### 5.4 `estimateChordWithPhase(...)` (`0x5dac6c`)  **[FAKTA]**

```
MahaHmm::getHmmMutable()                      -> OfflineHmm via __dynamic_cast
segment_data(unsigned, unsigned)              0x5daf88
OfflineHmm::getNumData()
OfflineHmm::viterbi()
vector<int>::__append(size_t)
vector<float>::__append(size_t)
estimate_bass(std::vector<int>&, OfflineHmm const*)
OfflineHmm::getMLIndexAt(int)
BeatSliceFeatureGenerator::getBeatSecAt(int)
OfflineHmm::getTerminalCondition(int&, int&, int&)
```

Artinya: **Viterbi dijalankan per fase metrik**, lalu `estimate_bass` menambahkan
jalur bas terpisah, dan `getTerminalCondition` menutup segmen.

### 5.5 `determineMlPhase(...)` (`0x5db8bc`, 440 byte)  **[FAKTA]**

Memanggil `estimateChordWithPhase` berulang untuk setiap kandidat fase, membandingkan
skor, dan memilih fase dengan likelihood terbaik (`ML` = maximum likelihood).

### 5.6 Transisi HMM  **[FAKTA]**

`maha::OfflineHmm::setChordTransitionInKeyC(int i, int j, int k, int meter, double w)`
(vaddr `0x5de3b4`):

- `[this + 0x50] == 3` → **3 fase**, selain itu **4 fase**.
- Bobot fase dibaca dari `.rodata`:

| Alamat | Isi |
|---|---|
| `0x21db90` | `{1.0, 1000.0, 10.0}` (meter 3) |
| `0x209bc0` | `{1.0, 1000.0, 10.0, 10.0}` (meter 4) |

- Nilai disimpan sebagai `log(weight)` di node `std::list` 24 byte
  (payload `{arg3, log(weight)}`), per pasangan `(i, j, fase)`.

Arti fisis: **bobot 1000×** pada satu fase → model sangat memihak pergantian chord
tepat di titik tertentu dalam bar (mis. ketukan 1), dan **10×** pada fase sekunder
(ketukan 3). Ini menjelaskan kenapa chord jarang berubah di tengah ketukan lemah.

---

## 6. Pipeline lain yang terkonfirmasi

| Tahap | Bukti |
|---|---|
| Decode audio | `AMediaCodec` (import), `AudioFileFormatChecker::isWavExtension` |
| Fingerprint Crowd Chord | simbol chromaprint di dalam `.so`; hanya untuk upload, bukan deteksi |
| Koreksi pasca-HMM | `cchord::AutoCorrector` (`0x573c60` `initV2`, `0x572514` `decoder`) |
| Fitur beat-slice | `maha::BeatSliceFeatureGenerator` (`0x5ccd58` `getFeatureSequence`, `0x5ccd58`/`getSpectrumSequence`) |
| Key signature | `ksig_model1.npz` (25 kelas) + `AnalyzedInfo::setAccelChordData` |
| Style recommend | `STELA::MusicStyleRecommender::Impl::loadParameterFiles` |
| Simplifikasi chord | Java `ChordSimplifier` (−7…0) + `SimplificationData::getUseOnBass` (`0x3bb574`) |

---

## 7. Yang masih belum terjawab

1. **Arti semantik `q ∈ 0..384`.** Terbukti `root = code % 12`, tetapi `q` belum
   terpetakan ke `(tipe, bas, varian)`. `q < 39` berkorelasi dengan 39 tipe UI,
   namun blok parsial (root tidak lengkap) menunjukkan ada aturan penyaringan yang
   belum diketahui. **Jalur penyelesaian:** jalankan `tools/frida` lalu baca tabel
   `q → tipe` dari `analyze-log.ps1`.
2. **Kepala 1.009 kelas** pada `acmodel_alm.npz` — tidak cocok dengan kamus mana pun
   yang ada di aset.
3. **Komposisi 26 dimensi fitur** — jumlahnya pasti, tetapi isi per dimensi
   (HPCP 12? bass chroma? onset? meter?) belum dipastikan.
4. **Rumus `estimate_bass`** — fungsinya teridentifikasi, isinya belum dibaca tuntas.
5. **Validasi runtime** — tidak ada perangkat terhubung (`adb devices` kosong),
   sehingga hook Frida dan eksperimen output JSON belum bisa dilakukan.

---

## 8. Cara mereproduksi

```powershell
$r2  = "C:\Users\Arma Rizki\tools\radare2\radare2-6.2.6-w64\bin"
$so  = "C:\Users\Arma Rizki\AndroidStudioProjects\ChordTrackerDecompiled\app\src\main\jniLibs\arm64-v8a\libChordTracker.so"

# daftar export (kolom 2 = vaddr)
& "$r2\rabin2.exe" -E $so

# disassembly dengan batas pasti
& "$r2\radare2.exe" -q -e scr.color=0 -e bin.relocs.apply=true -c "s 0x412728; pD 228" $so
```

Helper yang dipakai:

- `%TEMP%\opencode\resolve_calls.ps1` — memetakan setiap `bl` ke nama simbol asli
  (menembus PLT → GOT → relocation).
- `%TEMP%\opencode\dict_analysis2.ps1` / `dict_analysis3.ps1` — membaca npz int64
  tanpa Python dan menghitung struktur blok kamus.

### Validasi runtime (Frida)

Tersedia di `tools/frida/`:

| Berkas | Isi |
|---|---|
| `chordtracker-hooks.js` | hook pada `DictParser`, `OfflineHmm`, `AnalyzedInfo`, konversi kode→root |
| `analyze-log.ps1` | pengolah JSONL → tabel `q → tipe`, cek `root = code % 12` |
| `README-frida.md` | cara pasang `frida-server`, menjalankan, dan membaca hasil |

```bash
frida -U -f jp.co.yamaha.emi.chordtracker -l tools/frida/chordtracker-hooks.js --no-pause
# lakukan satu Analyze, lalu:
adb pull /sdcard/Download/ct-hooks.jsonl
powershell -ExecutionPolicy Bypass -File tools\frida\analyze-log.ps1 -Log .\ct-hooks.jsonl
```

