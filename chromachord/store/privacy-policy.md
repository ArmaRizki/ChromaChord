# Kebijakan Privasi ChromaChord

Terakhir diperbarui: 19 Desember 2026

ChromaChord adalah aplikasi Android yang mengenali akor dari berkas audio,
menampilkannya sebagai bagan akor, dan menyediakan tuner mikrofon untuk
instrumen. Kebijakan ini menjelaskan data apa yang disentuh aplikasi, dan yang
lebih penting, apa yang **tidak** disentuhnya.

## Ringkasan

**ChromaChord tidak mengumpulkan data apa pun.** Aplikasi ini tidak memiliki izin
internet, sehingga secara teknis tidak dapat mengirim apa pun ke mana pun. Tidak
ada akun, tidak ada pendaftaran, tidak ada iklan, tidak ada analitik, dan tidak
ada pelaporan crash. Izin mikrofon hanya dipakai oleh tuner dan audionya tidak
pernah direkam atau disimpan.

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

## Mikrofon dan tuner

Izin mikrofon (`RECORD_AUDIO`) hanya diminta saat Anda membuka layar Tuner dan
menekan tombol **Allow microphone**. Selama izin diberikan:

1. Mikrofon hanya aktif **selama layar Tuner terbuka di depan**.
2. Sampel audio diproses di memori perangkat untuk menghitung nada terdekat.
3. Sampel lama ditimpa oleh sampel baru di satu penyangga memori; audio tidak
   pernah ditulis ke berkas, basis data, atau jaringan.
4. Menutup layar Tuner atau memindahkan aplikasi ke latar belakang langsung
   menghentikan mikrofon.

Selain izin per-berkas yang Anda berikan sendiri lewat pemilih berkas dan izin
mikrofon untuk Tuner, aplikasi tidak meminta izin penyimpanan, kamera, atau
lokasi, dan tetap tidak memiliki izin internet.

## Data yang disimpan di perangkat

Supaya daftar lagu tidak hilang setiap kali aplikasi ditutup, ChromaChord
menyimpan satu basis data kecil di penyimpanan internal aplikasi. Isinya, per
lagu:

| Kolom | Isi |
| --- | --- |
| `title` | nama berkas, mis. `Demo 4 Akor.wav` |
| `uri` | rujukan ke berkas yang Anda pilih |
| `duration_sec` | panjang lagu dalam detik |
| `preview` | ringkasan singkat, mis. `150 akor · C · G · Am · F` |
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

- **Hapus satu lagu**: geser baris lagu ke kiri atau tekan lama baris itu di
  layar pustaka, lalu konfirmasi. Baris itu beserta hasil analisisnya terhapus.
- **Hapus semua lagu**: buka Setelan di aplikasi lalu pilih **Clear analysis
  cache**, atau buka Setelan Android → Aplikasi → ChromaChord → Penyimpanan →
  Hapus data. Seluruh basis data terhapus.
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
Setelan lalu Tentang.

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
