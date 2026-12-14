#!/usr/bin/env bash
# Compila TailDesk nativo para macOS Apple Silicon (arm64 / M1-M4) en un Mac
set -euo pipefail

cd "$(dirname "$0")/.."
rustup target add aarch64-apple-darwin
pnpm -C apps/desktop install
pnpm -C apps/desktop tauri build --target aarch64-apple-darwin

echo "Bundle macOS Apple Silicon generado en:"
echo "  target/aarch64-apple-darwin/release/bundle/dmg/"
echo "  target/aarch64-apple-darwin/release/bundle/macos/TailDesk.app"
