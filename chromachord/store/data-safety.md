# Formulir Play Console: Data safety dan App content

Jawaban di bawah ini diturunkan dari kode, bukan dari asumsi. Yang menjadi dasar
utama: **APK rilis tidak punya izin `INTERNET`**. Izin yang dideklarasikan hanya
`RECORD_AUDIO` untuk tuner, ditambah izin internal AGP untuk broadcast receiver.
Tanpa izin internet, aplikasi secara teknis tidak bisa mengirim data ke mana pun.

Periksa ulang kapan saja dengan:

```powershell
$bt = "$env:LOCALAPPDATA\Android\Sdk\build-tools\36.0.0\aapt2.exe"
& $bt dump permissions dist\ChromaChord-1.2.0-release.apk
```

## Data safety

| Pertanyaan | Jawaban |
| --- | --- |
| Does your app collect or share any of the required user data types? | **No** |
| Is all of the user data collected by your app encrypted in transit? | Tidak berlaku — tidak ada data yang dikumpulkan |
| Do you provide a way for users to request that their data be deleted? | Tidak berlaku — tidak ada data yang dikumpulkan |

Begitu pertanyaan pertama dijawab **No**, Play Console melewati seluruh bagian
"Data types" dan "Data usage and handling". Tidak ada yang perlu dicentang.

Kalau nanti muncul pertanyaan lanjutan, ini alasan singkatnya:

- **Lokasi, kontak, SMS, kalender, kesehatan, keuangan** — tidak ada kode yang
  menyentuhnya, dan tidak ada izin yang diminta.
- **Audio mikrofon (tuner)** — izin `RECORD_AUDIO` hanya aktif saat layar Tuner
  terbuka. Sampel diproses sementara di memori perangkat untuk menghitung nada,
  ditimpa terus-menerus, dan tidak pernah direkam, disimpan, atau dikirim. Ini
  pemrosesan episodik di perangkat, jadi bukan "collection" atau "sharing"
  menurut definisi Play.
- **Berkas audio** — dibaca lewat SAF hanya saat pengguna memilih lagu, didekode
  di memori, tidak pernah disalin atau dikirim. Karena tidak meninggalkan
  perangkat, ini juga bukan "collection" menurut definisi Play.
- **Riwayat aplikasi** — basis data lokal berisi judul, URI, durasi, dan hasil
  analisis. Tidak dikirim, tidak dibagikan.
- **Pengenal perangkat** — tidak dibaca; tidak ada SDK iklan atau analitik.
- **Crash log** — tidak dikirim. Tidak ada Crashlytics atau pelapor crash lain.

## App content

Semua jawaban di bawah ini untuk layar **Policy → App content**.

### Privacy policy

Wajib. Unggah `privacy-policy.md` ke URL publik (lihat
[`README.md`](README.md#hosting)), lalu tempel URL itu. Isi berkasnya sudah
menyesuaikan perilaku aplikasi yang sebenarnya.

### Ads

**No.** Aplikasi tidak menampilkan iklan dan tidak memuat SDK iklan.

### App access

**All functionality is available without special access.**

Tidak ada login, langganan, atau kode undangan. Semua fitur terbuka sejak
instalasi. Satu-satunya hal yang dibutuhkan pengguna adalah berkas audio miliknya
sendiri, dan itu dijelaskan di deskripsi toko.

### Content rating

Isi kuesioner IARC. Jawaban yang berlaku:

| Kategori | Jawaban |
| --- | --- |
| Kekerasan, darah, ketakutan | Tidak ada |
| Seksualitas, ketelanjangan | Tidak ada |
| Bahasa kasar | Tidak ada |
| Narkoba, alkohol, tembakau | Tidak ada |
| Perjudian | Tidak ada |
| Konten yang dihasilkan pengguna | Tidak ada — audio hanya dibaca, tidak pernah dibagikan |
| Membagikan lokasi ke pengguna lain | Tidak ada |
| Membeli barang digital | Tidak ada |

Perkiraan hasil: rating untuk semua umur (3+). Aplikasi alat musik, bukan media
sosial.

### Target audience

**13 tahun ke atas.** Aplikasi tidak dirancang untuk anak-anak: antarmuka
berbahasa Inggris dengan istilah musik (transpose, capo, chord, tuner), dan tidak
ada konten yang khusus menarik minat anak.

Konsekuensinya, bagian **"Designed for Families"** tidak dicentang, dan komitmen
Play Families Policy tidak diperlukan.

### News app

**No.**

### Government app

**No.** Aplikasi ini bukan aplikasi pemerintah dan tidak mewakili lembaga mana
pun.

### Financial features

**No.**

### Health

**No.** Aplikasi tidak memakai izin kesehatan dan tidak menyediakan fitur
kesehatan.

## Yang perlu disiapkan sekali

| Hal | Status |
| --- | --- |
| Akun Play Console | milik Anda — biaya pendaftaran sekali |
| URL privacy policy | perlu hosting; teksnya sudah siap |
| Email kontak di privacy policy | masih placeholder `GANTI_DENGAN_EMAIL_ANDA@contoh.com` |
| Verifikasi identitas developer | wajib untuk akun perorangan |
| Alamat developer publik | tampil di listing |
