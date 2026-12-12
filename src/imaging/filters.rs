//! Filter tampilan gaya CamScanner. Korsel menampilkan **11 mode** persis seperti
//! CamScanner: `Original`, `Lighten`, `Magic Color`, `Magic Pro`, `No Watermark`,
//! `No Shadow`, `No Handwriting`, `B&W`, `Eco`, `Grayscale`, `Invert`.
//! (`Sharpen` dan `Omni Fix` tetap ada di enum untuk kompatibilitas sesi lama,
//! tetapi tidak tampil di korsel.)
//!
//! ## Metode (bukan meniru gambar)
//!
//! Mesin filter CamScanner ada di `.so` native (ARM) dan sebagian di server/NN
//! (`shadow_net`, `color_enhance`, "Super Filter"), jadi resep bit-identiknya
//! tidak portabel. Karena itu resep di sini **mereproduksi metode**, bukan
//! menyalin gambar:
//!
//! - **Perataan cahaya / buang bayangan.** Estimasi medan cahaya latar dengan
//!   rata-rata lokal **hanya dari piksel latar** (dua lintasan ala *ZigZag*,
//!   Bloechle 2024; padanan `deshadow`/`shadow_net` di `.so`), lalu setiap kanal
//!   dibagi medan itu — bayangan hilang tanpa mengorbankan warna objek.
//! - **Penghitaman adaptif.** Binarisasi **Sauvola** (rata-rata + simpangan baku
//!   lokal lewat integral image) — cara yang sama dipakai ScanTailor/unpaper,
//!   lebih tahan noda & cahaya tak rata daripada ambang rata-rata.
//! - **Pertajam.** Unsharp mask dengan blur kotak separable (`sharpEnhance`).
//! - **Warna.** White balance *gray-world* + saturasi di ruang luma untuk
//!   `Magic Color`/`Magic Pro` (padanan `enhance_color`).
//!
//! Rujukan metode: ZigZag (ACM DocEng 2024), `debleed`, `unpaper`, `HDPA`
//! (Sauvola via integral image), ScanTailor Advanced.
//!
//! Semua fungsi bekerja pada buffer RGBA (4 byte per piksel) di tempat dan
//! mempertahankan kanal alpha.

/// Jari-jari jendela estimasi cahaya, relatif terhadap sisi terpendek.
fn bg_radius(w: usize, h: usize, div: usize) -> usize {
    (w.min(h) / div).max(6)
}

/// Luminositas BT.601 (0..255).
fn luma(r: u8, g: u8, b: u8) -> u8 {
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Kanvas luminositas dari buffer RGBA.
fn to_gray(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut gray = vec![0u8; w * h];
    for (i, g) in gray.iter_mut().enumerate() {
        let p = i * 4;
        *g = luma(rgba[p], rgba[p + 1], rgba[p + 2]);
    }
    gray
}

/// Blur kotak separable (running sum) pada bidang `f32`; piksel tepi dijepit.
/// Kompleksitas O(n) tak bergantung ukuran jendela.
fn box_blur_f32(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if w == 0 || h == 0 {
        return src.to_vec();
    }
    // Jendela tidak boleh lebih besar dari gambar (running sum mengandaikan
    // jendela utuh); jepit agar tetap benar pada gambar kecil.
    let r = r.min(w.saturating_sub(1) / 2).min(h.saturating_sub(1) / 2);
    if r == 0 {
        return src.to_vec();
    }
    let win = (2 * r + 1) as f32;

    // Lintasan horizontal.
    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        let row = &src[y * w..y * w + w];
        let out = &mut tmp[y * w..y * w + w];
        let mut sum = r as f32 * row[0];
        for k in 0..=r {
            sum += row[k.min(w - 1)];
        }
        for x in 0..w {
            out[x] = sum / win;
            let add = row[(x + r + 1).min(w - 1)];
            let sub = row[x.saturating_sub(r)];
            sum += add - sub;
        }
    }

    // Lintasan vertikal.
    let mut out = vec![0f32; w * h];
    for x in 0..w {
        let mut sum = r as f32 * tmp[x];
        for k in 0..=r {
            sum += tmp[k.min(h - 1) * w + x];
        }
        for y in 0..h {
            out[y * w + x] = sum / win;
            let add = tmp[(y + r + 1).min(h - 1) * w + x];
            let sub = tmp[y.saturating_sub(r) * w + x];
            sum += add - sub;
        }
    }
    out
}

