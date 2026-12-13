# Kebijakan Privasi ChromaChord

Terakhir diperbarui: 14 Desember 2026

ChromaChord adalah aplikasi Android yang mengenali akor dari berkas audio dan
menampilkannya sebagai bagan akor. Kebijakan ini menjelaskan data apa yang
disentuh aplikasi, dan yang lebih penting, apa yang **tidak** disentuhnya.

## Ringkasan

**ChromaChord tidak mengumpulkan data apa pun.** Aplikasi ini tidak memiliki izin
internet, sehingga secara teknis tidak dapat mengirim apa pun ke mana pun. Tidak
ada akun, tidak ada pendaftaran, tidak ada iklan, tidak ada analitik, dan tidak
ada pelaporan crash.

## Data yang tidak dikumpulkan

Aplikasi tidak mengumpulkan, mengirim, atau membagikan:

- identitas (nama, email, nomor telepon, akun Google)
- lokasi
- riwayat penelusuran atau penggunaan
- kontak, kalender, SMS, atau log panggilan
- foto, video, atau berkas audio milik Anda
- pengenal perangkat atau iklan (IMEI, Android ID, advertising ID)
- data keuangan atau data kesehatan

## Berkas audio Anda

Anda memilih berkas audio sendiri lewat pemilih berkas bawaan Android (Storage
Access Framework). Yang terjadi setelahnya:

1. Aplikasi membaca berkas itu **hanya saat Anda menjalankannya**, memakai izin
   per-berkas yang Anda berikan lewat pemilih berkas.
2. Isinya didekode menjadi sampel audio **di dalam memori** perangkat.
3. Model akor berjalan **di perangkat ini**, tanpa jaringan.
4. Hasilnya disimpan sebagai teks bagan akor.

**Berkas audio tidak pernah disalin, dipindahkan, dienkripsi, atau diunggah.**
Berkas aslinya tetap di tempat Anda menyimpannya, dan aplikasi hanya memegang
rujukan ke lokasinya.

Aplikasi meminta **satu izin** saja, yaitu izin per-berkas yang Anda berikan
sendiri saat memilih lagu. Aplikasi tidak meminta izin penyimpanan, mikrofon,
kamera, atau lokasi.

## Data yang disimpan di perangkat

Supaya daftar lagu tidak hilang setiap kali aplikasi ditutup, ChromaChord
menyimpan satu basis data kecil di penyimpanan internal aplikasi. Isinya, per
lagu:

| Kolom | Isi |
| --- | --- |
| `title` | nama berkas, mis. `Demo 4 Akor.wav` |
| `uri` | rujukan ke berkas yang Anda pilih |
| `duration_sec` | panjang lagu dalam detik |
| `preview` | ringkasan singkat, mis. `4/4 · 120 BPM · C · G · Am · F` |
| `report_json` | bagan akor hasil analisis |
| `analyzed_at` | waktu analisis |

Data ini tidak pernah meninggalkan perangkat. Tidak ada backup otomatis ke
Google Drive dan tidak ada transfer ke perangkat lain: aplikasi secara eksplisit
menonaktifkan keduanya (`allowBackup="false"` dan aturan
`data-extraction-rules` yang mengecualikan semua domain).

Model akor, kamus akor, dan tabel DSP disalin dari dalam APK ke penyimpanan
internal aplikasi saat pertama dibuka. Isinya berkas tetap milik aplikasi, bukan
data Anda.

## Menghapus data Anda

Anda memegang kendali penuh:

- **Hapus satu lagu**: ketuk ikon tempat sampah di baris lagu pada layar
  pustaka. Baris itu beserta hasil analisisnya langsung terhapus.
- **Hapus semuanya**: buka Setelan Android → Aplikasi → ChromaChord → Penyimpanan
  → Hapus data. Seluruh basis data terhapus.
- **Copot pemasangan**: semua data aplikasi ikut terhapus.

Karena tidak ada data yang dikirim ke server, tidak ada yang perlu dihapus di
sisi lain. Tidak ada akun yang harus ditutup.

## Layanan pihak ketiga

ChromaChord memakai komponen berikut, semuanya berjalan **luring** di perangkat:

| Komponen | Lisensi | Peran |
| --- | --- | --- |
| lv-chordia (model akor) | MIT | mengenali akor dari audio |
| ONNX Runtime | MIT | menjalankan model |
| librosa (tabel DSP) | ISC | konstanta transformasi CQT |

Tidak satu pun dari komponen ini melakukan koneksi jaringan, dan tidak ada yang
menerima data Anda. Teks lisensi lengkapnya tersedia di dalam aplikasi, lewat
ikon info di layar pustaka.

Aplikasi **tidak** memakai Google Play Services, Firebase, Crashlytics, Facebook
SDK, atau jaringan iklan.

## Anak-anak

ChromaChord tidak ditujukan untuk anak di bawah 13 tahun dan tidak mengumpulkan
data dari siapa pun, termasuk anak-anak.

## Perubahan kebijakan

Kalau suatu saat aplikasi ini mulai mengumpulkan data — misalnya menambahkan
sinkronisasi akun — kebijakan ini akan diperbarui sebelum versi itu terbit, dan
tanggal di bagian atas ikut berubah. Versi yang sudah terpasang tidak berubah
perilakunya tanpa pembaruan aplikasi.

## Hubungi

Ada pertanyaan soal privasi atau ingin melaporkan sesuatu?

**Email:** `GANTI_DENGAN_EMAIL_ANDA@contoh.com`

Sertakan versi aplikasi (Setelan Android → Aplikasi → ChromaChord) supaya
jawabannya tepat.
