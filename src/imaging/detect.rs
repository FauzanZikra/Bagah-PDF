//! Deteksi batas dokumen otomatis (auto cut).
//!
//! Alur: grayscale → blur kotak → magnitudo Sobel → ambang "tepi kuat"
//! (persentil) → **Transformasi Hough** untuk menemukan garis-garis lurus
//! dominan → susun kandidat segi empat dari 4 garis → beri skor
//! (dukungan tepi di sepanjang sisi + kepersegian + luas) → pilih terbaik.
//!
//! Kunci ketahanannya terhadap teks/logo: teks menghasilkan banyak tepi
//! **pendek** dengan beragam arah, sehingga suara Hough-nya tersebar; tepi
//! kertas adalah **garis panjang** yang mengumpulkan suara di sedikit sel,
//! jadi hanya tepi kertas yang lolos sebagai garis dominan. Kandidat lalu
//! divalidasi harus benar-benar menyerupai persegi (sisi berhadapan sejajar,
//! sudut ~90°). Bila tidak ada kandidat yang meyakinkan, kembalikan `None`
//! supaya pemanggil mempertahankan potongan penuh — lebih aman daripada
//! memotong salah.
//!
//! Koordinat hasil relatif 0..1, urut kiri-atas, kanan-atas, kanan-bawah,
//! kiri-bawah (TL, TR, BR, BL).

/// Semua ambang di bawah ini disetel untuk gambar hasil pengecilan dengan
/// sisi terpanjang sekitar 480 px (lihat `DETECT_SIDE`).
/// Persentil gradien yang dipertahankan sebagai tepi kuat (0..1).
const EDGE_KEEP_FRACTION: f64 = 0.10;
/// Ambang minimum mutlak magnitudo tepi (mencegah derau pada gambar rata).
const EDGE_MIN_MAG: f64 = 22.0;
/// Sudut garis Hough (langkah 1,5°; cukup halus untuk ambang sejajar 22°).
const HOUGH_THETA_BINS: usize = 120;
/// Langkah jarak (rho) Hough dalam piksel.
const HOUGH_RHO_STEP: f64 = 2.0;
/// Toleransi jarak pikiran terhadap garis saat menghitung rentang ruas (px).
const HOUGH_RHO_TOL: f64 = 3.0;
/// Sudut minimum antara dua garis agar dianggap "sejajar" (derajat).
const PARALLEL_TOL_DEG: f64 = 22.0;
/// Rentang sudut antara dua pasangan agar dianggap saling tegak lurus.
const PERP_MIN_DEG: f64 = 58.0;
const PERP_MAX_DEG: f64 = 122.0;
/// Panjang minimum sebuah ruas garis (relatif terhadap sisi pendek gambar).
const MIN_LINE_LEN_FRAC: f64 = 0.34;

/// Cari empat sudut dokumen dari buffer RGBA (urutan TL, TR, BR, BL; 0..1).
pub fn document_corners(rgba: &[u8], w: usize, h: usize) -> Option<[(f64, f64); 4]> {
    if w < 32 || h < 32 || rgba.len() < w * h * 4 {
        return None;
    }

    // 1. Grayscale + blur kotak radius 1: cukup meredam derau JPEG halus tanpa
    //    menghapus tepi lembut (mis. bayangan/tepi berangsur pada kertas).
    let gray = to_gray(rgba, w, h);
    let blur = box_blur(&gray, w, h, 1);

    // 2. Magnitudo gradien Sobel.
    let mag = sobel_mag(&blur, w, h);

    // 3. Ambang "tepi kuat": ambil sebagian kecil piksel bergradien tertinggi.
    let thr = strong_threshold(&mag, w, h);
    let edges = collect_edges(&mag, w, h, thr);
    if edges.len() < 80 {
        return None;
    }
    let support = dilate_mask(&edges, w, h, 2);

    // 4. Garis-garis dominan lewat Hough. Untuk menjaga kecepatan di ponsel,
    //    suara diambil dari subsampel titik tepi bila titiknya banyak (kualitas
    //    garis hampir sama karena tepi tebal menghasilkan beberapa piksel).
    let stride = if edges.len() > 4000 { 2 } else { 1 };
    let hough_pts: Vec<(f64, f64)> = edges.iter().step_by(stride).copied().collect();
    let mut lines = hough_lines(&hough_pts, w, h, 22);
    let min_len = MIN_LINE_LEN_FRAC * (w.min(h) as f64);
    lines.retain(|l| l.len >= min_len);
    if lines.len() < 4 {
        return None;
    }

    // 5. Kandidat segi empat + pemilihan terbaik.
    best_quad(&lines, &support, w, h)
}