/// Estimasi medan pencahayaan (kecerahan kertas) dari kanal abu.
///
/// Metode **persentil blok** (seperti penaksir latar ScanTailor/unpaper): citra
/// dibagi menjadi blok-blok kecil; tiap blok diambil nilai **persentil tinggi**
/// (kertas adalah mayoritas terang di blok itu) sebagai terang latar lokal. Grid
/// kasar dihaluskan lalu **diinterpolasi bilinear** ke ukuran penuh. Karena tiap
/// blok bersifat lokal, medan cahaya mengikuti gradien bayangan dengan baik;
/// sedangkan teks gelap (minoritas) tidak menekan penduga — lebih tahan gradien
/// daripada rata-rata berjendela besar yang merembet antar sisi halaman.
fn estimate_background(gray: &[u8], w: usize, h: usize, _div: usize) -> Vec<f32> {
    let block = (w.min(h) / 24).max(8);
    let gw = w.div_ceil(block);
    let gh = h.div_ceil(block);
    let mut coarse = vec![255f32; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let x0 = gx * block;
            let y0 = gy * block;
            let x1 = (x0 + block).min(w);
            let y1 = (y0 + block).min(h);
            let mut hist = [0u32; 256];
            let mut cnt = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    hist[gray[y * w + x] as usize] += 1;
                    cnt += 1;
                }
            }
            let target = (cnt * 80 / 100).max(1);
            let mut acc = 0u32;
            let mut v = 255u8;
            for (i, &c) in hist.iter().enumerate() {
                acc += c;
                if acc >= target {
                    v = i as u8;
                    break;
                }
            }
            coarse[gy * gw + gx] = v as f32;
        }
    }

    // Haluskan grid kasar (3x3) agar transisi antar blok tidak bergaris.
    let mut sm = coarse.clone();
    for gy in 0..gh {
        for gx in 0..gw {
            let mut sum = 0f32;
            let mut n = 0f32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let yy = gy as i32 + dy;
                    let xx = gx as i32 + dx;
                    if yy >= 0 && yy < gh as i32 && xx >= 0 && xx < gw as i32 {
                        sum += coarse[yy as usize * gw + xx as usize];
                        n += 1.0;
                    }
                }
            }
            sm[gy * gw + gx] = sum / n;
        }
    }

    // Interpolasi bilinear ke ukuran penuh.
    let mut bg = vec![0f32; w * h];
    for y in 0..h {
        let fy = (y as f32 + 0.5) / block as f32 - 0.5;
        let gy0 = fy.floor().max(0.0) as usize;
        let gy1 = (gy0 + 1).min(gh - 1);
        let ty = (fy - fy.floor()).clamp(0.0, 1.0);
        for x in 0..w {
            let fx = (x as f32 + 0.5) / block as f32 - 0.5;
            let gx0 = fx.floor().max(0.0) as usize;
            let gx1 = (gx0 + 1).min(gw - 1);
            let tx = (fx - fx.floor()).clamp(0.0, 1.0);
            let top = sm[gy0 * gw + gx0] * (1.0 - tx) + sm[gy0 * gw + gx1] * tx;
            let bot = sm[gy1 * gw + gx0] * (1.0 - tx) + sm[gy1 * gw + gx1] * tx;
            bg[y * w + x] = (top * (1.0 - ty) + bot * ty).max(1.0);
        }
    }
    bg
}

