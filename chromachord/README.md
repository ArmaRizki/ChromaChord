# ChromaChord

Chord chart dari audio, sepenuhnya di perangkat. Pilih lagu lewat pemilih file
sistem, tunggu analisis, lalu ikuti akornya di layar pemutar: kartu akor besar
dengan diagram gitar, daftar akor berisi waktu mulai dan durasinya, transpose
dan capo, loop per bagian, serta pengatur kecepatan putar.

Yang tidak ada, dan memang disengaja: koneksi instrumen, ekspor PDF, rekaman,
lagu demo, atau penjelajah MediaStore. Mesin akornya ada di
[`../chordcore`](../chordcore) (Rust + lv-chordia, MIT), dan aplikasi ini hanya
menyentuhnya lewat `ct-jni`.

## Prasyarat

| Alat | Versi yang dipakai |
| --- | --- |
| JDK | 21 (`C:\Users\<user>\.jdks\jbr-21.0.11`) |
| Android SDK | compileSdk 36, build-tools 36.0.0 |
| Android NDK | 28.2.13676358 |
| Rust | stable + `cargo-ndk` 4.1.2 |

`JAVA_HOME` sudah dipatok di `../gradle.properties`; kalau JDK 21 ada di lokasi
lain, ubah baris `org.gradle.java.home` di sana.

## Build

Native library harus dibangun dulu — Gradle tidak memanggil Cargo:

```powershell
cd ..\chordcore
$env:ANDROID_NDK_HOME = "$env:LOCALAPPDATA\Android\Sdk\ndk\28.2.13676358"
cargo ndk -t arm64-v8a -t x86_64 -o ..\chromachord\src\main\jniLibs build --release -p ct-jni
```

Lalu dari root repo:

```powershell
.\gradlew.bat :chromachord:assembleDebug
```

Pasang ke perangkat/emulator:

```powershell
adb install -r chromachord\build\outputs\apk\debug\chromachord-debug.apk
```

### ABI

| Build | ABI | Ukuran APK |
| --- | --- | --- |
| debug | `arm64-v8a` + `x86_64` | ±73 MB |
| release | `arm64-v8a` saja | ±26 MB |

`x86_64` hanya untuk emulator. Rilis membuangnya lewat
`androidComponents { onVariants(...) { packaging.jniLibs.excludes.add('lib/x86_64/**') } }`
di `build.gradle` — `buildTypes.release.ndk.abiFilters` diterima DSL tapi
diabaikan AGP 8, dan APK rilis tetap keluar dengan dua ABI kalau ditulis begitu.

`-PallAbis` mempertahankan `x86_64` di build rilis, satu-satunya cara menjalankan
hasil R8 di emulator sebelum dirilis.

`libonnxruntime.so` (34,6 MB arm64) ikut di `jniLibs/`, bukan diunduh saat
runtime. Ia diambil dari AAR `onnxruntime-android` 1.32.0. `ort` dibangun dengan
fitur `load-dynamic` dan mencari library itu dengan nama polos, jadi
`android:extractNativeLibs="true"` di manifest wajib.

### R8

Rilis di-minify dan resource-nya di-shrink: dex turun dari 21 MB ke 1,8 MB, dan
APK rilis akhirnya 26 MB. Aturan yang perlu ada hanya satu — `NativeBridge`
dipanggil dari C lewat nama, jadi method native-nya tidak boleh diganti nama
(`proguard-rules.pro`).

R8 tidak bisa diuji lewat build rilis di emulator x86_64, jadi jalurnya diuji
dengan `-PminifyDebug`, yang menyalakan konfigurasi R8 yang sama pada build
debug:

```powershell
.\gradlew.bat :chromachord:assembleDebug -PminifyDebug
```

Itu yang dipakai untuk memverifikasi pustaka, dialog lisensi, analisis ulang,
dan transpose pada hasil R8.

Sesudah build `-PminifyDebug`, jalankan `clean` sebelum `assembleDebug` biasa:
Gradle tidak membuang dex hasil R8, sehingga APK debug bisa tetap 82 MB padahal
isinya 72 MB. Itu sisa keluaran build, bukan build yang tidak stabil — soal
reproduksibilitas artefak rilis ada di bagian tersendiri di bawah.