fn to_gray(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut gray = vec![0u8; w * h];
    for (i, g) in gray.iter_mut().enumerate() {
        let p = i * 4;
        *g = luma(rgba[p], rgba[p + 1], rgba[p + 2]);
    }
    gray
}

fn luma(r: u8, g: u8, b: u8) -> u8 {
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Rata-rata kotak berjari-jari `radius` lewat integral image.
fn box_blur(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    let mut integ = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0u64;
        for x in 0..w {
            row += src[y * w + x] as u64;
            integ[(y + 1) * (w + 1) + (x + 1)] = integ[y * (w + 1) + (x + 1)] + row;
        }
    }
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let y0 = y.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let y1 = (y + radius + 1).min(h);
            let area = ((x1 - x0) * (y1 - y0)) as u64;
            let s = integ[y1 * (w + 1) + x1] + integ[y0 * (w + 1) + x0]
                - integ[y0 * (w + 1) + x1]
                - integ[y1 * (w + 1) + x0];
            out[y * w + x] = (s / area) as u8;
        }
    }
    out
}

/// Magnitudo gradien Sobel (0..60000), tepi gambar diset 0.
fn sobel_mag(src: &[u8], w: usize, h: usize) -> Vec<u16> {
    let mut mag = vec![0u16; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let gx = -(src[i - w - 1] as i32) + (src[i - w + 1] as i32) - 2 * (src[i - 1] as i32)
                + 2 * (src[i + 1] as i32)
                - (src[i + w - 1] as i32)
                + (src[i + w + 1] as i32);
            let gy = -(src[i - w - 1] as i32) - 2 * (src[i - w] as i32) - (src[i - w + 1] as i32)
                + (src[i + w - 1] as i32)
                + 2 * (src[i + w] as i32)
                + (src[i + w + 1] as i32);
            let m = ((gx * gx + gy * gy) as f64).sqrt();
            mag[i] = m.min(60000.0) as u16;
        }
    }
    mag
}

/// Ambang tepi kuat lewat histogram: pertahankan `EDGE_KEEP_FRACTION` piksel
/// bergradien tertinggi, tidak pernah di bawah `EDGE_MIN_MAG`.
fn strong_threshold(mag: &[u16], w: usize, h: usize) -> f64 {
    const BINS: usize = 600;
    let scale = BINS as f64 / 60000.0;
    let mut hist = [0u64; 600];
    let mut total = 0u64;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let v = mag[y * w + x] as usize;
            hist[(v as f64 * scale) as usize] += 1;
            total += 1;
        }
    }
    let need = (EDGE_KEEP_FRACTION * total as f64).ceil() as u64;
    let mut acc = 0u64;
    for bin in (0..BINS).rev() {
        acc += hist[bin];
        if acc >= need {
            let bin_top = ((bin + 1) as f64 / scale).min(60000.0);
            return bin_top.max(EDGE_MIN_MAG);
        }
    }
    EDGE_MIN_MAG
}