/// Bagi tiap kanal warna dengan medan cahaya (memutihkan latar, menyamakan
/// pencahayaan, warna objek tetap). Setara operasi "divide" pada `debleed`.
fn normalize_color(rgba: &mut [u8], bg: &[f32]) {
    for (i, b) in bg.iter().enumerate() {
        // Batasi penguatan agar halaman gelap (mis. isi blok hitam) tidak
        // "diangkat" berlebihan; kertas normal hanya sedikit di bawah 1 karakter.
        let gain = (255.0 / b.max(1.0)).min(3.0);
        let p = i * 4;
        for slot in rgba[p..p + 3].iter_mut() {
            *slot = (*slot as f32 * gain).clamp(0.0, 255.0) as u8;
        }
    }
}

/// White balance *gray-world*: netralkan warna latar (kertas tampak putih
/// netral). `strength` 0..1 mengatur seberapa kuat koreksi diterapkan.
fn white_balance(rgba: &mut [u8], strength: f32) {
    let n = rgba.len() / 4;
    if n == 0 {
        return;
    }
    let (mut sr, mut sg, mut sb) = (0u64, 0u64, 0u64);
    for px in rgba.as_chunks::<4>().0 {
        sr += px[0] as u64;
        sg += px[1] as u64;
        sb += px[2] as u64;
    }
    let (mr, mg, mb) = (
        sr as f64 / n as f64,
        sg as f64 / n as f64,
        sb as f64 / n as f64,
    );
    if mr < 1.0 || mg < 1.0 || mb < 1.0 {
        return;
    }
    let gray = (mr + mg + mb) / 3.0;
    let st = strength.clamp(0.0, 1.0) as f64;
    let gain = [
        1.0 + (gray / mr - 1.0) * st,
        1.0 + (gray / mg - 1.0) * st,
        1.0 + (gray / mb - 1.0) * st,
    ];
    for px in rgba.as_chunks_mut::<4>().0 {
        for c in 0..3 {
            px[c] = (px[c] as f64 * gain[c]).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Atur saturasi warna terhadap luma (1.0 = tetap).
fn saturate(rgba: &mut [u8], factor: f32) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let l = 0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32;
        for slot in px.iter_mut().take(3) {
            *slot = (l + (*slot as f32 - l) * factor).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Terapkan tabel 256 entri ke ketiga kanal warna (alpha tetap).
fn apply_rgb_lut(rgba: &mut [u8], lut: &[u8; 256]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
}

/// LUT kontras (pengali, 1.0 = tetap) + kecerahan (geser, -1..1).
fn tone_lut(contrast: f32, brightness: f32) -> [u8; 256] {
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let v = i as f32 / 255.0;
        let out = (v - 0.5) * contrast + 0.5 + brightness;
        *slot = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    lut
}

/// LUT rentang level: `[lo, hi] → [0, 255]` lalu dikoreksi gamma.
fn levels_lut(lo: f32, hi: f32, gamma: f32) -> [u8; 256] {
    let span = (hi - lo).max(1.0);
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let t = ((i as f32 - lo) / span).clamp(0.0, 1.0);
        *slot = (t.powf(gamma) * 255.0).round() as u8;
    }
    lut
}

/// LUT rentang otomatis (percentile) dari histogram kanal abu.
fn auto_level_lut(gray: &[u8], lo_pct: u32, hi_pct: u32) -> [u8; 256] {
    let mut hist = [0u32; 256];
    for &v in gray {
        hist[v as usize] += 1;
    }
    let total: u32 = gray.len() as u32;
    if total == 0 {
        return levels_lut(0.0, 255.0, 1.0);
    }
    let lo_target = (total * lo_pct / 100).max(1);
    let hi_target = (total * hi_pct / 100).min(total);
    let (mut lo, mut hi) = (0usize, 255usize);
    let mut acc = 0u32;
    for (v, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= lo_target {
            lo = v;
            break;
        }
    }
    acc = 0;
    for (v, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= hi_target {
            hi = v.max(lo + 1);
            break;
        }
    }
    levels_lut(lo as f32, hi as f32, 1.0)
}

/// Binarisasi Sauvola pada kanal abu (`rgba` sudah grayscale). Ambang lokal
/// `T = m·(1 + k·(s/R − 1))`; piksel di atas `T` menjadi putih, sisanya hitam.
/// Rata-rata `m` dan simpangan baku `s` dihitung lewat integral image.
fn sauvola(rgba: &mut [u8], w: usize, h: usize, k: f64, dyn_range: f64) {
    if w < 3 || h < 3 {
        return;
    }
    // Integral image nilai dan nilai-kuadrat.
    let mut integ = vec![0u64; (w + 1) * (h + 1)];
    let mut integ2 = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let (mut rs, mut rs2) = (0u64, 0u64);
        for x in 0..w {
            let g = rgba[(y * w + x) * 4] as u64;
            rs += g;
            rs2 += g * g;
            integ[(y + 1) * (w + 1) + (x + 1)] = integ[y * (w + 1) + (x + 1)] + rs;
            integ2[(y + 1) * (w + 1) + (x + 1)] = integ2[y * (w + 1) + (x + 1)] + rs2;
        }
    }

    let radius = ((w.min(h) / 24).max(6)) as isize;
    for y in 0..h {
        for x in 0..w {
            let x0 = (x as isize - radius).max(0) as usize;
            let y0 = (y as isize - radius).max(0) as usize;
            let x1 = ((x as isize + radius + 1).min(w as isize)) as usize;
            let y1 = ((y as isize + radius + 1).min(h as isize)) as usize;
            let area = ((x1 - x0) * (y1 - y0)) as f64;
            let s = integ[y1 * (w + 1) + x1] + integ[y0 * (w + 1) + x0]
                - integ[y0 * (w + 1) + x1]
                - integ[y1 * (w + 1) + x0];
            let s2 = integ2[y1 * (w + 1) + x1] + integ2[y0 * (w + 1) + x0]
                - integ2[y0 * (w + 1) + x1]
                - integ2[y1 * (w + 1) + x0];
            let mean = s as f64 / area;
            let var = (s2 as f64 / area - mean * mean).max(0.0);
            let std = var.sqrt();
            let t = mean * (1.0 + k * (std / dyn_range - 1.0));
            let value = rgba[(y * w + x) * 4] as f64;
            let on = if value > t { 255u8 } else { 0u8 };
            let p = (y * w + x) * 4;
            rgba[p] = on;
            rgba[p + 1] = on;
            rgba[p + 2] = on;
        }
    }
}

/// Median 3x3 pada kanal abu: buang bintik (salt/pepper) sisa binarisasi.
fn despeckle_gray(rgba: &mut [u8], w: usize, h: usize) {
    let n = w * h;
    if n == 0 {
        return;
    }
    let src: Vec<u8> = (0..n).map(|i| rgba[i * 4]).collect();
    let mut out = src.clone();
    for y in 0..h {
        for x in 0..w {
            let mut v = [0u8; 9];
            let mut c = 0;
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let xx = (x as i64 + dx).clamp(0, w as i64 - 1) as usize;
                    let yy = (y as i64 + dy).clamp(0, h as i64 - 1) as usize;
                    v[c] = src[yy * w + xx];
                    c += 1;
                }
            }
            v.sort_unstable();
            out[y * w + x] = v[4];
        }
    }
    for i in 0..n {
        let g = out[i];
        rgba[i * 4] = g;
        rgba[i * 4 + 1] = g;
        rgba[i * 4 + 2] = g;
    }
}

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
    apply_rgb_lut(rgba, &tone_lut(contrast, brightness));
}