### Ikon

Ikon launcher adalah wordmark ChromaChord dari `design/logo-source.jpg`, bukan
gambar baru: kelima `mipmap-*` berisi raster wordmark di atas bidang putih, dan
`mipmap-anydpi/ic_launcher.xml` merangkainya sebagai adaptive icon. Latarnya
putih karena logo aslinya memang di atas putih dan separuh kata ("Chord")
berwarna abu-abu; latar berwarna akan menenggelamkan bagian itu.

Ukuran, koordinat potongan, dan cara membuat ulang ada di
[`design/README.md`](design/README.md).

### Aset model

`build.gradle` menambahkan `../chordcore/assets` sebagai `assets.srcDirs`, jadi
model dan tabel DSP tidak disalin ke pohon aplikasi. Isinya:

| Berkas | Asal |
| --- | --- |
| `lv_chordia.onnx` | rilis `openmirlab/lv-chordia-onnx` |
| `chords.json` | `openmirlab/lv-chordia` |
| `plan-*.bin`, `plan-*.json` | tabel CQT dari rilis yang sama (dihasilkan librosa) |
| `manifest.json` | hash dan metadata rilis |

Semua dipatok ke revisi `30ca3b290eeed981539a6c8a757da18613972b21`. Pada
peluncuran pertama aset disalin dari APK ke `filesDir` (`data/AssetInstaller.kt`)
supaya ONNX Runtime bisa membukanya sebagai file biasa.

## Menandatangani rilis

Keystore sudah dibuat: `chromachord-upload.jks` di root repo (PKCS12, RSA 4096,
berlaku 10.000 hari, alias `chromachord`), dan `keystore.properties` di sebelahnya
sudah terisi. Keduanya **tidak** masuk repo (`.gitignore`).

Sertifikat rilis:

```
SHA-256 99:02:C1:13:72:ED:1F:6E:CA:03:8F:1D:B4:D0:58:02:D5:C9:A4:63:F6:C2:3F:FB:2D:22:AA:7E:0A:44:FC:80
```

> **Cadangkan `chromachord-upload.jks` dan `keystore.properties` sekarang.**
> Keduanya identitas aplikasi ini untuk selamanya. Kalau hilang, aplikasi yang
> sudah terpasang tidak bisa diperbarui lagi — hanya bisa dicopot lalu dipasang
> ulang dengan tanda tangan baru, dan daftar lagu pengguna ikut hilang. Simpan
> di dua tempat (mis. password manager + berkas luring). Jangan commit.

Kalau perlu membuat ulang dari nol di mesin lain, urutannya sama seperti semula:

```powershell
keytool -genkeypair -v -keystore chromachord-upload.jks -alias chromachord -keyalg RSA -keysize 4096 -validity 10000 -storetype PKCS12
```

`keytool` ada di JDK 21 (`$env:JAVA_HOME\bin\keytool.exe`).

`build.gradle` membaca `keystore.properties` kalau ada dan memakai
`signingConfigs.release`. Tanpa berkas itu `assembleRelease` tetap berhasil dan
menghasilkan `chromachord-release-unsigned.apk`, yang tidak bisa dipasang — itu
keadaan checkout baru, bukan keadaan repo ini.

Verifikasi setelah build:

```powershell
$env:LOCALAPPDATA\Android\Sdk\build-tools\36.0.0\apksigner.bat verify --print-certs `
  chromachord\build\outputs\apk\release\chromachord-release.apk
