//! Filter tampilan gaya CamScanner. Korsel menampilkan **11 mode** persis seperti
//! CamScanner: `Original`, `Lighten`, `Magic Color`, `Magic Pro`, `No Watermark`,
//! `No Shadow`, `No Handwriting`, `B&W`, `Eco`, `Grayscale`, `Invert`.
//! (`Sharpen` dan `Omni Fix` tetap ada di enum untuk kompatibilitas sesi lama,
//! tetapi tidak tampil di korsel.)
//!
//! Semua fungsi bekerja pada buffer RGBA (4 byte per piksel) di tempat. Resep
//! `B&W` mengikuti `document` (ambang adaptif) di spesifikasi §5.

/// Ubah ke grayscale dengan luminositas (BT.601), mempertahankan alpha.
pub fn grayscale(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let l = luma(px[0], px[1], px[2]);
        px[0] = l;
        px[1] = l;
        px[2] = l;
    }
}

/// Naikkan kecerahan dan kontras ringan. `brightness` dalam -1..1, `contrast`
/// pengali (1.0 = tetap).
pub fn brighten(rgba: &mut [u8], brightness: f32, contrast: f32) {
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let v = i as f32 / 255.0;
        let out = (v - 0.5) * contrast + 0.5 + brightness;
        *slot = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
}

/// Pertajam dengan unsharp mask (rata-rata kotak 3x3 sebagai blur).
pub fn sharpen(rgba: &mut [u8], width: u32, height: u32, amount: f32) {
    let (w, h) = (width as usize, height as usize);
    if w < 3 || h < 3 {
        return;
    }
    let src = rgba.to_vec();
    let blur = box_blur3(&src, w, h);
    for i in 0..w * h {
        for c in 0..3 {
            let idx = i * 4 + c;
            let v = src[idx] as f32;
            let b = blur[idx] as f32;
            let out = v + amount * (v - b);
            rgba[idx] = out.clamp(0.0, 255.0).round() as u8;
        }
    }
}