/// Pertajam dengan unsharp mask (blur kotak separable sebagai penduga blur).
pub fn sharpen(rgba: &mut [u8], width: u32, height: u32, amount: f32) {
    let (w, h) = (width as usize, height as usize);
    if w < 3 || h < 3 || amount <= 0.0 {
        return;
    }
    for c in 0..3 {
        let chan: Vec<f32> = (0..w * h).map(|i| rgba[i * 4 + c] as f32).collect();
        let blur = box_blur_f32(&chan, w, h, 1);
        for i in 0..w * h {
            let v = chan[i];
            let out = v + amount * (v - blur[i]);
            rgba[i * 4 + c] = out.clamp(0.0, 255.0).round() as u8;
        }
    }
}

/// "Hemat" (Eco / Save Ink): ratakan cahaya, buang informasi warna (hemat
/// tinta), rentangkan kontras otomatis supaya latar memutih dan teks pekat.
pub fn economy(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 8));
    // Ratakan cahaya pada kanal abu, lalu tulis kembali sebagai grayscale.
    let mut flat = vec![0u8; w * h];
    for i in 0..w * h {
        flat[i] = ((gray[i] as f32 / bg[i].max(1.0)) * 255.0).clamp(0.0, 255.0) as u8;
    }
    let lut = auto_level_lut(&flat, 3, 97);
    for i in 0..w * h {
        let o = lut[flat[i] as usize];
        let p = i * 4;
        rgba[p] = o;
        rgba[p + 1] = o;
        rgba[p + 2] = o;
    }
}

