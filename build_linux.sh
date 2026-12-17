#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

echo "============================================================"
echo "  SB-Reader v5.5 (Rust + Tauri v2) - Linux Auto Builder"
echo "============================================================"

if [ -d "$HOME/.cargo/bin" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

if command -v apt-get >/dev/null 2>&1; then
  if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null || ! command -v adb >/dev/null 2>&1; then
    echo "[1/3] Installing required Linux build dependencies (sudo)..."
    sudo apt-get update
    sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl libssl-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev pkg-config adb
  fi
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "[2/3] Installing Rust (rustup)..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  export PATH="$HOME/.cargo/bin:$PATH"
fi

if ! cargo tauri --version >/dev/null 2>&1; then
  echo "[2/3] Installing tauri-cli v2..."
  cargo install tauri-cli --version "^2" --locked
fi

echo "[3/3] Building Linux binary + packages (.deb / AppImage)..."
cargo tauri build
echo "Done! Output in src-tauri/target/release/bundle/"
