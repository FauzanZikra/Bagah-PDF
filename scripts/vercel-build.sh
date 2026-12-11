#!/usr/bin/env bash
# Build Bagah-PDF di Vercel (image build = Amazon Linux 2023, x86_64).
#
# Vercel tidak mengenal Rust, jadi skrip ini memasang sendiri:
#   1. C toolchain  (Rust mengompilasi build-script/proc-macro untuk host)
#   2. rustup + Rust stable
#   3. Trunk (biner Linux pra-kompilasi)
# lalu menjalankan `trunk build --release` -> dist/
#
# Catatan: skrip ini sengaja bertele-tele (set -x + trap ERR) agar saat gagal,
# log build Vercel menunjukkan perintah dan baris mana yang bermasalah.
set -eo pipefail

PS4='+ [baris ${LINENO}] '
trap 'rc=$?; echo "===== GAGAL: skrip berhenti di baris ${LINENO} (exit ${rc}) =====" >&2' ERR
set -x

echo "== Bagah-PDF: Vercel build =="
uname -a
echo "user : $(id 2>/dev/null || echo '?')"
echo "HOME : $HOME"
echo "PWD   : $(pwd)"
echo "mem  : $(free -m 2>/dev/null | head -2 || true)"
echo "cpu  : $(nproc 2>/dev/null || echo '?')"

# --- 1. C toolchain host (gcc dibutuhkan saat link) ---------------------------
# Fungsi pemasang paket (didefinisikan selalu, agar bisa dipakai di langkah lain).
# Vercel = Amazon Linux 2023 (dnf, berjalan sebagai root). Urut dnf -> yum -> apt.
install_pkgs() {
  if command -v dnf >/dev/null 2>&1; then
    dnf install -y "$@" || sudo dnf install -y "$@"
  elif command -v yum >/dev/null 2>&1; then
    yum install -y "$@" || sudo yum install -y "$@"
  elif command -v apt-get >/dev/null 2>&1; then
    apt-get install -y "$@" || sudo apt-get install -y "$@"
  else
    return 1
  fi
}

need_cc=0
command -v cc  >/dev/null 2>&1 || need_cc=1
command -v gcc >/dev/null 2>&1 || need_cc=1
if [ "$need_cc" = 1 ]; then
  echo "=== memasang C toolchain (gcc/make) ==="
  install_pkgs gcc make || install_pkgs gcc || echo "PERINGATAN: gagal memasang gcc (lanjut)"
fi
command -v cc  >/dev/null 2>&1 && echo "cc : $(command -v cc)"  || echo "cc : TIDAK ADA"
command -v gcc >/dev/null 2>&1 && echo "gcc: $(command -v gcc)" || echo "gcc: TIDAK ADA"

# --- 2. Rust (rustup) ---------------------------------------------------------
# JANGAN `source ~/.cargo/env` — berkas itu bisa tidak ada (mis. Rust sudah
# terpasang di image, tapi di lokasi lain tanpa env). Cari cargo/rustup; kalau
# sudah ada pakai itu, kalau tidak baru pasang. Jangan paksa CARGO_HOME/RUSTUP_HOME
# saat Rust bawaan sistem ada, karena bisa membuat rustup kehilangan toolchain.
if ! command -v rustup >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/rustup" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
  else
    echo "=== memasang rustup (stabil, profil minimal) ==="
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh
    sh /tmp/rustup-init.sh -y --no-modify-path --profile minimal --default-toolchain stable
    export PATH="$HOME/.cargo/bin:$PATH"
  fi
fi
# Lokasi umum, jaga-jaga bila belum masuk PATH (tanpa mengandalkan env file).
export PATH="$HOME/.cargo/bin:$PATH"

command -v rustup >/dev/null 2>&1 || { echo "ERROR: rustup tidak ditemukan"; exit 1; }
command -v cargo  >/dev/null 2>&1 || { echo "ERROR: cargo tidak ditemukan";  exit 1; }
echo "rustup: $(command -v rustup)"
echo "cargo : $(command -v cargo)"
rustc --version
cargo --version
rustup show active-toolchain || true
rustup target add wasm32-unknown-unknown
rustup target list --installed

# --- 3. Trunk -----------------------------------------------------------------
# PENTING: biner rilis `…-linux-gnu` butuh glibc lebih baru (2.35/2.39) daripada
# image Vercel (Amazon Linux 2023 = glibc 2.34), sehingga gagal dengan
# "version `GLIBC_2.39' not found". Pakai biner `…-linux-musl` yang statis.
TRUNK_VERSION="${TRUNK_VERSION:-0.22.2}"
TRUNK_DIR="$HOME/.trunk-bin"
mkdir -p "$TRUNK_DIR"
if ! command -v trunk >/dev/null 2>&1; then
  echo "=== mengunduh trunk $TRUNK_VERSION (x86_64 musl, statis) ==="
  if curl -fsSL \
      "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-musl.tar.gz" \
      -o "$TRUNK_DIR/trunk.tar.gz" \
     && tar -xzf "$TRUNK_DIR/trunk.tar.gz" -C "$TRUNK_DIR"; then
    chmod +x "$TRUNK_DIR/trunk"
  fi
fi
export PATH="$TRUNK_DIR:$PATH"

# Cadangan: bila biner pra-kompilasi tetap tidak bisa jalan, bangun dari sumber.
if ! trunk --version >/dev/null 2>&1; then
  echo "=== biner trunk tidak jalan; membangun dari sumber (cargo install) ==="
  install_pkgs openssl-devel pkgconf perl || true
  cargo install --locked trunk --version "$TRUNK_VERSION" --root "$HOME/.trunk-cargo"
  export PATH="$HOME/.trunk-cargo/bin:$PATH"
fi
command -v trunk >/dev/null 2>&1 || { echo "ERROR: trunk tidak tersedia"; exit 1; }
trunk --version

# --- 4. Build -----------------------------------------------------------------
echo "=== trunk build --release ==="
if trunk build --release; then
  echo "=== selesai; isi dist/ ==="
else
  # Cadangan: sebagian image gagal menjalankan wasm-opt (binaryen) karena glibc
  # atau fitur bulk-memory dari rustc baru. Ulangi dengan wasm-opt dinonaktifkan
  # (data-wasm-opt="0"); wasm jadi lebih besar tapi build tetap berhasil.
  echo "=== percobaan pertama gagal; ulangi dengan wasm-opt dinonaktifkan ==="
  cp -f index.html index.html.bak
  sed -i 's/data-wasm-opt="z"/data-wasm-opt="0"/' index.html
  if trunk build --release; then
    echo "=== selesai (tanpa wasm-opt); isi dist/ ==="
    mv -f index.html.bak index.html
  else
    mv -f index.html.bak index.html
    echo "=== build tetap gagal ==="
    exit 1
  fi
fi
ls -la dist
