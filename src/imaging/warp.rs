//! Homografi 4 titik ke persegi panjang (koreksi perspektif).
//!
//! Sudut masukan adalah koordinat piksel pada gambar sumber, urut
//! TL, TR, BR, BL. Keluaran adalah gambar persegi panjang hasil "diluruskan".
//! Untuk tiap piksel keluaran kita hitung koordinat sumber lewat homografi
//! (persegi satuan → segi empat), lalu ambil sampel bilinear. Ini sesuai
//! pipeline di `docs/bagah-pdf-spec.md` §5.

/// Ukuran keluaran (lebar, tinggi) yang wajar untuk segi empat `corners`.
///
/// Lebar diambil dari sisi atas/bawah yang lebih panjang, tinggi dari sisi
/// kiri/kanan yang lebih panjang, supaya isi tidak terpotong.
pub fn output_size(corners: &[(f64, f64); 4]) -> (usize, usize) {
    let (tl, tr, br, bl) = (corners[0], corners[1], corners[2], corners[3]);
    let top = dist(tl, tr);
    let bottom = dist(bl, br);
    let left = dist(tl, bl);
    let right = dist(tr, br);
    let w = top.max(bottom).round().max(1.0) as usize;
    let h = left.max(right).round().max(1.0) as usize;
    (w, h)
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Luruskan segi empat `corners` (koordinat piksel sumber) menjadi persegi
/// panjang `ow` x `oh`. `src` adalah buffer RGBA berukuran `sw` x `sh`.
pub fn quad_to_rect(
    src: &[u8],
    sw: usize,
    sh: usize,
    corners: &[(f64, f64); 4],
    ow: usize,
    oh: usize,
) -> Vec<u8> {
    let mut out = vec![0u8; ow * oh * 4];
    if ow == 0 || oh == 0 || sw == 0 || sh == 0 {
        return out;
    }
    let m = square_to_quad(corners);
    for y in 0..oh {
        let v = (y as f64 + 0.5) / oh as f64;
        for x in 0..ow {
            let u = (x as f64 + 0.5) / ow as f64;
            let (sx, sy) = apply(&m, u, v);
            let px = sample(src, sw, sh, sx, sy);
            let o = (y * ow + x) * 4;
            out[o..o + 4].copy_from_slice(&px);
        }
    }
    out
}

/// Koefisien homografi yang memetakan persegi satuan ke `q`
/// (TL, TR, BR, BL → (0,0), (1,0), (1,1), (0,1)). Rumus Heckbert.
fn square_to_quad(q: &[(f64, f64); 4]) -> [f64; 8] {
    let (x0, y0) = q[0];
    let (x1, y1) = q[1];
    let (x2, y2) = q[2];
    let (x3, y3) = q[3];

    let sx = x0 - x1 + x2 - x3;
    let sy = y0 - y1 + y2 - y3;

    // Bila kedua suku hampir nol, segi empat adalah jajar genjang → affine.
    if sx.abs() < 1e-9 && sy.abs() < 1e-9 {
        return [x1 - x0, x3 - x0, x0, y1 - y0, y3 - y0, y0, 0.0, 0.0];
    }

    let dx1 = x1 - x2;
    let dx2 = x3 - x2;
    let dy1 = y1 - y2;
    let dy2 = y3 - y2;
    let den = dx1 * dy2 - dx2 * dy1;
    let g = (sx * dy2 - dx2 * sy) / den;
    let h = (dx1 * sy - sx * dy1) / den;

    [
        x1 - x0 + g * x1,
        x3 - x0 + h * x3,
        x0,
        y1 - y0 + g * y1,
        y3 - y0 + h * y3,
        y0,
        g,
        h,
    ]
}

/// Terapkan homografi `m` pada titik `(u, v)` dalam persegi satuan.
fn apply(m: &[f64; 8], u: f64, v: f64) -> (f64, f64) {
    let den = m[6] * u + m[7] * v + 1.0;
    (
        (m[0] * u + m[1] * v + m[2]) / den,
        (m[3] * u + m[4] * v + m[5]) / den,
    )
}

/// Ambil sampel bilinear dari buffer RGBA, dengan penjepitan ke tepi.
fn sample(src: &[u8], w: usize, h: usize, x: f64, y: f64) -> [u8; 4] {
    let x = x.clamp(0.0, (w as f64) - 1.0);
    let y = y.clamp(0.0, (h as f64) - 1.0);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;

    let mut out = [0u8; 4];
    for (c, slot) in out.iter_mut().enumerate() {
        let p00 = src[(y0 * w + x0) * 4 + c] as f64;
        let p10 = src[(y0 * w + x1) * 4 + c] as f64;
        let p01 = src[(y1 * w + x0) * 4 + c] as f64;
        let p11 = src[(y1 * w + x1) * 4 + c] as f64;
        let top = p00 * (1.0 - fx) + p10 * fx;
        let bot = p01 * (1.0 - fx) + p11 * fx;
        *slot = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
    }
    out
}
