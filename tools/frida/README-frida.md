# Instrumen Frida untuk analisis native

Dua berkas:

| Berkas | Fungsi |
|---|---|
| `hooks.js` | skrip Frida: memasang hook pada pustaka native aplikasi target |
| `analyze-log.ps1` | mengolah log JSONL menjadi tabel (termasuk peta `q → tipe chord`) |

Tujuannya menjawab tiga hal yang tidak bisa dipastikan dari analisis statis:

1. Apakah `root = code % 12` benar-benar berlaku saat runtime.
2. **`q = code / 12` itu sebenarnya tipe chord apa** (relasi ke `CIChordType` 0..38).
3. Apakah indeks keluaran DNN memang kunci `index → code` pada `DictParser`.

---

## 1. Prasyarat

- Perangkat **root** dengan `frida-server` yang cocok arsitekturnya (arm64-v8a).
- Frida CLI di PC: `pip install frida-tools`.
- APK target versi **2.3.9.0** (sudah terpasang di perangkat).
- APK ini **release** (tidak `debuggable`), jadi pakai `frida-server`, bukan
  `frida --realm` atau repack gadget (kecuali memang mau repack).

Pasang `frida-server`:

```bash
adb push frida-server /data/local/tmp/
adb shell "su -c 'chmod 755 /data/local/tmp/frida-server'"
adb shell "su -c '/data/local/tmp/frida-server &'"
frida-ps -U | head
```

---

## 2. Menjalankan

Ganti `$PKG` dengan package APK target (`adb shell pm list packages` kalau lupa).
Cara paling bersih — spawn, tangkap dari awal:

```bash
frida -U -f $PKG -l hooks.js --no-pause
```

Atau tempel ke aplikasi yang sudah jalan:

```bash
frida -U $PKG -l hooks.js
```

Setelah itu **lakukan satu analisis lagu** (Analyze). Log mengalir di console dan
ikut ditulis ke `/sdcard/Download/ct-hooks.jsonl`.

Ambil hasilnya:

```bash
adb pull /sdcard/Download/ct-hooks.jsonl
```

> Jika `new File()` gagal (izin storage), skrip tetap jalan dan hanya menulis ke
> console. `frida ... -o log.txt` bisa dipakai untuk menyimpan console.

---

## 3. Membaca hasil

```powershell
powershell -ExecutionPolicy Bypass -File tools\frida\analyze-log.ps1 -Log .\ct-hooks.jsonl
```

Yang dicetak:

| Bagian | Arti |
|---|---|
| ringkasan | jumlah baris per jenis event |
| kamus runtime | apakah `DictParser` memang memuat `acdict_full.npz` berurutan |
| meter | birama hasil `analyzeMeter` |
| kecocokan root | **harus 100% cocok** kalau `root = code % 12` benar |
| `q → tipe` | tabel inti: untuk tiap `q`, tipe `CIChordType` yang dipakai |
| transisi HMM | bobot fase yang sebenarnya |
| tipe yang dibaca UI | dari konstruktor `AnalyzedChordDataWrapper` |

### Tanda keberhasilan

- `cocok dengan acdict_full.npz (urutan sama): True`
  → membuktikan `getId(i)` = elemen ke-`i` kamus, dan indeks DNN memang kunci kamus.
- `kecocokan root ... cocok N / beda 0`
  → membuktikan `root = code % 12` di jalur produksi.
- Kolom `tipe` pada tabel `q → tipe`
  → inilah jawaban untuk pertanyaan yang masih terbuka di `ANALYSIS-native.md`.

### Kalau `q → tipe` kosong

Berarti jumlah state Viterbi dan jumlah `chord.beat` tidak sejajar (mis. analysis
dibatalkan, atau beat dihitung per tatum). Yang bisa dilakukan:

1. Analisis ulang satu lagu pendek tanpa interaksi lain.
2. Bandingkan `viterbi.n` dengan jumlah `chord.beat`.
3. Kalau perlu, matikan `logDictGetId`/`logRootData` supaya log tidak terpotong
   batas baris (`CFG.maxLines`).

---

## 4. Tombol di dalam skrip (`CFG`)

| Kunci | Default | Guna |
|---|---|---|
| `outFile` | `/sdcard/Download/ct-hooks.jsonl` | lokasi log |
| `maxLines` | 300000 | pengaman ukuran log |
| `dumpDict` | `true` | dump `index → code` sekali |
| `dictProbe` | 3518 | **jangan dinaikkan**: memprobe di luar ukuran map menyisipkan kunci baru |
| `logDictGetId` | 4000 | batas baris `getId` |
| `logRootData` | 2000 | batas baris `getChordRootData` / `getChordTypeData` |
| `logViterbi` | `true` | dump state HMM |
| `logTransitions` | `true` | bobot transisi (di-dedup) |
| `logMidi` | `true` | hanya relevan untuk Analyze MIDI |
| `logWrappers` | `true` | tipe chord yang dibaca UI |

---

## 5. Catatan teknis (kenapa hook ini aman)

- Semua target adalah **export** di `.dynsym`, jadi `Interceptor.attach` memakai
  nama mangled tanpa perlu menghitung alamat manual.
- `DictParser::getId` hanya dibaca; pemanggilan borongan saat dump dibatasi ke
  3518 indeks yang memang ada, sehingga `std::map` tidak berubah dan
  `getLastId()` tetap mengembalikan `4609`.
- `OfflineHmm::getNumData()` dan `getMLIndexAt()` adalah getter murni (8 dan 12
  byte), aman dipanggil dari `onLeave` Viterbi lewat `NativeFunction`.
- `AnalyzedInfo::setAccelChordData` menerima struct `AnalyzedChordData` **by value**
  (0x38 byte → dikirim lewat memori), jadi `args[1]` adalah pointer valid selama
  `onEnter`.

---

## 6. Kalau simbol gagal dipasang

Skrip mencetak daftar `gagal`. Kemungkinan penyebab:

1. **Versi APK berbeda.** Nama mangled berubah kalau signature berubah. Ambil ulang
   dengan `rabin2 -E` lalu sesuaikan `SYM`.
2. **LTO mengubah nama.** Beberapa fungsi internal bisa hilang dari `.dynsym`;
   sebagai gantinya pakai `mod.base.add(offset)` dengan offset dari
   `ANALYSIS-native.md`.
3. **Modul belum termuat** saat skrip jalan. Skrip menunggu lewat `setInterval`
   (100 ms), jadi ini seharusnya tertangani.

---

## 7. Batasan

- Tidak ada hook pada `AccelDnn_alm::operator()` karena parameternya
  `Eigen::Tensor` **by value** (ABI tidak ramah untuk `Interceptor`). Kalau perlu
  keluaran mentah DNN, lebih baik hook `DictParser::getId` (indeks yang masuk) —
  itulah indeks pemenang argmax.
- Skrip tidak mengubah perilaku aplikasi; semua hook bersifat observasi.