/// Kumpulkan piksel tepi (x, y) dengan magnitudo ≥ `thr`.
fn collect_edges(mag: &[u16], w: usize, h: usize, thr: f64) -> Vec<(f64, f64)> {
    let thr = thr as u16;
    let mut pts = Vec::new();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            if mag[y * w + x] >= thr {
                pts.push((x as f64, y as f64));
            }
        }
    }
    pts
}

/// Peta boolean "dekat tepi" (dilatasi radius `r`) untuk menguji dukungan.
fn dilate_mask(points: &[(f64, f64)], w: usize, h: usize, r: i32) -> Vec<bool> {
    let mut mask = vec![false; w * h];
    for &(x, y) in points {
        let (cx, cy) = (x.round() as i32, y.round() as i32);
        for dy in -r..=r {
            for dx in -r..=r {
                let (px, py) = (cx + dx, cy + dy);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    mask[py as usize * w + px as usize] = true;
                }
            }
        }
    }
    mask
}

/// Garis lurus terdeteksi Hough beserta rentang ruasnya.
struct Line {
    rho: f64,
    theta: f64, // radian
    cos: f64,
    sin: f64,
    /// Rentang proyeksi tepi sepanjang arah garis (batas ruas).
    tmin: f64,
    tmax: f64,
    len: f64,
}

/// Transformasi Hough: cari garis dominan (dibalik sebagai `Line`).
fn hough_lines(points: &[(f64, f64)], w: usize, h: usize, max_lines: usize) -> Vec<Line> {
    let diag = ((w * w + h * h) as f64).sqrt();
    let rho_max = diag;
    let n_rho = ((2.0 * rho_max / HOUGH_RHO_STEP).ceil() as usize) + 1;
    let n_theta = HOUGH_THETA_BINS;
    let cos_t: Vec<f64> = (0..n_theta)
        .map(|t| ((t as f64) * std::f64::consts::PI / n_theta as f64).cos())
        .collect();
    let sin_t: Vec<f64> = (0..n_theta)
        .map(|t| ((t as f64) * std::f64::consts::PI / n_theta as f64).sin())
        .collect();

    let mut acc = vec![0u32; n_theta * n_rho];
    for &(x, y) in points {
        for t in 0..n_theta {
            let rho = x * cos_t[t] + y * sin_t[t];
            let ri = ((rho + rho_max) / HOUGH_RHO_STEP).round() as i64;
            if ri >= 0 && (ri as usize) < n_rho {
                acc[t * n_rho + ri as usize] += 1;
            }
        }
    }

    // Puncak: hanya pertahankan maksimum lokal per kolom sudut (di sumbu rho),
    // lalu urutkan suara menurun dan lakukan non-max suppression.
    let max_votes = acc.iter().copied().max().unwrap_or(0);
    let min_votes = ((max_votes as f64 * 0.12) as u32).max(12);
    let mut cells: Vec<(u32, usize, usize)> = Vec::new();
    for t in 0..n_theta {
        let base = t * n_rho;
        for ri in 1..n_rho - 1 {
            let v = acc[base + ri];
            if v >= min_votes && v >= acc[base + ri - 1] && v >= acc[base + ri + 1] {
                cells.push((v, t, ri));
            }
        }
    }
    cells.sort_by_key(|c| std::cmp::Reverse(c.0));

    let theta_tol = 4usize;
    let mut peaks: Vec<(usize, usize, u32)> = Vec::new();
    for (v, t, ri) in cells {
        let clash = peaks.iter().any(|&(pt, pr, _)| {
            let dt = (t as isize - pt as isize).unsigned_abs();
            let dt = dt.min(n_theta - dt);
            let dr = (ri as isize - pr as isize).unsigned_abs();
            dt <= theta_tol && dr <= 3
        });
        if !clash {
            peaks.push((t, ri, v));
            if peaks.len() >= max_lines {
                break;
            }
        }
    }

    // Hitung rentang ruas tiap puncak lewat proyeksi tepi yang dekat garis.
    let mut lines = Vec::new();
    for (t, ri, _votes) in peaks {
        let theta = (t as f64) * std::f64::consts::PI / n_theta as f64;
        let (c, s) = (cos_t[t], sin_t[t]);
        let rho = ri as f64 * HOUGH_RHO_STEP - rho_max;
        // Arah garis: tegak lurus normal (cos, sin).
        let (dx, dy) = (-s, c);
        let mut tmin = f64::INFINITY;
        let mut tmax = f64::NEG_INFINITY;
        for &(x, y) in points {
            if (x * c + y * s - rho).abs() <= HOUGH_RHO_TOL {
                let tt = x * dx + y * dy;
                tmin = tmin.min(tt);
                tmax = tmax.max(tt);
            }
        }
        if !tmin.is_finite() || tmax <= tmin {
            continue;
        }
        lines.push(Line {
            rho,
            theta,
            cos: c,
            sin: s,
            tmin,
            tmax,
            len: tmax - tmin,
        });
    }
    lines
}