/// "Hemat" (Eco / Save Ink): hemat tinta cetak — buang informasi warna dengan
/// menjadikan abu-abu, lalu regangkan level supaya latar memutih dan
/// teks/garis menjadi pekat gelap. Meniru Eco CamScanner yang mengubah goresan
/// berwarna menjadi gelap di atas kertas putih (bukan mempertahankan warna).
pub fn economy(rgba: &mut [u8]) {
    // 1. Grayscale lebih dulu.
    for px in rgba.as_chunks_mut::<4>().0 {
        let l = luma(px[0], px[1], px[2]);
        px[0] = l;
        px[1] = l;
        px[2] = l;
    }
    // 2. Histogram luminositas (kini seragam di ketiga kanal).
    let mut hist = [0u32; 256];
    for px in rgba.as_chunks::<4>().0 {
        hist[px[0] as usize] += 1;
    }
    let total: u32 = rgba.len() as u32 / 4;
    if total == 0 {
        return;
    }
    let (mut lo, mut hi) = (0usize, 255usize);
    let (lo_target, hi_target) = ((total as f32 * 0.04) as u32, (total as f32 * 0.96) as u32);
    let mut acc = 0u32;
    for (v, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= lo_target {
            lo = v;
            break;
        }
    }
    acc = 0;
    for (v, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= hi_target {
            hi = v.max(lo + 1);
            break;
        }
    }
    // 3. Regangkan [lo, hi] → [0, 255] lalu pertajam kurva (gamma > 1) supaya
    //    teks/goresan pekat gelap, sementara latar tetap putih.
    let mut lut = [0u8; 256];
    let span = (hi - lo) as f32;
    for (i, slot) in lut.iter_mut().enumerate() {
        let v = ((i as f32 - lo as f32) / span).clamp(0.0, 1.0);
        let g = v.powf(1.45);
        *slot = (g * 255.0).round() as u8;
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
}

/// "Magic Color" ala CamScanner: ratakan pencahayaan (hilangkan bayangan),
/// putihkan latar kertas, lalu sedikit naikkan kontras dan saturasi supaya
/// warna tetap hidup — bukan hitam-putih.
pub fn magic_color(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }

    // 1. Luminositas sumber.
    let mut lum = vec![0u8; w * h];
    for (i, value) in lum.iter_mut().enumerate() {
        let p = i * 4;
        *value = luma(rgba[p], rgba[p + 1], rgba[p + 2]);
    }

    // 2. Integral image untuk rata-rata lokal: penduga cahaya latar.
    let mut integral = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row_sum = 0u64;
        for x in 0..w {
            row_sum += lum[y * w + x] as u64;
            integral[(y + 1) * (w + 1) + (x + 1)] = integral[y * (w + 1) + (x + 1)] + row_sum;
        }
    }

    // 3. Normalisasi cahaya, lalu kontras + saturasi.
    let radius = (w.min(h) / 10).max(6);
    for y in 0..h {
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let y0 = y.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let y1 = (y + radius + 1).min(h);
            let area = ((x1 - x0) * (y1 - y0)) as f64;
            let sum = integral[y1 * (w + 1) + x1] + integral[y0 * (w + 1) + x0]
                - integral[y0 * (w + 1) + x1]
                - integral[y1 * (w + 1) + x0];
            let bg = (sum as f64 / area).max(1.0);
            let gain = (255.0 / bg).clamp(1.0, 3.2);

            let p = (y * w + x) * 4;
            let chan = [
                rgba[p] as f64 * gain,
                rgba[p + 1] as f64 * gain,
                rgba[p + 2] as f64 * gain,
            ];
            let gray = 0.299 * chan[0] + 0.587 * chan[1] + 0.114 * chan[2];
            let g2 = (gray / 255.0).clamp(0.0, 1.0);
            for (c, v) in chan.into_iter().enumerate() {
                let t = (v / 255.0).clamp(0.0, 1.0);
                let c2 = ((t - 0.5) * 1.12 + 0.5).clamp(0.0, 1.0);
                let out = g2 + (c2 - g2) * 1.15;
                rgba[p + c] = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
}

/// Rata-rata kotak 3x3 pada kanal warna (alpha ditinggalkan apa adanya).
fn box_blur3(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = src.to_vec();
    for y in 0..h {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h - 1);
        for x in 0..w {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w - 1);
            for c in 0..3 {
                let mut sum = 0u32;
                let mut n = 0u32;
                for yy in y0..=y1 {
                    for xx in x0..=x1 {
                        sum += src[(yy * w + xx) * 4 + c] as u32;
                        n += 1;
                    }
                }
                out[(y * w + x) * 4 + c] = (sum / n) as u8;
            }
        }
    }
    out
}

/// Filter `Hitam Putih` (B&W): hilangkan bayangan dan cahaya tidak rata, lalu
/// pertajam teks menjadi hitam-putih.
///
/// 1. Grayscale.
/// 2. Rata-rata lokal lewat integral image, jendela ≈ 1/16 sisi terpendek.
/// 3. Piksel menjadi putih bila lebih terang dari `rata-rata * 0.92`, selain
///    itu hitam.
/// 4. Pelunakan tepi tipis (blur kotak 3x3) supaya teks tidak bergerigi.
pub fn document(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }

    // 1. Sumber luminositas.
    let mut lum = vec![0u8; w * h];
    for (i, value) in lum.iter_mut().enumerate() {
        let p = i * 4;
        *value = luma(rgba[p], rgba[p + 1], rgba[p + 2]);
    }

    // 2. Integral image (summed-area table), ukuran (w+1) x (h+1).
    let mut integral = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row_sum = 0u64;
        for x in 0..w {
            row_sum += lum[y * w + x] as u64;
            integral[(y + 1) * (w + 1) + (x + 1)] = integral[y * (w + 1) + (x + 1)] + row_sum;
        }
    }

    // 3. Ambang adaptif.
    let radius = (w.min(h) / 16).max(3);
    for y in 0..h {
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let y0 = y.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let y1 = (y + radius + 1).min(h);
            let area = ((x1 - x0) * (y1 - y0)) as u64;
            let sum = integral[y1 * (w + 1) + x1] + integral[y0 * (w + 1) + x0]
                - integral[y0 * (w + 1) + x1]
                - integral[y1 * (w + 1) + x0];
            let mean = sum as f64 / area as f64;
            let value = lum[y * w + x] as f64;
            let on = if value > mean * 0.90 { 255u8 } else { 0u8 };
            let p = (y * w + x) * 4;
            rgba[p] = on;
            rgba[p + 1] = on;
            rgba[p + 2] = on;
        }
    }

    // 4. Pelunakan tepi.
    soften_binary(rgba, w, h);
}