```

`apksigner` butuh `JAVA_HOME`; tanpa itu ia berhenti dengan "JAVA_HOME is not
set".

APK rilis memakai skema tanda tangan v2. v1 dilaporkan `false` dan itu memang
benar: `minSdk 30` tidak pernah membaca v1.

### Reproduksibilitas

Dua build dari commit yang sama menghasilkan isi aplikasi yang identik, tetapi
berkas APK-nya tidak identik byte per byte:

| Artefak | Build ulang di commit yang sama |
| --- | --- |
| AAB | identik byte per byte |
| APK | isi dan tanda tangan v2 identik; blok *source stamp* berbeda |

APK yang ditandatangani AGP memuat blok tambahan `0x504b4453` (*source stamp*).
Isi blok itu berubah seluruhnya di setiap build — hanya 5 byte awalan dan 4 byte
akhir yang tetap — jadi SHA-256 berkasnya berganti walaupun isinya sama. Bukan
tanda tangan aplikasinya yang berubah: blok v2 (`0x7109871a`) identik di kedua
build.

Isi APK terbukti sama dengan membandingkan entri zip-nya: dari 305 entri, satu
yang berbeda adalah `META-INF/version-control-info.textproto`, dan itu pun hanya
kalau commit-nya berbeda — berkas itu merekam revisi git yang dipakai saat build.

Kalau perlu APK yang benar-benar bisa direproduksi, tanda tangani ulang hasil
build dengan `apksigner` langsung. Ia tidak menambahkan source stamp, dan dua
kali tanda tangan atas berkas yang sama menghasilkan SHA-256 yang sama:

```powershell
$env:JAVA_HOME = "C:\Users\Arma Rizki\.jdks\jbr-21.0.11"
$bt = "$env:LOCALAPPDATA\Android\Sdk\build-tools\36.0.0"
& "$bt\apksigner.bat" sign --ks chromachord-upload.jks --ks-key-alias chromachord `
  chromachord\build\outputs\apk\release\chromachord-release.apk
```

Hasilnya memakai v2 + v3 (AGP hanya v2) dengan sertifikat yang sama, jadi Play
menerimanya. APK di `dist/` adalah hasil build AGP apa adanya, bukan hasil tanda
tangan ulang: v2 sudah cukup untuk `minSdk 30`, dan menandatangani ulang akan
membuang blok `version-control-info.textproto` yang mencatat commit asalnya.

### Artefak rilis

| Berkas | Isi |
| --- | --- |
| `dist/ChromaChord-1.1.7-release.apk` | 26,4 MB, arm64-v8a saja, bertanda tangan |
| `dist/ChromaChord-1.1.7-release.aab` | 27,1 MB, untuk Play Store |
| `dist/mapping-1.1.7/mapping.txt` | 25,0 MB, peta deobfuscation untuk crash report R8 |

`mapping.txt` harus diunggah bersama setiap AAB; tanpanya stack trace rilis
hanya berisi nama kelas hasil obfuscation. Peta disimpan per versi di
`mapping-<versi>/`, karena Play Console menyimpan satu peta per rilis dan peta
versi lama tetap dibutuhkan untuk membaca crash dari versi yang masih terpasang.

## Batas durasi

Analisis memuat seluruh lagu ke dalam satu tensor `[frames, 288]`, dan 50 layer
`Conv` menyimpan aktivasi untuk setiap frame. Jadi puncak memori tumbuh lurus
dengan durasi, bukan dengan ukuran berkas:

| Durasi | Puncak PSS |
| --- | --- |
| 20 detik | 107 MB |
| 366 detik | 1,98 GB |
| 480 detik | dimatikan `lowmemorykiller` |

Itu ≈5,6 MB per detik audio, diukur di emulator 3,8 GB. Karena yang habis memori
native, `largeHeap` tidak menolong, dan yang terjadi bukan
`OutOfMemoryError` — prosesnya dibunuh kernel, tanpa crash log. Aplikasi karena
itu menolak berkas terlalu panjang **sebelum** mendekode:

```
batas = 0,60 × RAM perangkat ÷ 5,6 MB/detik
```

| RAM | Batas |
| --- | --- |
| 2 GB | 3:34 |
| 3,8 GB (emulator) | 7:19 |
| 6 GB | 10:42 |
| 8 GB | 14:17 |

Angkanya ditampilkan di pesan kesalahan, bukan disembunyikan, karena batasnya
bergantung pada perangkat: berkas 8 menit bisa ditolak di ponsel 2 GB dan
diterima di ponsel 8 GB. Batas keras 30 menit berlaku walau RAM-nya besar.