/// Perpotongan dua garis tak hingga; `None` bila hampir sejajar.
fn intersect(a: &Line, b: &Line) -> Option<(f64, f64)> {
    let det = a.cos * b.sin - a.sin * b.cos;
    if det.abs() < 1e-6 {
        return None;
    }
    let x = (a.rho * b.sin - b.rho * a.sin) / det;
    let y = (a.cos * b.rho - b.cos * a.rho) / det;
    Some((x, y))
}

/// Selisih sudut dua garis (derajat), 0..90 (sejajar = 0, tegak lurus = 90).
fn angle_gap_deg(a: f64, b: f64) -> f64 {
    let mut d = (a - b).to_degrees() % 180.0;
    if d < 0.0 {
        d += 180.0;
    }
    if d > 90.0 {
        d = 180.0 - d;
    }
    d
}

/// Susun kandidat segi empat dari 4 garis lalu pilih skor terbaik.
fn best_quad(lines: &[Line], support: &[bool], w: usize, h: usize) -> Option<[(f64, f64); 4]> {
    let n = lines.len();
    if n < 4 {
        return None;
    }
    let (fw, fh) = (w as f64, h as f64);
    let mut best: Option<(f64, [(f64, f64); 4])> = None;

    // Setiap 4 garis: ada 3 cara membagi jadi dua pasang. Pasangan pertama dan
    // kedua harus hampir sejajar di dalam dirinya dan hampir tegak lurus
    // antar-pasangan.
    for i in 0..n - 3 {
        for j in i + 1..n - 2 {
            for k in j + 1..n - 1 {
                for l in k + 1..n {
                    let parts = [[(i, j), (k, l)], [(i, k), (j, l)], [(i, l), (j, k)]];
                    for part in parts {
                        if let Some(poly) = try_partition(lines, &part, support, fw, fh) {
                            let score = poly.0;
                            if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                                best = Some((score, poly.1));
                            }
                        }
                    }
                }
            }
        }
    }

    best.and_then(|(score, poly)| if score >= 0.45 { Some(poly) } else { None })
}

