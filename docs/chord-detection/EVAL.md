# Measuring chord accuracy

Dokumen ini menjawab satu pertanyaan: **apakah perubahan pada mesin deteksi
membuat akor yang dihasilkan lebih benar?** Sebelum 1.1.6 tidak ada cara
menjawabnya selain mendengarkan beberapa lagu, jadi setiap percobaan adalah
tebakan.

## Ringkas

| Langkah | Perintah | Keluaran |
| --- | --- | --- |
| Siapkan korpus | `cargo run --release -p ct-eval --example make_corpus -- ...` | `eval/corpus/<lagu>/audio.wav` + `labels.lab` |
| Ukur satu build | `cargo run --release -p ct-cli -- eval eval/corpus --label ... --json ...` | angka per lagu + gabungan |
| Bandingkan dua build | tambahkan `--baseline <laporan lama>` | selisih tiap metrik |
| Lihat jenis kesalahannya | `frame_confusion --corpus <korpus> --dump <dump-labels>` | bentuk frame salah + pasangan akor yang tertukar |

Korpus, laporan, dan audio render **tidak masuk git** (`chordcore/eval/`), hanya
kodenya. Detail tata letak ada di `chordcore/eval/README.md`.

## Apa yang diukur

Semua angka dihitung pada grid 50 ms; akor tidak bermakna lebih halus dari itu,
dan grid kasar membuat angka tidak goyah ketika decoder menggeser batas satu
frame.

| Metrik | Arti |
| --- | --- |
| `root` | akor akar saja benar |
| `majmin` | akar dan terts benar — inilah angka yang sebanding dengan MIREX |
| `7th` | akar dan ketujuh (termasuk "tidak ada ketujuh") benar |
| `full` | akar, semua interval, dan bass benar |
| `bnd F` | waktu pergantian akor cocok dalam ±0,5 s (presisi dan recall dilaporkan terpisah) |
| `seg/min` | berapa kali grafik berganti akor per menit |
| `flicker` | segmen lebih pendek dari 0,3 s per menit |

Frame yang tidak dilabeli referensi (misalnya satu nada bertahan, atau isian
drum) **tidak** dihitung sebagai kesalahan.

## Kenapa korpusnya hasil render MIDI

Referensi akor untuk musik pop yang beredar (`Billboard`, `Isophonics`, `RWC`)
berlisensi riset dan tidak boleh disebarkan; `JAAH` mengirim label tanpa audio
karena hak audionya dipegang pihak lain. Satu-satunya jalur yang legal sekaligus
bisa diulang adalah merender MIDI menjadi audio, lalu menurunkan label dari
nada-nadanya.

Yang dipakai sekarang: **BabySlakh** (CC BY 4.0, 20 lagu, 16 kHz) — versi kecil
dari Slakh2100 yang sama susunannya. 18 dari 20 lagu dipakai; dua sisanya
dilewati karena kurang dari 60 % jendela punya label.

Konsekuensi yang harus disebut setiap kali angka ini dikutip:

* timbre-nya sampler, bukan rekaman;
* BabySlakh 16 kHz, jadi seluruh pita di atas 8 kHz tidak ada — berbeda dari
  jalur latih 22,05 kHz;
* label diturunkan dari nada, jadi inversi dan nada lewat disaring oleh aturan
  yang sama untuk semua lagu (lihat [`ct-eval/src/midi.rs`](../../chordcore/crates/ct-eval/src/midi.rs)).

**Karena itu angka dari sini hanya berlaku sebagai perbandingan antar-build,
tidak pernah sebagai klaim akurasi absolut.** Daftar Play tidak boleh memuat
angka dari korpus ini.

## Aturan label dari MIDI

1. Setiap 50 ms, kumpulkan pitch class yang sedang berbunyi.
2. Kurang dari dua pitch → tidak dilabeli (bukan "N"): satu nada tidak menamai
   akor apa pun.
3. Pilih akor yang templatnya paling menjelaskan nada yang ada, dengan denda
   tiga kali lebih berat untuk nada akor yang hilang daripada nada tambahan.
4. Bass = nada terendah, supaya inversi ikut dinilai.
5. Mayoritas dalam jendela ±0,25 s menamai akornya, lalu sisa segmen di bawah
   0,5 s diserap ke tetangga. Tanpa dua langkah ini, bass berjalan membuat
   "D/A" sepanjang 200 ms yang tidak akan pernah didengar pendengar sebagai
   pergantian akor.