/// Praproses khusus OCR: ratakan pencahayaan (buang bayangan & cahaya tak
/// rata), lalu rentangkan kontras supaya tinta jadi gelap dan latar jadi putih
/// bersih. Hasilnya grayscale (tanpa binarisasi keras) karena inti OCR
/// (LSTM/Tesseract) paling akurat pada citra abu yang kontrasnya sudah bersih.
///
/// Berbeda dengan filter tampilan, fungsi ini tidak menyentuh estetika;
/// tujuannya semata memaksimalkan akurasi baca teks.
pub fn ocr_prepare(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }

    // 1. Luminositas.
    let mut lum = vec![0u8; w * h];
    for (i, value) in lum.iter_mut().enumerate() {
        let p = i * 4;
        *value = luma(rgba[p], rgba[p + 1], rgba[p + 2]);
    }

    // 2. Integral image (summed-area table) untuk penduga cahaya latar.
    let mut integral = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row_sum = 0u64;
        for x in 0..w {
            row_sum += lum[y * w + x] as u64;
            integral[(y + 1) * (w + 1) + (x + 1)] = integral[y * (w + 1) + (x + 1)] + row_sum;
        }
    }

    // 3. Rata pencahayaan: bagi tiap piksel dengan rata-rata lokal (jendela
    //    cukup besar agar hanya menangkap gradien cahaya, bukan teks).
    let radius = (w.min(h) / 8).max(8);
    let mut flat = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let y0 = y.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let y1 = (y + radius + 1).min(h);
            let area = ((x1 - x0) * (y1 - y0)) as f64;
            let sum = integral[y1 * (w + 1) + x1] + integral[y0 * (w + 1) + x0]
                - integral[y0 * (w + 1) + x1]
                - integral[y1 * (w + 1) + x0];
            let bg = (sum as f64 / area).max(1.0);
            let v = lum[y * w + x] as f64;
            flat[y * w + x] = ((v / bg) * 255.0).clamp(0.0, 255.0).round() as u8;
        }
    }

    // 4. Rentangkan kontras lewat persentil (2%..95%): tinta → hitam, kertas →
    //    putih, nilai di luar rentang dijepit.
    let mut hist = [0u32; 256];
    for &v in &flat {
        hist[v as usize] += 1;
    }
    let total = (w * h) as u32;
    let lo_pct = (total * 2 / 100).max(1);
    let hi_pct = (total * 95 / 100).min(total);
    let mut acc = 0u32;
    let mut lo = 0u8;
    for (i, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= lo_pct {
            lo = i as u8;
            break;
        }
    }
    let mut acc = 0u32;
    let mut hi = 255u8;
    for (i, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= hi_pct {
            hi = i as u8;
            break;
        }
    }
    let lo_f = lo as f64;
    let hi_f = (hi as f64).max(lo_f + 1.0);
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let t = (i as f64 - lo_f) / (hi_f - lo_f);
        *slot = (t.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    // 5. Tulis kembali sebagai grayscale (alpha dibiarkan).
    for (i, &v) in flat.iter().enumerate() {
        let o = lut[v as usize];
        let p = i * 4;
        rgba[p] = o;
        rgba[p + 1] = o;
        rgba[p + 2] = o;
    }
}

