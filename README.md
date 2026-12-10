# Bagah-PDF

Aplikasi pemindai dokumen (scan) yang berjalan **sepenuhnya offline di browser**:
memotret atau memilih gambar, merapikannya (potong, putar, filter, tempelan),
lalu mengekspornya menjadi satu berkas PDF. Tidak ada server dan tidak ada
unggahan.

- Antarmuka: **Bahasa Indonesia**. Kode dan komentar: Inggris.
- Teknologi: **Rust + Leptos 0.8 (CSR) + Trunk**, Canvas, `pdf-writer`, IndexedDB.
- Penerapan: aset di-*host* sendiri (CSP tanpa CDN saat berjalan).

## Isi repo

| Berkas / folder | Keterangan |
|---|---|
| `pindai-ke-pdf/` | Sumber aplikasi (crate `be-pdf`). Lihat `pindai-ke-pdf/README.md`. |
| `pindai-ke-pdf-spec.md` | Spesifikasi lengkap untuk membangun aplikasi. |

Tidak disertakan (lihat `.gitignore`): APK CamScanner dan tangkapan layarnya
(bahan referensi pihak ketiga), folder `target/` dan `dist/` (hasil build).

## Menjalankan

```powershell
cd pindai-ke-pdf
trunk serve            # pengembangan
trunk build --release  # produksi -> pindai-ke-pdf/dist
```

Catatan arsitektur dan keputusan desain ada di
[`pindai-ke-pdf/DECISIONS.md`](pindai-ke-pdf/DECISIONS.md).