## Ambang lulus

Perubahan dipertahankan hanya jika:

* `majmin` naik **minimal 3 poin** (absolut) pada korpus,
* `bnd F` tidak turun,
* tidak ada satu lagu pun yang turun lebih dari 2 poin.

Ambang 3 poin dipilih karena korpusnya kecil: dengan 18 lagu, selisih di bawah
itu masih bisa berasal dari satu lagu yang kebetulan berubah.

## Hasil 1.1.6

Baseline pada 18 klip (810 s), decoder lama:

| root | majmin | majmin stabil | 7th | full | bnd F | offset | seg/min | flicker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 78,7 % | 73,9 % | 77,5 % | 71,7 % | 62,3 % | 73,4 % | −26 ms (±106 ms) | 25,93 | 0,00 |

`majmin stabil` hanya menghitung frame yang lebih dari 0,25 s dari pergantian
akor. Angka itu 3,6 poin di atas `majmin`, jadi sebagian kesalahan memang berupa
batas yang bergeser; `offset` menunjukkan batas itu **tidak** bias ke satu arah
(−26 ms rata-rata, 106 ms rata-rata absolut), hanya goyah.

### Knob decoder: semua di bawah 0,3 poin

`eval/sweep.ps1` menjalankan 13 variasi pada audio yang sama:

| Variasi | majmin | 7th | full | bnd F |
| --- | --- | --- | --- | --- |
| legacy (dipakai) | 73,9 | 71,7 | 62,3 | 73,4 |
| `start=free` | 73,9 | 71,7 | 62,3 | 73,4 |
| `penalty` 20–40 | 73,8–74,0 | 71,6–71,8 | 62,2 | 73,1–73,9 |
| `min` 0,4–0,6 s | 73,9 | 71,7 | 62,2–62,3 | 73,0–73,1 |
| `scale=mean`, `penalty` 8–10 | 74,1 | 71,8–72,4 | 62,3–62,9 | 73,0–73,3 |

Tidak ada yang lolos ambang, dan yang paling dekat (`mean-p10`) menukar 0,4 poin
`bnd F` dengan 0,7 poin `7th`. Karena itu decoder tetap persis seperti referensi:
`start=sentinel`, penjumlahan log, penalti 30. `--decoder` tetap ada di CLI untuk
mengulang percobaan, bukan untuk mengubah aplikasi.

### Memindahkan batas akor: tidak bisa

Dua cara mencoba memperbaiki batas yang bergeser, keduanya diukur:

| Cara | majmin | bnd F | offset (abs) | flicker |
| --- | --- | --- | --- | --- |
| tanpa pemindahan | 73,9 | 73,4 | 106 ms | 0,00 |
| likelihood, radius 0,15–0,35 s | 73,9 | 73,4 | 106 ms | 0,00 |
| novelty, radius 0,25 s | 72,7 | 71,9 | 148 ms | 0,67 |

Yang pertama **tidak mengubah satu batas pun**, dan itu memang harus begitu:
Viterbi sudah memilih posisi batas yang memaksimalkan jumlah skor observasi kedua
akor di sebelahnya, jadi mencari argmax yang sama untuk pasangan akor yang sama
tidak mungkin menemukan tempat lain. Yang kedua mengikuti puncak perubahan
spektrum, yang didominasi onset drum; hasilnya lebih buruk dan menambah flicker.
Keduanya dibuang setelah diukur, bukan karena diragukan.

### Kesimpulan

Dalam ruang lingkup ini (tanpa mengganti model, tanpa TTA) tidak ada perubahan
decoder yang menambah 3 poin. Kesalahan yang tersisa adalah kesalahan model:
`Track00003` 4,8 % karena model memilih G mayor untuk blues G minor, dan
`Track00011`/`Track00013` kehilangan hampir semua batasnya karena akor berganti
tanpa keheningan di antaranya. Karena itu rilis berikutnya tidak mengklaim
akurasi lebih tinggi; yang dikirim adalah alat ukurnya, supaya percobaan
berikutnya (model baru, korpus 44,1 kHz) bisa dinilai dengan angka.

## Kalau tidak ada bass

Keluhan yang diukur di sini: "kalau campurannya tidak punya instrumen bass, nama
akornya salah; nada atas seperti tidak terbaca."