/// "Magic Pro" ala CamScanner: seperti Magic Color tetapi lebih tegas —
/// cahaya diratakan, latar diputihkan, kontras dan ketajaman dinaikkan.
pub fn magic_pro(rgba: &mut [u8], width: u32, height: u32) {
    magic_color(rgba, width, height);
    brighten(rgba, 0.02, 1.18);
    sharpen(rgba, width, height, 0.55);
}

/// "No Shadow": hilangkan bayangan dan cahaya tak rata dengan mengangkat
/// titik hitam, lalu pertahankan warna objek. Latar kertas menjadi putih rata.
pub fn no_shadow(rgba: &mut [u8], width: u32, height: u32) {
    magic_color(rgba, width, height);
    // Angkat hitam + dorong putih agar sisa bayangan pudar.
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let v = i as f32 / 255.0;
        let lifted = 0.06 + v * 0.94; // rentang 0.06..1.0
        let white = ((lifted - 0.72) / 0.28).clamp(0.0, 1.0); // dorong mendekati putih
        let out = (lifted + white * 0.12).clamp(0.0, 1.0);
        *slot = (out * 255.0).round() as u8;
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
}

/// "No Handwriting": buang goresan berwarna (pena biru/merah/penanda), sisakan
/// tinta cetak gelap netral di atas latar putih. Pendekatan: piksel dengan
/// kroma tinggi diputihkan; piksel netral diambang menjadi hitam/putih.
pub fn no_handwriting(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    // Rata cahaya dulu supaya ambang tidak bias bayangan.
    magic_color(rgba, w as u32, h as u32);
    for px in rgba.as_chunks_mut::<4>().0 {
        let (r, g, b) = (px[0] as i32, px[1] as i32, px[2] as i32);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let chroma = mx - mn;
        let l = luma(px[0], px[1], px[2]);
        let on = if chroma > 46 {
            // Goresan berwarna → buang (putih).
            255u8
        } else if l < 120 {
            // Tinta gelap netral → hitam.
            0u8
        } else {
            255u8
        };
        px[0] = on;
        px[1] = on;
        px[2] = on;
    }
    soften_binary(rgba, w, h);
}

/// "No Watermark": ratakan cahaya lalu hapus tanda air samar (teks/logo pucat
/// kelabu maupun berwarna) tanpa mengorbankan tinta cetak yang gelap.
///
/// Pendekatan: setelah perataan cahaya (`magic_color`), piksel terang diputihkan
/// (marka samar hilang), sedangkan piksel di rentang menengah didorong menuju
/// putih secara proporsional supaya sisa tanda air memudar. Isi gelap tetap.
pub fn no_watermark(rgba: &mut [u8], width: u32, height: u32) {
    magic_color(rgba, width, height);
    for px in rgba.as_chunks_mut::<4>().0 {
        let l = luma(px[0], px[1], px[2]);
        if l >= 200 {
            // Hampir putih → putih murni (buang sisa marka samar).
            px[0] = 255;
            px[1] = 255;
            px[2] = 255;
        } else if l >= 162 {
            // Marka samar/kelabu → tarik ke putih secara proporsional.
            let mix = (l as f32 - 162.0) / (200.0 - 162.0);
            for v in px.iter_mut().take(3) {
                let f = *v as f32;
                *v = (f + (255.0 - f) * mix).round() as u8;
            }
        }
    }
}

/// "Omni Fix": penyempurna serba-bisa (ala CamScanner). Perataan cahaya paling
/// agresif, latar dipaksa putih bersih, tinta ditarik lebih pekat, lalu
/// dipertajam — preset paling "bersih" sambil menjaga warna.
pub fn omni_fix(rgba: &mut [u8], width: u32, height: u32) {
    magic_color(rgba, width, height);
    // Kurva level: titik hitam diangkat, titik putih diturunkan ke ~0,9
    // supaya latar kertas menjadi putih rata dan teks lebih tegas.
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let v = i as f32 / 255.0;
        let out = ((v - 0.10) / 0.80).clamp(0.0, 1.0).powf(0.94);
        *slot = (out * 255.0).round() as u8;
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
    sharpen(rgba, width, height, 0.7);
}

