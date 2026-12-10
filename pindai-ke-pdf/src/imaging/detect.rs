//! Deteksi tepi otomatis untuk menebak sudut dokumen (auto cut).
//!
//! Alur: grayscale → blur → Sobel → ambang → convex hull → segi empat
//! ber-area maksimum. Hasil di koordinat relatif 0..1 (TL, TR, BR, BL). Bila
//! tepi tidak cukup jelas, kembalikan `None` supaya pemanggil mempertahankan
//! potongan penuh (lebih aman daripada memotong salah).

/// Jumlah maksimum titik hull yang diuji (batas kerja brute force).
const MAX_HULL: usize = 60;

/// Cari empat sudut dokumen dari buffer RGBA. Koordinat relatif 0..1, urut
/// kiri-atas, kanan-atas, kanan-bawah, kiri-bawah.
pub fn document_corners(rgba: &[u8], w: usize, h: usize) -> Option<[(f64, f64); 4]> {
    if w < 24 || h < 24 || rgba.len() < w * h * 4 {
        return None;
    }

    // 1. Grayscale.
    let mut gray = vec![0u8; w * h];
    for (i, g) in gray.iter_mut().enumerate() {
        let p = i * 4;
        *g = luma(rgba[p], rgba[p + 1], rgba[p + 2]);
    }

    // 2. Blur kotak (radius 2) supaya tepi lebih stabil terhadap derau JPEG.
    let blur = box_blur(&gray, w, h, 2);

    // 3. Magnitudo gradien Sobel + statistiknya.
    let mut mag = vec![0u16; w * h];
    let mut sum = 0u64;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let gx = -(blur[i - w - 1] as i32) + (blur[i - w + 1] as i32)
                - 2 * (blur[i - 1] as i32)
                + 2 * (blur[i + 1] as i32)
                - (blur[i + w - 1] as i32)
                + (blur[i + w + 1] as i32);
            let gy =
                -(blur[i - w - 1] as i32) - 2 * (blur[i - w] as i32) - (blur[i - w + 1] as i32)
                    + (blur[i + w - 1] as i32)
                    + 2 * (blur[i + w] as i32)
                    + (blur[i + w + 1] as i32);
            let m = ((gx * gx + gy * gy) as f64).sqrt();
            mag[i] = m.min(60000.0) as u16;
            sum += mag[i] as u64;
        }
    }

    let count = ((w - 2) * (h - 2)) as f64;
    let mean = sum as f64 / count;
    let mut var = 0.0f64;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let d = mag[y * w + x] as f64 - mean;
            var += d * d;
        }
    }
    let std = (var / count).sqrt();
    let thresh = (mean + 0.8 * std).max(28.0);

    // 4. Titik tepi kuat.
    let mut pts: Vec<(f64, f64)> = Vec::new();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            if mag[y * w + x] as f64 >= thresh {
                pts.push((x as f64, y as f64));
            }
        }
    }
    if pts.len() < 40 {
        return None;
    }

    // 5. Convex hull, lalu ringkas dan batasi jumlah titik.
    let hull = convex_hull(&mut pts);
    if hull.len() < 4 {
        return None;
    }
    let hull = simplify(&hull, 1.5);
    let hull = cap_points(&hull, MAX_HULL);
    if hull.len() < 4 {
        return None;
    }

    // 6. Segi empat ber-area maksimum di dalam hull.
    let quad = max_area_quad(&hull)?;

    // 7. Urutkan TL, TR, BR, BL lalu normalisasi.
    let (fw, fh) = (w as f64, h as f64);
    let poly = order_corners(quad).map(|(x, y)| (x / fw, y / fh));

    // 8. Saring hasil tak masuk akal (terlalu kecil / hampir seluruh bingkai).
    let area = quad_area(&poly);
    if !(0.10..=0.985).contains(&area) {
        return None;
    }
    for k in 0..4 {
        let a = poly[k];
        let b = poly[(k + 1) % 4];
        let len = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        if len < 0.12 {
            return None;
        }
    }
    Some(poly)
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

/// Convex hull (Andrew monotone chain), urut berlawanan jarum jam.
fn convex_hull(points: &mut Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    points.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    });
    points.dedup();
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f64, f64)> = Vec::with_capacity(n + 1);
    for &p in points.iter() {
        while hull.len() >= 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    let lower = hull.len() + 1;
    for &p in points.iter().rev() {
        while hull.len() >= lower && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop();
    hull
}

/// Buang titik yang hampir segaris dengan tetangganya (detik jarak tegak lurus).
fn simplify(pts: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    let n = pts.len();
    if n <= 4 {
        return pts.to_vec();
    }
    let mut keep = vec![true; n];
    for i in 0..n {
        let a = pts[(i + n - 1) % n];
        let b = pts[i];
        let c = pts[(i + 1) % n];
        if perp_dist(b, a, c) < tol {
            keep[i] = false;
        }
    }
    let out: Vec<(f64, f64)> = pts
        .iter()
        .enumerate()
        .filter(|(i, _)| keep[*i])
        .map(|(_, p)| *p)
        .collect();
    if out.len() >= 4 {
        out
    } else {
        pts.to_vec()
    }
}

/// Jarak tegak lurus titik `p` ke garis `a`–`b`.
fn perp_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return (p.0 - a.0).hypot(p.1 - a.1);
    }
    ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / len
}

/// Batasi jumlah titik dengan mengambil sampel merata.
fn cap_points(pts: &[(f64, f64)], max: usize) -> Vec<(f64, f64)> {
    if pts.len() <= max {
        return pts.to_vec();
    }
    let n = pts.len();
    (0..max).map(|i| pts[i * n / max]).collect()
}

/// Segi empat ber-area maksimum dari titik-titik hull (brute force; hull kecil).
fn max_area_quad(pts: &[(f64, f64)]) -> Option<[(f64, f64); 4]> {
    let n = pts.len();
    if n < 4 {
        return None;
    }
    let mut best = 0.0f64;
    let mut quad = None;
    for i in 0..n - 3 {
        for j in i + 1..n - 2 {
            for k in j + 1..n - 1 {
                for l in k + 1..n {
                    let p = [pts[i], pts[j], pts[k], pts[l]];
                    let area = quad_area(&p);
                    if area > best {
                        best = area;
                        quad = Some(p);
                    }
                }
            }
        }
    }
    quad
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
