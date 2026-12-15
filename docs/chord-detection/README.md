# Serah-terima desain deteksi chord

Folder ini adalah paket dokumen untuk diserahkan ke AI coding agent (atau engineer)
supaya mereka bisa mengimplementasikan deteksi chord tanpa perlu melihat APK,
binary, atau percakapan sebelumnya.

## Isi

| Berkas | Untuk siapa | Isi |
|---|---|---|
| `SPEC-chord-detection.md` | agent | spesifikasi lengkap: pipeline, parameter, kontrak, test |
| `AGENT-BRIEF.md` | agent | instruksi kerja: aturan, urutan milestone, definition of done |
| `EVAL.md` | siapa pun yang mengubah mesin | cara mengukur akurasi, korpus, dan hasil 1.1.6 |
| `schemas/analysis-result.schema.json` | agent + kode | kontrak JSON keluaran |
| `README.md` | Anda | berkas ini |

## Tiga cara menyerahkan

### A. Repo yang sama (paling andal)

Agent diberi akses ke folder proyek. Cukup satu instruksi:

> Baca `docs/chord-detection/AGENT-BRIEF.md` lalu kerjakan. Ikuti
> `docs/chord-detection/SPEC-chord-detection.md`. Mulai dari Milestone 1,
> berhenti dan laporkan sebelum lanjut ke Milestone 3.

Agent akan membaca sendiri berkas yang dirujuk. Ini yang paling sedikit
kehilangan konteks.

### B. Unggah tiga berkas

Lampirkan `SPEC-chord-detection.md`, `AGENT-BRIEF.md`, dan
`schemas/analysis-result.schema.json`. Jangan hanya mengunggah SPEC: brief berisi
aturan kerja dan definition of done yang mencegah agent "berkreasi" di luar lingkup.

### C. Tempel di chat

Tempel isi `AGENT-BRIEF.md` lebih dulu, lalu SPEC. Urutannya penting: agent perlu
tahu cara bekerja sebelum tahu detail teknis. Skema JSON bisa diringkas sebagai
tabel bila tidak bisa dilampirkan.

## Kenapa format ini, bukan satu dokumen panjang

1. **Satu berkas masuk.** Agent butuh satu pintu: "baca ini dulu". Dokumen yang
   saling merujuk tanpa entry point membuat agent menebak urutan baca.
2. **Kontrak eksplisit.** Skema JSON + antarmuka Kotlin menghapus ambiguitas
   "bentuk hasilnya seperti apa".
3. **Label bukti.** `[V]` / `[I]` / `[R]` mencegah agent menyamakan dugaan dengan
   fakta — masalah paling umum saat menyerahkan hasil reverse engineering.
4. **Definition of done + milestone.** Agent berhenti di batas yang jelas, bukan
   menulis 8.000 baris lalu menyerahkan sesuatu yang tidak bisa dijalankan.
5. **Angka, bukan narasi.** "Bobot fase `[1,1000,10,10]`" bisa diimplementasikan;
   "model memihak ketukan kuat" tidak.

## Yang perlu Anda putuskan sebelum mulai

| Keputusan | Default di SPEC | Kapan diubah |
|---|---|---|
| Jalur implementasi | 6A (template matching, tanpa model) | ubah ke 6B bila sudah punya dataset berlabel |
| Runtime model | ONNX Runtime Android | TFLite bila tim sudah memakainya |
| Bahasa | Kotlin (proyek ini) | — |
| Cakupan awal | Milestone 1–2 saja | — |

## Yang **tidak** ada di paket ini

- Bobot model milik pihak ketiga (tidak boleh didistribusikan).
- Kode dari APK.
- Dataset audio berlabel.

Kekosongan itu disengaja dan sudah diakomodasi oleh jalur 6A.