/// Coba bentuk segi empat dari dua pasangan garis; kembalikan (skor, sudut).
fn try_partition(
    lines: &[Line],
    part: &[(usize, usize); 2],
    support: &[bool],
    fw: f64,
    fh: f64,
) -> Option<(f64, [(f64, f64); 4])> {
    let (a1, a2) = (lines.get(part[0].0)?, lines.get(part[0].1)?);
    let (b1, b2) = (lines.get(part[1].0)?, lines.get(part[1].1)?);

    // Tiap pasangan harus hampir sejajar; tiap garis pasangan-A harus hampir
    // tegak lurus terhadap tiap garis pasangan-B (uji silang, agar benar untuk
    // sudut yang membungkus di 0°/180°).
    if angle_gap_deg(a1.theta, a2.theta) > PARALLEL_TOL_DEG {
        return None;
    }
    if angle_gap_deg(b1.theta, b2.theta) > PARALLEL_TOL_DEG {
        return None;
    }
    for (x, y) in [(a1, b1), (a1, b2), (a2, b1), (a2, b2)] {
        let gap = angle_gap_deg(x.theta, y.theta);
        if !(PERP_MIN_DEG..=PERP_MAX_DEG).contains(&gap) {
            return None;
        }
    }

    // Empat sudut = perpotongan tiap garis pasangan-A dengan tiap pasangan-B.
    let c00 = intersect(a1, b1)?;
    let c01 = intersect(a1, b2)?;
    let c10 = intersect(a2, b1)?;
    let c11 = intersect(a2, b2)?;

    // Tiap sudut harus berada dalam rentang ruas kedua garisnya (dengan margin).
    let margin = 0.10 * (fw * fw + fh * fh).sqrt();
    for (corner, la, lb) in [(c00, a1, b1), (c01, a1, b2), (c10, a2, b1), (c11, a2, b2)] {
        if !on_segment(la, corner, margin) || !on_segment(lb, corner, margin) {
            return None;
        }
    }

    let corners = [c00, c01, c10, c11];
    // Harus di dalam/di sekitar bingkai.
    for &(x, y) in &corners {
        if x < -0.05 * fw || x > 1.05 * fw || y < -0.05 * fh || y > 1.05 * fh {
            return None;
        }
    }

    let poly_px = order_corners(corners);
    if !is_convex(&poly_px) {
        return None;
    }

    // Normalisasi ke 0..1.
    let poly = [
        (poly_px[0].0 / fw, poly_px[0].1 / fh),
        (poly_px[1].0 / fw, poly_px[1].1 / fh),
        (poly_px[2].0 / fw, poly_px[2].1 / fh),
        (poly_px[3].0 / fw, poly_px[3].1 / fh),
    ];

    let area = quad_area(&poly);
    if !(0.08..=0.97).contains(&area) {
        return None;
    }

    // Sisi minimum (relatif terhadap sisi pendek gambar).
    let (mut lmin, mut lmax) = (f64::INFINITY, 0.0f64);
    for k in 0..4 {
        let a = poly[k];
        let b = poly[(k + 1) % 4];
        let len = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        lmin = lmin.min(len);
        lmax = lmax.max(len);
    }
    if lmin < 0.14 {
        return None;
    }

    // Dukungan tepi: pecah tiap sisi jadi beberapa titik, hitung fraksi titik
    // yang berada di dekat piksel tepi.
    let support_frac = edge_support(&poly, support, fw as usize, fh as usize, 20);
    if support_frac < 0.82 {
        return None;
    }

    // Kepersegian: panjang sisi berhadapan mirip + sudut ~90°.
    let rect = rectangularity(&poly);
    if rect < 0.55 {
        return None;
    }

    let area_norm = ((area - 0.08) / (0.6 - 0.08)).clamp(0.0, 1.0);
    let score = support_frac * rect * (0.55 + 0.45 * area_norm);
    Some((score, poly))
}

/// Apakah proyeksi `p` ke garis `l` berada dalam rentang ruas (margin `m`).
fn on_segment(l: &Line, p: (f64, f64), m: f64) -> bool {
    let (dx, dy) = (-l.sin, l.cos);
    let t = p.0 * dx + p.1 * dy;
    t >= l.tmin - m && t <= l.tmax + m
}

