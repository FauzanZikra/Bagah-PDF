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
need_cc=0
command -v cc  >/dev/null 2>&1 || need_cc=1
command -v gcc >/dev/null 2>&1 || need_cc=1
if [ "$need_cc" = 1 ]; then
  echo "=== memasang C toolchain (gcc/make) ==="
  install_pkgs() {
    # Vercel = Amazon Linux 2023 (dnf, berjalan sebagai root). Urut dnf -> yum -> apt.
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
  install_pkgs gcc make || install_pkgs gcc || echo "PERINGATAN: gagal memasang gcc (lanjut)"
fi
command -v cc  >/dev/null 2>&1 && echo "cc : $(command -v cc)"  || echo "cc : TIDAK ADA"
command -v gcc >/dev/null 2>&1 && echo "gcc: $(command -v gcc)" || echo "gcc: TIDAK ADA"

# --- 2. Rust (rustup) ---------------------------------------------------------
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
if ! command -v cargo >/dev/null 2>&1; then
  echo "=== memasang rustup (stabil, profil minimal) ==="
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh
  sh /tmp/rustup-init.sh -y --no-modify-path --profile minimal --default-toolchain stable
fi
export PATH="$CARGO_HOME/bin:$PATH"
command -v cargo >/dev/null 2>&1 || { echo "cargo tidak ditemukan setelah instalasi"; exit 1; }
rustc --version
cargo --version
rustup show active-toolchain || true
rustup target add wasm32-unknown-unknown
rustup target list --installed

# --- 3. Trunk (biner Linux pra-kompilasi) ------------------------------------
TRUNK_VERSION="${TRUNK_VERSION:-0.22.2}"
TRUNK_DIR="$HOME/.trunk-bin"
mkdir -p "$TRUNK_DIR"
if ! command -v trunk >/dev/null 2>&1; then
  echo "=== mengunduh trunk $TRUNK_VERSION (x86_64-unknown-linux-gnu) ==="
  curl -fsSL \
    "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" \
    -o "$TRUNK_DIR/trunk.tar.gz"
  tar -xzf "$TRUNK_DIR/trunk.tar.gz" -C "$TRUNK_DIR"
  chmod +x "$TRUNK_DIR/trunk"
fi
export PATH="$TRUNK_DIR:$PATH"
trunk --version

# --- 4. Build -----------------------------------------------------------------
echo "=== trunk build --release ==="
trunk build --release

echo "=== selesai; isi dist/ ==="
ls -la dist
