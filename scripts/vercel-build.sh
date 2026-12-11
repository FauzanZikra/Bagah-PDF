#!/usr/bin/env bash
# Build Bagah-PDF di Vercel (image build berbasis Linux x86_64).
#
# Vercel tidak mengenal Rust, jadi skrip ini memasang sendiri:
#   1. C toolchain  (Rust mengompilasi build-script/proc-macro untuk host)
#   2. rustup + Rust stable
#   3. Trunk (biner Linux pra-kompilasi)
# lalu menjalankan `trunk build --release` -> dist/
set -euo pipefail

echo "== Bagah-PDF: Vercel build =="
uname -a

# --- 1. C toolchain host (gcc dibutuhkan saat link) ---------------------------
if ! command -v cc >/dev/null 2>&1; then
  echo "cc tidak ditemukan; mencoba memasang gcc/make"
  if command -v yum >/dev/null 2>&1; then
    sudo yum install -y gcc gcc-c++ make || yum install -y gcc gcc-c++ make || true
  elif command -v dnf >/dev/null 2>&1; then
    sudo dnf install -y gcc gcc-c++ make || dnf install -y gcc gcc-c++ make || true
  elif command -v apt-get >/dev/null 2>&1; then
    sudo apt-get install -y gcc make || apt-get install -y gcc make || true
  fi
fi
command -v cc >/dev/null 2>&1 && echo "cc: $(command -v cc)" || echo "PERINGATAN: cc masih tidak ada"

# --- 2. Rust (rustup) ---------------------------------------------------------
if ! command -v cargo >/dev/null 2>&1; then
  echo "memasang rustup (profil minimal, stable)"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --default-toolchain stable
fi
# shellcheck disable=SC1090
source "$HOME/.cargo/env"
export PATH="$HOME/.cargo/bin:$PATH"
rustc --version
rustup target add wasm32-unknown-unknown

# --- 3. Trunk (biner Linux pra-kompilasi) ------------------------------------
TRUNK_VERSION="${TRUNK_VERSION:-0.22.2}"
TRUNK_DIR="$HOME/.trunk-bin"
mkdir -p "$TRUNK_DIR"
if ! command -v trunk >/dev/null 2>&1; then
  echo "mengunduh trunk $TRUNK_VERSION (x86_64-unknown-linux-gnu)"
  curl -sSfL \
    "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" \
    -o "$TRUNK_DIR/trunk.tar.gz"
  tar -xzf "$TRUNK_DIR/trunk.tar.gz" -C "$TRUNK_DIR"
fi
export PATH="$TRUNK_DIR:$PATH"
trunk --version

# --- 4. Build -----------------------------------------------------------------
echo "menjalankan trunk build --release"
trunk build --release

echo "== selesai; isi dist/ =="
ls -la dist