0,60 dipilih supaya analisis tidak mengusir aplikasi lain; 1,0 adalah angka
yang benar-benar dicapai proses sebelum kernel menengahi, dan pada 6 menit
emulator memang sempat membunuh DocumentsUI dan launcher. Rumusnya ada di
`analysis/AudioBudget.kt` dan diuji terhadap kedua angka pengukuran itu
(`AudioBudgetTest`).

Perbaikan sebenarnya adalah inferensi bertahap: potong CQT dengan overlap,
jalankan model per potongan, sambungkan hasilnya. Memori jadi konstan, tapi
hasilnya tidak lagi identik bit per bit dengan referensi, sehingga gate paritas
300 detik harus divalidasi ulang. Itu pekerjaan tersendiri, bukan perbaikan
rilis.

Penjagaan berlapis, karena rumus di atas tetap sebuah perkiraan:

1. Durasi dari container diperiksa lebih dulu, sebelum satu sampel dialokasikan.
2. Jumlah sampel diperiksa saat menambah, untuk container yang durasinya kosong
   atau salah.
3. `OutOfMemoryError` tetap ditangkap dan ditampilkan sebagai pesan, bukan
   dibiarkan mematikan proses.

Kalau berkas ditolak, panjangnya disimpan ke baris pustaka, sehingga tertulis
"Belum dianalisis · 8:00" — bukan "Siap dianalisis" untuk berkas yang tidak akan
pernah bisa dianalisis di perangkat itu.

### Emulator x86_64 dan APK arm64

Emulator AVD di mesin ini **x86_64 dengan lapisan terjemahan ARM**
(`ro.dalvik.vm.native.bridge=libndk_translation.so`), jadi APK rilis arm64-only
memang terpasang di sana. Tapi analisis pertama langsung mematikan proses:
`dlopen` pada `libonnxruntime.so` versi ARM gagal di dalam penerjemah, dan
`ort::setup_api` memanggil `abort()`.

Itu batas penerjemah, bukan bug rilis. Untuk menguji di emulator, pakai
`assembleRelease -PallAbis` (ada `libonnxruntime.so` x86_64 asli). Yang dikirim
ke Play Store tetap build arm64-only, dan verifikasinya harus di ponsel ARM fisik:
lihat [`CHECKLIST-arm64.md`](CHECKLIST-arm64.md) dan
[`../tools/check-arm64.ps1`](../tools/check-arm64.ps1).

## Pemutaran dan transpose

`MediaPlayer.setPlaybackParams` tidak boleh dipanggil saat pemutar sedang
**diam**. Di sejumlah perangkat — termasuk emulator x86_64 — panggilan itu
langsung memulai pemutaran, dan itulah bug 1.1.0: pitch dikirim pada transpose 0
begitu `prepare()` selesai, sehingga membuka lagu atau menyelesaikan analisis
memutar audio sendiri.

Aturannya sekarang ada di `audio/PlaybackParams`, dan tesnya di
`PlaybackParamsTest`:

- pitch dan kecepatan hanya dikirim saat pemutar sedang berbunyi, atau tepat
  sebelum `start()` dipanggil;
- transpose atau kecepatan yang dipilih saat pause disimpan dulu, lalu
  diterapkan di `togglePlayback` sebelum suara pertama;
- keduanya dikirim satu per satu — pitch lalu kecepatan — supaya penolakan
  perangkat bisa dilekatkan ke parameter yang benar;
- pemutar baru disiapkan setelah laporan akor ada, bukan selama analisis;
- kalau salah satunya ditolak perangkat, nama akor tetap mengikuti transpose dan
  pesannya muncul di bilah pemutar.

## Kemajuan pemutaran

Posisi dibaca dari `MediaPlayer` lewat `withFrameMillis` setiap ±33 ms, bukan
timer 100 ms yang membuat sorotan akor tertinggal. Indeks segmen dihitung dengan
`derivedStateOf`, jadi layar hanya dikomposisi ulang saat akornya berganti.

Bar kemajuan dan bingkai berpendar membaca posisi di fase gambar
(`ui/ChordProgress.kt`), sehingga yang digambar ulang 30 kali per detik hanya
satu bar kecil, bukan seluruh layar. Akor yang berbunyi memakai bingkai
berpendar di kartu akor, bar tipis di bawah kartu, dan bar tanpa pendar di baris
daftar.