/// "Magic Color" ala CamScanner: ratakan pencahayaan (hilangkan bayangan),
/// netralkan putih kertas, lalu naikkan kontras + saturasi supaya warna tetap
/// hidup — bukan hitam-putih.
pub fn magic_color(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 8));
    normalize_color(rgba, &bg);
    white_balance(rgba, 0.6);
    saturate(rgba, 1.18);
    apply_rgb_lut(rgba, &tone_lut(1.06, 0.0));
    sharpen(rgba, width, height, 0.5);
}

/// Filter `Hitam Putih` (B&W): ratakan cahaya, lalu binarisasi adaptif Sauvola
/// agar teks menjadi hitam pekat di atas latar putih bersih. Bintik dibuang
/// (median) lalu tepi huruf dilembutkan sedikit supaya tidak bergerigi.
pub fn document(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 8));
    for i in 0..w * h {
        let o = ((gray[i] as f32 / bg[i].max(1.0)) * 255.0).clamp(0.0, 255.0) as u8;
        let p = i * 4;
        rgba[p] = o;
        rgba[p + 1] = o;
        rgba[p + 2] = o;
    }
    sauvola(rgba, w, h, 0.28, 128.0);
    despeckle_gray(rgba, w, h);
    soften_binary(rgba, w, h);
}

/// Praproses khusus OCR: ratakan pencahayaan (buang bayangan & cahaya tak
/// rata), lalu rentangkan kontras supaya tinta jadi gelap dan latar jadi putih
/// bersih. Hasilnya grayscale (tanpa binarisasi keras) karena inti OCR
/// (LSTM/Tesseract) paling akurat pada citra abu yang kontrasnya sudah bersih.
pub fn ocr_prepare(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 8));
    let mut flat = vec![0u8; w * h];
    for i in 0..w * h {
        flat[i] = ((gray[i] as f32 / bg[i].max(1.0)) * 255.0).clamp(0.0, 255.0) as u8;
    }
    let lut = auto_level_lut(&flat, 2, 96);
    for i in 0..w * h {
        let o = lut[flat[i] as usize];
        let p = i * 4;
        rgba[p] = o;
        rgba[p + 1] = o;
        rgba[p + 2] = o;
    }
}

/// "Magic Pro" ala CamScanner: seperti Magic Color tetapi lebih tegas —
/// cahaya diratakan lebih agresif, putih kertas dinetralkan, kontras dan
/// ketajaman dinaikkan (cocok untuk struk, kartu nama, teks padat).
pub fn magic_pro(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 10));
    normalize_color(rgba, &bg);
    white_balance(rgba, 0.7);
    saturate(rgba, 1.28);
    apply_rgb_lut(rgba, &tone_lut(1.16, 0.02));
    sharpen(rgba, width, height, 0.7);
}