/// "Invert": balik setiap kanal warna (efek film negatif).
pub fn invert(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = 255 - px[0];
        px[1] = 255 - px[1];
        px[2] = 255 - px[2];
    }
}

/// Penyetelan halus di atas filter terpilih (panel "sesuaikan" ala CamScanner).
///
/// Ketiga nilai berrentang `0..=100` dengan `50` sebagai netral. Urutannya:
/// kontras + kecerahan (satu LUT), lalu detail (pertajam bila >50, haluskan bila
/// <50). Aproksimasi dari mesin filter asli CamScanner.
pub fn apply_adjust(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    contrast: i32,
    brightness: i32,
    details: i32,
) {
    let c = contrast.clamp(0, 100) as f32;
    let b = brightness.clamp(0, 100) as f32;

    // 1. Kontras + kecerahan dalam satu LUT (lewati bila keduanya netral).
    if (c - 50.0).abs() > 0.5 || (b - 50.0).abs() > 0.5 {
        // Kontras 0..100 → pengali 0.5..1.5; kecerahan → geser -0.30..+0.30.
        let cf = 1.0 + (c - 50.0) / 50.0 * 0.5;
        let bf = (b - 50.0) / 50.0 * 0.30;
        let mut lut = [0u8; 256];
        for (i, slot) in lut.iter_mut().enumerate() {
            let v = i as f32 / 255.0;
            let out = (v - 0.5) * cf + 0.5 + bf;
            *slot = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        for px in rgba.as_chunks_mut::<4>().0 {
            px[0] = lut[px[0] as usize];
            px[1] = lut[px[1] as usize];
            px[2] = lut[px[2] as usize];
        }
    }

    // 2. Detail: >50 pertajam (unsharp), <50 haluskan (blur campur).
    let d = details.clamp(0, 100) as f32;
    if d > 50.5 {
        sharpen(rgba, width, height, (d - 50.0) / 50.0 * 1.2);
    } else if d < 49.5 {
        blur_blend(rgba, width, height, (50.0 - d) / 50.0);
    }
}

/// Campur gambar dengan versi blur kotak 3x3 sebesar `amount` (0..1). Dipakai
/// oleh "Detail" saat nilainya di bawah netral (menghaluskan).
fn blur_blend(rgba: &mut [u8], width: u32, height: u32, amount: f32) {
    let (w, h) = (width as usize, height as usize);
    if w < 3 || h < 3 || amount <= 0.0 {
        return;
    }
    let src = rgba.to_vec();
    let blur = box_blur3(&src, w, h);
    let a = amount.clamp(0.0, 1.0);
    for i in 0..w * h {
        for c in 0..3 {
            let idx = i * 4 + c;
            let v = src[idx] as f32;
            let bl = blur[idx] as f32;
            rgba[idx] = (v + (bl - v) * a).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn luma(r: u8, g: u8, b: u8) -> u8 {
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Blur kotak 3x3 ringan pada kanal abu. Dipakai hanya oleh filter `Dokumen`
/// agar tepi huruf tidak bergerigi tajam.
fn soften_binary(rgba: &mut [u8], w: usize, h: usize) {
    let n = w * h;
    let mut src = vec![0u8; n];
    for (i, value) in src.iter_mut().enumerate() {
        *value = rgba[i * 4];
    }

    let mut out = src.clone();
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            let mut count = 0u32;
            let y_start = y.saturating_sub(1);
            let y_end = (y + 1).min(h - 1);
            let x_start = x.saturating_sub(1);
            let x_end = (x + 1).min(w - 1);
            for yy in y_start..=y_end {
                for xx in x_start..=x_end {
                    sum += src[yy * w + xx] as u32;
                    count += 1;
                }
            }
            out[y * w + x] = (sum / count) as u8;
        }
    }

    for (i, value) in out.iter().enumerate() {
        rgba[i * 4] = *value;
        rgba[i * 4 + 1] = *value;
        rgba[i * 4 + 2] = *value;
    }
}