Korpusnya sama, tapi klipnya dijumlah dari stem, bukan dari `mix.wav`:
`make_corpus --without Bass` membuang setiap stem ber-`inst_class: Bass`. Label
referensi tetap diturunkan dari MIDI penuh, karena membuang satu instrumen tidak
mengubah harmoni yang tertulis. Jumlah **seluruh** stem mereproduksi `mix.wav`
dalam 50–60 dB, jadi satu-satunya beda antar-klip adalah bass yang hilang.

| Klip | root | majmin | stabil | 7th | full | bnd F |
| --- | --- | --- | --- | --- | --- | --- |
| campuran penuh (1.1.6) | 78,7 % | 73,9 % | 77,5 % | 71,7 % | 62,3 % | 73,4 % |
| tanpa bass | 75,3 % | 71,4 % | 75,4 % | 66,8 % | 57,0 % | 69,7 % |
| tanpa bass dan drum | 74,0 % | 70,0 % | 73,9 % | 65,0 % | 54,4 % | 70,7 % |

Keluhannya nyata, tapi ukurannya 2,5 poin `majmin`, bukan "nada atas tidak
terbaca sama sekali". Bass ikut menopang 5,3 poin `full`: tanpa bass, akor sering
masih dinamai benar, hanya slash/bass-nya yang hilang.

### Bobot head bass bukan penyebabnya

Decoder menerima enam head; head bass berbobot sama dengan head lain. Kalau
kesalahannya datang dari head itu, menurunkannya harus mengubah nama akor:

| Bobot head bass | majmin | 7th | full |
| --- | --- | --- | --- |
| 1 (dipakai) | 71,4 % | 66,8 % | 57,0 % |
| 0,5 | 71,3 % | 67,0 % | 57,0 % |
| 0 | 71,3 % | 67,1 % | 6,6 % |

`majmin` tidak bergerak satu poin pun; yang runtuh hanya `full` (6,6 %), karena
tanpa head bass decoder tidak bisa menyebut bass sama sekali. Jadi head bass tidak
pernah menarik nama akor — ia hanya menyumbang bass, dan `majmin` memang tidak
melihatnya. Tidak ada knob decoder yang bisa dipakai untuk kasus ini.

### Bentuk kesalahannya sama

`examples/frame_confusion.rs` membaca `.lab` hasil `--dump-labels` dan
mengelompokkan frame yang salah:

| Bentuk frame salah | campuran penuh | tanpa bass |
| --- | --- | --- |
| akar benar, terts salah | 18,2 % | 13,6 % |
| nada sama, akar lain | 0,0 % | 0,0 % |
| akar pindah ke salah satu nada referensi | 49,2 % | 52,9 % |
| lainnya | 32,6 % | 33,5 % |

Dari kelompok ketiga, sekitar setengahnya pindah tepat **b3** di atas akar
referensi: pasangan teratas di kedua korpus sama, `Xmin7` → mayor relatifnya
(`Bmin7` → `Dmaj`, `Amin7` → `Cmaj`). Model membuang nada terendah akor dan
menamai triad di atasnya — persis gejala yang dirasakan pendengar, dan bass
membuatnya lebih sering karena bass biasanya justru nada terendah itu.

Kalau seluruh kebingungan "minor 7 vs mayor relatif" bisa diputuskan benar,
`majmin` naik sampai 6,4 poin (campuran penuh) atau 8,1 poin (tanpa bass). Itu
lever terbesar yang tersisa, dan letaknya di model, bukan di decoder: keputusan
itu dibuat dari probabilitas head yang sudah melihat nadanya. Heuristik
pascaproses ("kalau ada energi b3 di bawah akar, sebut min7") akan menimpa model
pada bukti yang ambigu, dan tidak bisa dibuktikan tidak merusak korpus campuran
dalam satu siklus pengukuran. Karena itu tidak dikirim.

## Kalau ingin mengejar angka yang lebih tinggi

* **Korpus 44,1 kHz.** BabySlakh kehilangan seluruh pita di atas 8 kHz. Slakh2100
  (104 GB) atau render sendiri dari Lakh MIDI + soundfont menghilangkan perbedaan
  itu; selama belum, angka ini meremehkan performa di rekaman asli.
* **Model.** Pengganti model (bobot baru) adalah satu-satunya lever yang tersisa
  untuk akurasi akor, dan itu keputusan lisensi/ukuran APK tersendiri.
* **Lebih banyak lagu.** 18 klip cukup untuk menolak perubahan 0,3 poin, tidak
  cukup untuk memastikan perubahan 2 poin.