## Loop dan kecepatan

Bilah pemutar terdiri dari dua baris: garis waktu selebar layar di atas, lalu
satu baris berisi tiga bagian selebar sama. Tombol putar 56 dp duduk di tengah;
waktu berjalan dan tombol loop di kiri, kecepatan dan durasi lagu di kanan.
Ketiga bagian memakai `weight(1f)`, jadi tombol putar tetap di tengah layar
selebar apa pun angka jamnya — sebelumnya tombol itu menempel setelah jam, jadi
tampak bergeser ke kiri.

Garis waktu digambar sendiri (`ui/Timeline.kt`), bukan `Slider`, karena harus
menampilkan rentang loop sebagai pita di bawah posisi. Posisi masuk sebagai
lambda dan dibaca di fase gambar: pemutaran menggerakkan satu jari, bukan
mengomposisi ulang bilah pemutar 30 kali per detik. Ketuk atau geser untuk
melompat; selama jari masih menempel, angka waktu mengikuti jari tanpa menyentuh
pemutar, dan `seekTo` baru dikirim saat jari dilepas.

Loop adalah rentang, bukan satu akor:

- menekan loop memulai mode pilih dari akor yang sedang berbunyi;
- ketuk akor lain: rentang membentang dari akor pertama ke akor kedua, urutan
  ketukan tidak penting, dan seluruh akor di antaranya ikut berulang;
- ketuk akor yang sama untuk mengulang satu akor saja;
- menekan loop lagi mematikan rentang; menekannya sekali lagi memulai pilihan
  baru dari akor yang sedang berbunyi;
- `ui/LoopRange.kt` menyimpan rentang dalam detik (`LoopRangeSaver` untuk
  rotasi layar), memutuskan kapan pemutaran harus kembali ke awal
  (`nextLoopPosition`), dan di mana `play` harus mulai kalau posisinya di luar
  rentang (`resumePosition`).

Pembungkusan loop terjadi di dalam loop frame yang membaca posisi setiap ±33 ms:
memakai timer terpisah membuat akor sesudah ujung rentang sempat terdengar satu
frame. Setelah `seekTo`, pemutar masih melaporkan posisi lama selama beberapa
frame, jadi pembungkusan berikutnya ditahan sampai laporan itu turun di bawah
ujung rentang.

Kecepatan dipilih dari menu: 0,5×, 0,75×, 1×, 1,25×, dan 1,5×, ditambah
"Kecepatan khusus…" yang membuka penggeser 0,25×–2× dengan langkah 0,05. Nada
tidak ikut berubah. Sebelum 1.1.5 tombol kecepatan berputar satu nilai per
ketukan, sehingga nilai di luar daftar tidak bisa dicapai dan isi daftarnya tidak
terlihat sebelum ditekan. Nilainya disimpan bersama transpose di
`PlaybackParams`, jadi aturan "jangan sentuh pemutar yang diam" berlaku untuk
keduanya.

Nilai dari penggeser dibulatkan ke perduapuluh (`PlaybackParams.customSpeed`)
supaya pemutar menerima angka yang persis sama dengan preset. `0,05f` tidak
eksak, jadi mengalikan sebuah nilai dengan `0,05` bisa menghasilkan
`0,85000004`, yang tidak sama dengan `0,85f` maupun `1f`; pembulatan lewat
bilangan bulat perduapuluh menghindarinya.

## Menyunting akor

Mesin bisa salah, dan tidak semua lagu menuliskan akornya. Karena itu tiap akor
bisa diganti namanya, dipotong jadi dua, atau digabung dengan akor sebelumnya.
Sumber kebenaran tetap laporan JSON mesin, bukan struktur UI tersendiri.

- `analysis/ReportEdit.kt` bekerja pada JSON: ganti root/jenis/bass, `split` di
  satu detik, `merge` ke akor sebelumnya. Ketiganya menyentuh satu segmen saja,
  jadi timeline tetap bersambung tanpa celah.