/// "No Shadow": hilangkan bayangan dan cahaya tak rata dengan perataan cahaya
/// paling agresif, lalu angkat titik hitam supaya sisa bayangan pudar; warna
/// objek tetap.
pub fn no_shadow(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 6));
    normalize_color(rgba, &bg);
    white_balance(rgba, 0.5);
    // Angkat titik hitam + dorong putih agar sisa bayangan memudar.
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let v = i as f32 / 255.0;
        let lifted = 0.05 + v * 0.95;
        let white = ((lifted - 0.70) / 0.30).clamp(0.0, 1.0);
        *slot = ((lifted + white * 0.12).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    apply_rgb_lut(rgba, &lut);
    sharpen(rgba, width, height, 0.35);
}

/// "No Handwriting": buang goresan berwarna (pena/penanda), sisakan tinta
/// cetak gelap netral. Setelah perataan cahaya, piksel ber-kroma tinggi
/// diputihkan; sisanya diambang Sauvola agar teks cetak tetap pekat.
pub fn no_handwriting(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 8));
    normalize_color(rgba, &bg);
    // Goresan berwarna → putih (buang), sebelum binarisasi.
    for px in rgba.as_chunks_mut::<4>().0 {
        let (r, g, b) = (px[0] as i32, px[1] as i32, px[2] as i32);
        let chroma = r.max(g).max(b) - r.min(g).min(b);
        if chroma > 44 {
            px[0] = 255;
            px[1] = 255;
            px[2] = 255;
        } else {
            let l = luma(px[0], px[1], px[2]);
            px[0] = l;
            px[1] = l;
            px[2] = l;
        }
    }
    sauvola(rgba, w, h, 0.22, 128.0);
    despeckle_gray(rgba, w, h);
    soften_binary(rgba, w, h);
}

/// "No Watermark": ratakan cahaya lalu hapus tanda air samar (teks/logo pucat
/// kelabu) tanpa mengorbankan tinta cetak yang gelap.
pub fn no_watermark(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 8));
    normalize_color(rgba, &bg);
    white_balance(rgba, 0.6);
    for px in rgba.as_chunks_mut::<4>().0 {
        let l = luma(px[0], px[1], px[2]);
        if l >= 204 {
            px[0] = 255;
            px[1] = 255;
            px[2] = 255;
        } else if l >= 158 {
            let mix = (l as f32 - 158.0) / (204.0 - 158.0);
            for v in px.iter_mut().take(3) {
                let f = *v as f32;
                *v = (f + (255.0 - f) * mix).round() as u8;
            }
        }
    }
    sharpen(rgba, width, height, 0.3);
}

/// "Omni Fix": penyempurna serba-bisa (ala CamScanner). Perataan cahaya paling
/// agresif, putih kertas dinetralkan, level ditarik lalu dipertajam — preset
/// paling "bersih" sambil menjaga warna.
pub fn omni_fix(rgba: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let gray = to_gray(rgba, w, h);
    let bg = estimate_background(&gray, w, h, bg_radius(w, h, 8));
    normalize_color(rgba, &bg);
    white_balance(rgba, 0.7);
    saturate(rgba, 1.10);
    apply_rgb_lut(rgba, &levels_lut(26.0, 230.0, 0.95));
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
        let cf = 1.0 + (c - 50.0) / 50.0 * 0.5;
        let bf = (b - 50.0) / 50.0 * 0.30;
        apply_rgb_lut(rgba, &tone_lut(cf, bf));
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
    let a = amount.clamp(0.0, 1.0);
    if w < 3 || h < 3 || a <= 0.0 {
        return;
    }
    for c in 0..3 {
        let chan: Vec<f32> = (0..w * h).map(|i| rgba[i * 4 + c] as f32).collect();
        let blur = box_blur_f32(&chan, w, h, 1);
        for i in 0..w * h {
            let v = chan[i];
            rgba[i * 4 + c] = (v + (blur[i] - v) * a).round().clamp(0.0, 255.0) as u8;
        }
    }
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
