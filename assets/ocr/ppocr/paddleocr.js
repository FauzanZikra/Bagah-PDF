/*! PaddleOCR (PP-OCR) offline pipeline untuk Bagah-PDF.
 *
 * 100% luring: ONNX Runtime Web + model PP-OCR (det v4, rec latin v3) + kamus
 * semuanya di-host dari origin sendiri (tidak ada panggilan ke CDN). Berkas ini
 * mengimplementasikan tahap praproses deteksi, pasca-proses DB, koreksi
 * perspektif (homografi), pengenalan (CTC), dan perakitan teks.
 *
 * Mengekspos:  window.PaddleOCR.recognize(blob, onProgress) -> Promise<string>
 *   - blob       : gambar (Blob) yang sudah dipotong + diputar.
 *   - onProgress : opsional, dipanggil dengan (fraksi 0..1) untuk bilah kemajuan.
 */
(function () {
  "use strict";

  // Basis URL relatif terhadap berkas skrip ini sendiri (tahan sub-path).
  var SELF = (document.currentScript && document.currentScript.src) || "";
  var BASE = SELF
    ? SELF.replace(/[?#].*$/, "").replace(/[^/]*$/, "")
    : new URL("assets/ocr/ppocr/", document.baseURI).href;

  // --- Parameter deteksi (selaras PaddleOCR/RapidOCR) ---
  var DET_SIDE = 960; // sisi terpanjang untuk deteksi (kelipatan 32)
  var DET_MEAN = [0.485, 0.456, 0.406];
  var DET_STD = [0.229, 0.224, 0.225];
  var DET_THRESH = 0.3; // ambang peta peluang
  var BOX_THRESH = 0.5; // skor minimum kotak
  var UNCLIP = 1.6; // rasio pemuaian kotak (unclip)
  var MIN_SIDE = 5; // sisi minimum kotak (piksel deteksi)
  var MAX_BOXES = 200;

  // --- Parameter pengenalan ---
  var REC_HEIGHT = 48;
  var REC_MAX_WIDTH = 1400;

  var state = null; // { det, rec, dict } setelah model dimuat

  // ---------------------------------------------------------------------------
  // Utilitas
  // ---------------------------------------------------------------------------
  function loadScript(src) {
    return new Promise(function (resolve, reject) {
      var s = document.createElement("script");
      s.src = src;
      s.onload = function () {
        resolve();
      };
      s.onerror = function () {
        reject(new Error("gagal memuat " + src));
      };
      document.head.appendChild(s);
    });
  }

  function clamp(v, lo, hi) {
    return v < lo ? lo : v > hi ? hi : v;
  }

  // ---------------------------------------------------------------------------
  // Pemuat luring (lazy): ORT, lalu sesi model + kamus.
  // ---------------------------------------------------------------------------
  function ensureOrt() {
    if (window.ort && window.ort.InferenceSession) return Promise.resolve();
    return loadScript(BASE + "ort/ort.min.js").then(function () {
      var ort = window.ort;
      ort.env.wasm.numThreads = 1; // tanpa SharedArrayBuffer / COOP+COEP
      ort.env.wasm.simd = true;
      ort.env.wasm.wasmPaths = BASE + "ort/";
      if (ort.env.logLevel) ort.env.logLevel = "error";
    });
  }

  function ensureModels(onProgress) {
    if (state) return Promise.resolve(state);
    return ensureOrt()
      .then(function () {
        var ort = window.ort;
        var opts = { executionProviders: ["wasm"], graphOptimizationLevel: "all" };
        return Promise.all([
          ort.InferenceSession.create(BASE + "models/det.onnx", opts),
          ort.InferenceSession.create(BASE + "models/rec.onnx", opts),
          fetch(BASE + "latin_dict.txt").then(function (r) {
            return r.text();
          }),
        ]);
      })
      .then(function (arr) {
        var dict = arr[2].split(/\r?\n/);
        if (dict.length && dict[dict.length - 1] === "") dict.pop();
        state = { det: arr[0], rec: arr[1], dict: dict };
        if (onProgress) onProgress(0.3);
        return state;
      });
  }

  // ---------------------------------------------------------------------------
  // Gambar
  // ---------------------------------------------------------------------------
  function blobToImageData(blob) {
    return createImageBitmap(blob).then(function (bmp) {
      var w = bmp.width,
        h = bmp.height;
      var canvas = new OffscreenCanvas(w, h);
      var ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(bmp, 0, 0);
      bmp.close();
      return { data: ctx.getImageData(0, 0, w, h).data, w: w, h: h };
    });
  }

  // Menggambar ulang citra sumber ke ukuran (nw, nh) lalu kembalikan RGBA.
  function resizeRGBA(src, nw, nh) {
    var canvas = new OffscreenCanvas(nw, nh);
    var ctx = canvas.getContext("2d", { willReadFrequently: true });
    var tmp = new OffscreenCanvas(src.w, src.h);
    var tctx = tmp.getContext("2d");
    tctx.putImageData(new ImageData(src.data, src.w, src.h), 0, 0);
    ctx.drawImage(tmp, 0, 0, nw, nh);
    return ctx.getImageData(0, 0, nw, nh).data;
  }

  // ---------------------------------------------------------------------------
  // Deteksi teks (DB)
  // ---------------------------------------------------------------------------
  function buildDetTensor(rgba, w, h) {
    var data = new Float32Array(3 * w * h);
    var plane = w * h;
    for (var i = 0, p = 0; i < plane; i++, p += 4) {
      var r = rgba[p] / 255,
        g = rgba[p + 1] / 255,
        b = rgba[p + 2] / 255;
      data[i] = (r - DET_MEAN[0]) / DET_STD[0];
      data[plane + i] = (g - DET_MEAN[1]) / DET_STD[1];
      data[2 * plane + i] = (b - DET_MEAN[2]) / DET_STD[2];
    }
    return data;
  }

  // ---------------------------------------------------------------------------
  // Pasca-proses DB: ambang → komponen terhubung → persegi minimum → skor →
  // unclip. Mengembalikan daftar { corners:[[x,y] x4] di ruang sumber, score }.
  // ---------------------------------------------------------------------------
  function dbPostprocess(map, w, h, sw, sh) {
    // Beberapa ekspor memberi logit; peta peluang bernilai 0..1.
    var maxv = 0;
    for (var k = 0; k < map.length; k++) if (map[k] > maxv) maxv = map[k];
    var logistic = maxv > 1.5;

    var n = w * h;
    var bin = new Uint8Array(n);
    for (var i = 0; i < n; i++) {
      var v = map[i];
      if (logistic) v = 1 / (1 + Math.exp(-v));
      bin[i] = v > DET_THRESH ? 1 : 0;
    }

    // Union-find 4-konektivitas.
    var parent = new Int32Array(n).fill(-1);
    function find(x) {
      var r = x;
      while (parent[r] !== r) r = parent[r];
      while (parent[x] !== r) {
        var nx = parent[x];
        parent[x] = r;
        x = nx;
      }
      return r;
    }
    for (var y = 0; y < h; y++) {
      for (var x = 0; x < w; x++) {
        var idx = y * w + x;
        if (!bin[idx]) continue;
        parent[idx] = idx;
        if (x > 0 && bin[idx - 1]) parent[find(idx)] = find(idx - 1);
        if (y > 0 && bin[idx - w]) parent[find(idx)] = find(idx - w);
      }
    }

    var groups = new Map();
    for (var j = 0; j < n; j++) {
      if (!bin[j]) continue;
      var root = find(j);
      var g = groups.get(root);
      if (!g) {
        g = [];
        groups.set(root, g);
      }
      g.push(j);
    }

    var boxes = [];
    groups.forEach(function (g) {
      if (g.length < 4) return;
      var pts = new Array(g.length);
      var score = 0;
      for (var t = 0; t < g.length; t++) {
        var id = g[t];
        pts[t] = [id % w, (id / w) | 0];
        score += map[id];
      }
      score /= g.length;
      if (score < BOX_THRESH) return;

      var rect = minAreaRect(convexHull(pts));
      if (!rect) return;
      // Pastikan sumbu-u (panjang) >= sumbu-v.
      var a = rect.w,
        b = rect.h,
        ux = rect.ux,
        uy = rect.uy,
        vx = rect.vx,
        vy = rect.vy;
      if (b > a) {
        var ta = a;
        a = b;
        b = ta;
        var tux = ux,
          tuy = uy;
        ux = vx;
        uy = vy;
        vx = tux;
        vy = tuy;
      }
      // skor akhir = rata-rata peluang pada kotak tertutup (perkiraan cepat).
      var d = ((a * b) * UNCLIP) / (2 * (a + b) + 1e-6);
      var ha = a / 2 + d;
      var hb = b / 2 + d;
      if (Math.min(2 * ha, 2 * hb) < MIN_SIDE) return;

      var cx = rect.cx,
        cy = rect.cy;
      function pt(sa, sb) {
        return [(cx + sa * ha * ux + sb * hb * vx) * (sw / w), (cy + sa * ha * uy + sb * hb * vy) * (sh / h)];
      }
      boxes.push({
        corners: [pt(-1, -1), pt(1, -1), pt(1, 1), pt(-1, 1)],
        score: score,
        area: a * b,
      });
    });

    boxes.sort(function (p, q) {
      return q.area - p.area;
    });
    return boxes.slice(0, MAX_BOXES);
  }

  // Cembung (Andrew monotone chain); membuang titik kolinear.
  function convexHull(pts) {
    if (pts.length <= 3) return pts.slice();
    var p = pts.slice().sort(function (a, b) {
      return a[0] - b[0] || a[1] - b[1];
    });
    function cross(o, a, b) {
      return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    }
    var lower = [];
    for (var i = 0; i < p.length; i++) {
      while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], p[i]) <= 0) lower.pop();
      lower.push(p[i]);
    }
    var upper = [];
    for (var j = p.length - 1; j >= 0; j--) {
      while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], p[j]) <= 0) upper.pop();
      upper.push(p[j]);
    }
    lower.pop();
    upper.pop();
    return lower.concat(upper);
  }

  // Persegi ber-area minimum (rotating calipers).
  function minAreaRect(hull) {
    if (!hull || hull.length < 2) return null;
    var best = null;
    for (var i = 0; i < hull.length; i++) {
      var a = hull[i],
        b = hull[(i + 1) % hull.length];
      var ex = b[0] - a[0],
        ey = b[1] - a[1];
      var len = Math.hypot(ex, ey);
      if (len < 1e-6) continue;
      ex /= len;
      ey /= len;
      var nx = -ey,
        ny = ex;
      var minx = Infinity,
        maxx = -Infinity,
        miny = Infinity,
        maxy = -Infinity;
      for (var k = 0; k < hull.length; k++) {
        var dx = hull[k][0] - a[0],
          dy = hull[k][1] - a[1];
        var u = dx * ex + dy * ey;
        var v = dx * nx + dy * ny;
        if (u < minx) minx = u;
        if (u > maxx) maxx = u;
        if (v < miny) miny = v;
        if (v > maxy) maxy = v;
      }
      var rw = maxx - minx,
        rh = maxy - miny,
        area = rw * rh;
      if (!best || area < best.area) {
        var cu = (minx + maxx) / 2,
          cv = (miny + maxy) / 2;
        best = {
          area: area,
          cx: a[0] + cu * ex + cv * nx,
          cy: a[1] + cu * ey + cv * ny,
          ux: ex,
          uy: ey,
          vx: nx,
          vy: ny,
          w: rw,
          h: rh,
        };
      }
    }
    return best;
  }

  // ---------------------------------------------------------------------------
  // Homografi + warp perspektif (bilinear)
  // ---------------------------------------------------------------------------
  function solve8(A, b) {
    var n = 8;
    for (var col = 0; col < n; col++) {
      var piv = col;
      for (var r = col + 1; r < n; r++) if (Math.abs(A[r][col]) > Math.abs(A[piv][col])) piv = r;
      var tmp = A[col];
      A[col] = A[piv];
      A[piv] = tmp;
      var tb = b[col];
      b[col] = b[piv];
      b[piv] = tb;
      var d = A[col][col];
      if (Math.abs(d) < 1e-12) return null;
      for (var c = col; c < n; c++) A[col][c] /= d;
      b[col] /= d;
      for (var r2 = 0; r2 < n; r2++) {
        if (r2 === col) continue;
        var f = A[r2][col];
        if (f === 0) continue;
        for (var c2 = col; c2 < n; c2++) A[r2][c2] -= f * A[col][c2];
        b[r2] -= f * b[col];
      }
    }
    return b;
  }

  // Homografi H: (X,Y) ruang tujuan -> (x,y) ruang sumber. dst = 4 sudut
  // persegi tujuan, src = 4 sudut sumber (sepadan).
  function homography(dst, src) {
    var A = [],
      b = [];
    for (var i = 0; i < 4; i++) {
      var X = dst[i][0],
        Y = dst[i][1],
        x = src[i][0],
        y = src[i][1];
      A.push([X, Y, 1, 0, 0, 0, -X * x, -Y * x]);
      b.push(x);
      A.push([0, 0, 0, X, Y, 1, -X * y, -Y * y]);
      b.push(y);
    }
    var h = solve8(A, b);
    return h ? [h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1] : null;
  }

  // Warp wilayah `src.corners` (urutan TL,TR,BR,BL) ke strip (dw x dh) RGB.
  function warpToStrip(src, corners, dw, dh) {
    var H = homography(
      [
        [0, 0],
        [dw, 0],
        [dw, dh],
        [0, dh],
      ],
      corners
    );
    if (!H) return null;
    var out = new Uint8ClampedArray(dw * dh * 4);
    var sd = src.data,
      sw = src.w,
      sh = src.h;
    for (var y = 0; y < dh; y++) {
      for (var x = 0; x < dw; x++) {
        var den = H[6] * x + H[7] * y + 1;
        var u = (H[0] * x + H[1] * y + H[2]) / den;
        var v = (H[3] * x + H[4] * y + H[5]) / den;
        var o = (y * dw + x) * 4;
        if (u < 0 || v < 0 || u > sw - 1 || v > sh - 1) {
          out[o] = 255;
          out[o + 1] = 255;
          out[o + 2] = 255;
          out[o + 3] = 255;
          continue;
        }
        var x0 = u | 0,
          y0 = v | 0;
        var x1 = Math.min(x0 + 1, sw - 1),
          y1 = Math.min(y0 + 1, sh - 1);
        var fx = u - x0,
          fy = v - y0;
        for (var c = 0; c < 3; c++) {
          var p00 = sd[(y0 * sw + x0) * 4 + c];
          var p10 = sd[(y0 * sw + x1) * 4 + c];
          var p01 = sd[(y1 * sw + x0) * 4 + c];
          var p11 = sd[(y1 * sw + x1) * 4 + c];
          var top = p00 + (p10 - p00) * fx;
          var bot = p01 + (p11 - p01) * fx;
          out[o + c] = top + (bot - top) * fy;
        }
        out[o + 3] = 255;
      }
    }
    return out;
  }

  // ---------------------------------------------------------------------------
  // Pengenalan (rec) + dekode CTC
  // ---------------------------------------------------------------------------
  function buildRecTensor(rgba, w, h) {
    var data = new Float32Array(3 * w * h);
    var plane = w * h;
    for (var i = 0, p = 0; i < plane; i++, p += 4) {
      data[i] = rgba[p] / 127.5 - 1;
      data[plane + i] = rgba[p + 1] / 127.5 - 1;
      data[2 * plane + i] = rgba[p + 2] / 127.5 - 1;
    }
    return data;
  }

  function ctcDecode(logits, T, C, chars) {
    var out = "";
    var prev = -1;
    var conf = 0,
      cnt = 0;
    for (var t = 0; t < T; t++) {
      var base = t * C;
      var bi = 0,
        bv = logits[base];
      for (var c = 1; c < C; c++) {
        var val = logits[base + c];
        if (val > bv) {
          bv = val;
          bi = c;
        }
      }
      if (bi !== 0 && bi !== prev) {
        var ch = chars[bi];
        if (ch !== undefined) out += ch;
        conf += bv;
        cnt++;
      }
      prev = bi;
    }
    return { text: out, conf: cnt ? conf / cnt : 0 };
  }

  // Bangun tabel karakter: indeks 0 = blank, 1..len(dict) = dict, sisanya
  // (kelas tambahan yang dibuat PaddleOCR lewat `use_space_char`) = spasi.
  function buildChars(dict, C) {
    var chars = [""].concat(dict);
    while (chars.length < C) chars.push(" ");
    return chars;
  }

  // Susun 4 sudut menjadi urutan TL, TR, BR, BL (tahan terhadap urutan
  // berlawanan dari rantai cembung).
  function orderQuad(pts) {
    var tl = pts[0],
      tr = pts[0],
      br = pts[0],
      bl = pts[0];
    var minSum = Infinity,
      maxSum = -Infinity,
      minDiff = Infinity,
      maxDiff = -Infinity;
    for (var i = 0; i < 4; i++) {
      var s = pts[i][0] + pts[i][1];
      var d = pts[i][0] - pts[i][1];
      if (s < minSum) {
        minSum = s;
        tl = pts[i];
      }
      if (s > maxSum) {
        maxSum = s;
        br = pts[i];
      }
      if (d > maxDiff) {
        maxDiff = d;
        tr = pts[i];
      }
      if (d < minDiff) {
        minDiff = d;
        bl = pts[i];
      }
    }
    return [tl, tr, br, bl];
  }

  function recognizeBox(rec, dict, src, corners) {
    // Susun sudut dulu (TL,TR,BR,BL); lebar = sisi panjang (teks mendatar).
    var q = orderQuad(corners);
    var tl = q[0],
      tr = q[1],
      br = q[2],
      bl = q[3];
    var lw = Math.max(Math.hypot(tr[0] - tl[0], tr[1] - tl[1]), Math.hypot(br[0] - bl[0], br[1] - bl[1]));
    var lh = Math.max(Math.hypot(bl[0] - tl[0], bl[1] - tl[1]), Math.hypot(br[0] - tr[0], br[1] - tr[1]));
    if (lw < 1 || lh < 1) return Promise.resolve({ text: "", conf: 0 });
    var c4 = q;
    if (lh > lw) {
      // Kotak tegak: baca setelah dimiringkan agar sumbu panjang mendatar.
      c4 = [bl, tl, tr, br];
      var t = lw;
      lw = lh;
      lh = t;
    }

    var dh = REC_HEIGHT;
    var dw = Math.round((dh * lw) / lh);
    dw = clamp(dw, 8, REC_MAX_WIDTH);
    var strip = warpToStrip(src, c4, dw, dh);
    if (!strip) return Promise.resolve({ text: "", conf: 0 });

    var tensor = new window.ort.Tensor("float32", buildRecTensor(strip, dw, dh), [1, 3, dh, dw]);
    var feeds = {};
    feeds[rec.inputNames[0]] = tensor;
    return rec.run(feeds).then(function (out) {
      var o = out[rec.outputNames[0]];
      var dims = o.dims; // [1, T, C]
      var T = dims[1],
        C = dims[2];
      var res = ctcDecode(o.data, T, C, buildChars(dict, C));
      return { text: res.text, conf: res.conf, box: corners };
    });
  }

  // ---------------------------------------------------------------------------
  // Alur utama
  // ---------------------------------------------------------------------------
  function detectBoxes(det, img) {
    var sw = img.w,
      sh = img.h;
    // Perkecil agar sisi terpanjang <= DET_SIDE, lalu bulatkan ke kelipatan 32.
    var ratio = DET_SIDE / Math.max(sw, sh);
    if (ratio > 1) ratio = 1;
    var rw = Math.max(32, Math.round((sw * ratio) / 32) * 32);
    var rh = Math.max(32, Math.round((sh * ratio) / 32) * 32);
    if (rw > DET_SIDE) rw = DET_SIDE;
    if (rh > DET_SIDE) rh = DET_SIDE;

    var rgba = resizeRGBA(img, rw, rh);
    var tensor = new window.ort.Tensor("float32", buildDetTensor(rgba, rw, rh), [1, 3, rh, rw]);
    var feeds = {};
    feeds[det.inputNames[0]] = tensor;
    return det.run(feeds).then(function (out) {
      var o = out[det.outputNames[0]];
      var dims = o.dims; // [1,1,H,W]
      var oh = dims[2],
        ow = dims[3];
      return dbPostprocess(o.data, ow, oh, sw, sh);
    });
  }

  // Urutkan kotak sesuai urutan baca: baris demi baris (atas→bawah), lalu kiri→kanan.
  function readingOrder(boxes) {
    boxes.sort(function (a, b) {
      var ca = a.box[0],
        cb = b.box[0];
      if (Math.abs(ca[1] - cb[1]) > 12) return ca[1] - cb[1];
      return ca[0] - cb[0];
    });
    return boxes;
  }

  function recognize(blob, onProgress) {
    var report = onProgress || function () {};
    return ensureModels(report)
      .then(function (st) {
        report(0.32);
        return blobToImageData(blob).then(function (img) {
          return detectBoxes(st.det, img).then(function (boxes) {
            report(0.5);
            var lines = [];
            var i = 0;
            function step() {
              if (i >= boxes.length) return Promise.resolve(lines);
              var b = boxes[i];
              var idx = i;
              i++;
              return recognizeBox(st.rec, st.dict, img, b.corners)
                .then(function (r) {
                  if (r.text && r.text.trim()) lines.push(r);
                  report(0.5 + 0.48 * (idx / Math.max(1, boxes.length)));
                  return new Promise(function (res) {
                    setTimeout(res, 0);
                  });
                })
                .then(step);
            }
            return step().then(function (ls) {
              report(0.99);
              var text = readingOrder(ls)
                .map(function (r) {
                  return r.text;
                })
                .join("\n")
                .replace(/[ \t]+/g, " ")
                .trim();
              report(1);
              return text;
            });
          });
        });
      })
      .then(function (text) {
        if (window.console && console.info) console.info("[PaddleOCR] selesai, " + text.length + " karakter");
        return text;
      });
  }

  window.PaddleOCR = {
    recognize: recognize,
    // Muat model lebih awal supaya OCR pertama tidak terasa lambat.
    warmup: function () {
      return ensureModels(null).then(function () {
        return true;
      });
    },
  };
})();