- Segmen yang disunting ditandai `typeSource: "manual"` dan `rawLabel:
  "manual"`, lalu diberi penanda "Diedit manual". Nilainya ada di
  `ct-taxonomy::TypeSource`, jadi `libct_jni.so` ikut dibangun ulang saat varian
  ini ditambahkan.
- Suntingan disimpan dalam pitch analisis. Yang dipilih pengguna adalah pitch
  tampilan, dan `displayOffset = transpose - capo` dipakai untuk
  mengembalikannya; karena itu transpose dan capo tetap bekerja sesudah akor
  disunting.
- Setiap suntingan membuang `diagrams` lalu meminta `ct-arrange` membuatnya
  ulang. Diagram dicocokkan lewat root/jenis/bass, jadi diagram lama akan menang
  di layar kalau dibiarkan.
- Batal mengembalikan JSON seperti saat lembar dibuka, termasuk potongan yang
  dibuat dari dalam lembar itu. Analisis ulang tetap bisa, tetapi bertanya lebih
  dulu kalau ada segmen manual.
- Mode sederhana dimatikan saat lembar dibuka, karena penyederhanaan akan
  meruntuhkan jenis yang baru dipilih; membatalkan mengembalikan sakelarnya.

## Teks antarmuka

Semua teks yang dilihat pengguna ada di `src/main/res/values/strings.xml`, bukan
di composable. Indonesia adalah locale default, jadi berkas itu sumber
kebenarannya; terjemahan adalah `values-xx/strings.xml` baru, bukan perubahan
kode.

String yang menyisipkan nilai memakai argumen posisional (`%1$s`, `%1$d`,
`%2$.0f`) supaya penerjemah bisa memindahkan nilai ke mana pun dalam kalimat
tanpa menyentuh pemanggilnya. Nama akor, stempel waktu, dan placeholder `—`
adalah data, bukan teks, jadi tetap di kode.

Yang sengaja tidak diterjemahkan: `♪` dan `—` bertanda
`translatable="false"`, dan `PluralsCandidate` dimatikan pada string berbilangan
karena bahasa Indonesia tidak mengubah bentuk kata benda setelah bilangan
("1 akor", "3 akor").

`android:label` di manifest menunjuk `@string/app_name`.

## Tes

```powershell
.\gradlew.bat :chromachord:testDebugUnitTest
```

77 tes, tanpa perangkat: kontrak JSON terhadap fixture Rust
(`../chordcore/fixtures/song-300s.json`), suntingan laporan (ganti, potong,
gabung, dan konversi pitch tampilan ke pitch analisis), penamaan 36 tipe akor,
format waktu dan kecepatan (termasuk kecepatan khusus), batas durasi, aritmetika
rentang loop (rentang dari dua akor, pembungkusan, titik masuk), dan aturan kapan
pitch serta kecepatan boleh dikirim ke pemutar (`PlaybackParams`). Tes memakai
`org.json` asli, karena `org.json` di Android adalah stub yang melempar di JVM.

## Lisensi pihak ketiga

Teks lengkap ada di `src/main/res/raw/licenses.txt` dan ditampilkan dari ikon
info di bilah atas layar pustaka. MIT (lv-chordia, ONNX Runtime) dan ISC
(librosa) mewajibkan notice ikut bersama binary, jadi teksnya harus ada di dalam
APK, bukan hanya di repo. Lihat juga
[`../chordcore/THIRD_PARTY_NOTICES.md`](../chordcore/THIRD_PARTY_NOTICES.md).

## Yang belum ada

- Deteksi kunci lagu dan struktur (intro/verse/chorus).
- Layar pengaturan global; transpose, capo dan penyederhanaan masih per lagu.
- Rentang loop dan kecepatan tidak disimpan bersama lagu; keduanya diatur per
  sesi pemutaran.
- Pengukuran di perangkat ARM fisik (emulator x86_64 sudah diukur; lihat
  bagian "Inference tuning" di [`../chordcore/README.md`](../chordcore/README.md)).
  Langkahnya ada di [`CHECKLIST-arm64.md`](CHECKLIST-arm64.md).
