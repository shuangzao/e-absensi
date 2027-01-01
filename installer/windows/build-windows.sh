#!/usr/bin/env bash
# Build installer Windows E-ABSENSI dari Linux (cross-compile).
# Syarat: rustup target x86_64-pc-windows-gnu, gcc-mingw-w64-x86-64,
# nsis (makensis), curl, unzip. Caddy + WinSW diunduh dari rilis
# resmi GitHub dan diverifikasi format PE.
set -euo pipefail
cd "$(dirname "$0")"
ROOT="$(cd ../.. && pwd)"
VERSION="$(grep -m1 '^version' "$ROOT/backend/Cargo.toml" | cut -d'"' -f2)"
CADDY_VERSION="${CADDY_VERSION:-2.11.9}"
WINSW_VERSION="${WINSW_VERSION:-2.12.0}"
export PATH="$HOME/.cargo/bin:$PATH"

echo "== Cross-compile backend v$VERSION -> x86_64-pc-windows-gnu"
(cd "$ROOT/backend" && CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --release --target x86_64-pc-windows-gnu)

echo "== Staging"
rm -rf stage && mkdir -p stage/public
cp "$ROOT/backend/target/x86_64-pc-windows-gnu/release/e-absensi-backend.exe" stage/
cp -a "$ROOT/backend/public/build" stage/public/
if [ ! -f stage/caddy.exe ]; then
  curl -fsSL -o /tmp/caddy-win.zip \
    "https://github.com/caddyserver/caddy/releases/download/v${CADDY_VERSION}/caddy_${CADDY_VERSION}_windows_amd64.zip"
  unzip -o -q /tmp/caddy-win.zip caddy.exe -d stage/
fi
if [ ! -f stage/WinSW-x64.exe ]; then
  curl -fsSL -o stage/WinSW-x64.exe \
    "https://github.com/winsw/winsw/releases/download/v${WINSW_VERSION}/WinSW-x64.exe"
fi
for f in stage/e-absensi-backend.exe stage/caddy.exe stage/WinSW-x64.exe; do
  head -c2 "$f" | grep -q MZ || { echo "$f bukan PE Windows"; exit 1; }
done

echo "== NSIS"
makensis -DVERSION="$VERSION" e-absensi.nsi
OUT="e-absensi-installer-windows-v${VERSION}.exe"
ls -lh "$OUT" && sha256sum "$OUT"