/// Fraksi titik sampel sepanjang keliling yang berada dekat tepi.
fn edge_support(
    poly: &[(f64, f64); 4],
    support: &[bool],
    w: usize,
    h: usize,
    per_side: usize,
) -> f64 {
    let mut hit = 0usize;
    let mut total = 0usize;
    for k in 0..4 {
        let a = poly[k];
        let b = poly[(k + 1) % 4];
        for s in 0..per_side {
            let t = (s as f64 + 0.5) / per_side as f64;
            let x = (a.0 + (b.0 - a.0) * t) * w as f64;
            let y = (a.1 + (b.1 - a.1) * t) * h as f64;
            let px = x.round() as i64;
            let py = y.round() as i64;
            total += 1;
            if px >= 0
                && py >= 0
                && (px as usize) < w
                && (py as usize) < h
                && support[py as usize * w + px as usize]
            {
                hit += 1;
            }
        }
    }
    hit as f64 / total.max(1) as f64
}

/// Ukuran "kepersegian" 0..1 (1 = persegi sempurna).
fn rectangularity(poly: &[(f64, f64); 4]) -> f64 {
    let mut lens = [0.0f64; 4];
    for k in 0..4 {
        let a = poly[k];
        let b = poly[(k + 1) % 4];
        lens[k] = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    }
    // Nisbah panjang sisi berhadapan (0-2 dan 1-3).
    let r02 = lens[0].min(lens[2]) / lens[0].max(lens[2]).max(1e-9);
    let r13 = lens[1].min(lens[3]) / lens[1].max(lens[3]).max(1e-9);
    // Sudut di tiap sudut.
    let mut ang_score = 0.0;
    for k in 0..4 {
        let prev = poly[(k + 3) % 4];
        let cur = poly[k];
        let next = poly[(k + 1) % 4];
        let v1 = (prev.0 - cur.0, prev.1 - cur.1);
        let v2 = (next.0 - cur.0, next.1 - cur.1);
        let n1 = (v1.0 * v1.0 + v1.1 * v1.1).sqrt().max(1e-9);
        let n2 = (v2.0 * v2.0 + v2.1 * v2.1).sqrt().max(1e-9);
        let cosang = ((v1.0 * v2.0 + v1.1 * v2.1) / (n1 * n2)).clamp(-1.0, 1.0);
        // cos 90° = 0 → skor 1; cos 0°/180° = ±1 → skor 0.
        ang_score += 1.0 - cosang.abs();
    }
    ang_score /= 4.0;
    (r02 + r13 + ang_score) / 3.0
}

/// Urutkan empat sudut menjadi TL, TR, BR, BL memakai kombinasi x±y.
fn order_corners(q: [(f64, f64); 4]) -> [(f64, f64); 4] {
    let mut tl = q[0];
    let mut tr = q[0];
    let mut br = q[0];
    let mut bl = q[0];
    let (mut tl_v, mut tr_v) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut br_v, mut bl_v) = (f64::NEG_INFINITY, f64::INFINITY);
    for &p in &q {
        let s = p.0 + p.1;
        let d = p.0 - p.1;
        if s < tl_v {
            tl_v = s;
            tl = p;
        }
        if s > br_v {
            br_v = s;
            br = p;
        }
        if d > tr_v {
            tr_v = d;
            tr = p;
        }
        if d < bl_v {
            bl_v = d;
            bl = p;
        }
    }
    [tl, tr, br, bl]
}

/// Cek empat titik membentuk kuadrilateral cembung (bukan menyilang).
fn is_convex(p: &[(f64, f64); 4]) -> bool {
    let mut sign = 0.0;
    for i in 0..4 {
        let a = p[i];
        let b = p[(i + 1) % 4];
        let c = p[(i + 2) % 4];
        let cr = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if cr.abs() < 1e-6 {
            return false;
        }
        if sign == 0.0 {
            sign = cr.signum();
        } else if cr.signum() != sign {
            return false;
        }
    }
    true
}

/// Luas segi empat lewat rumus sepatu (shoelace).
fn quad_area(p: &[(f64, f64); 4]) -> f64 {
    let mut s = 0.0;
    for i in 0..4 {
        let a = p[i];
        let b = p[(i + 1) % 4];
        s += a.0 * b.1 - b.0 * a.1;
    }
    (s / 2.0).abs()
}
