#!/usr/bin/env bash
set -euo pipefail

version=0.34.0

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)
    target=x86_64-unknown-linux-gnu
    checksum=7fee44ff3ff71ed0064b32d4ec62fee6b58bd37c5887b12a86aedddc5af0c7b5
    ;;
  Linux-aarch64)
    target=aarch64-unknown-linux-gnu
    checksum=58efb33edf01342875bfd0c3ce2befa9d73075579ca1b3e5dd75b98c88f92e83
    ;;
  Darwin-x86_64)
    target=x86_64-apple-darwin
    checksum=6aa89bb1e7c18f51ae8b148ce2fc6ab00ac46ed8173d4f2ed9afa12101218773
    ;;
  Darwin-arm64)
    target=aarch64-apple-darwin
    checksum=d1eec30e63eed23e5a5bd48fe96eae314799811bffca254ec1d2264638ba1890
    ;;
  MINGW*-x86_64 | MSYS*-x86_64)
    target=x86_64-pc-windows-msvc
    checksum=7bb53fbc998321f77a3bbb044084a52747c8ed041cf6d6a604802aa57b9c80c6
    ;;
  *)
    echo "no dist download for $(uname -s) on $(uname -m)" >&2
    exit 1
    ;;
esac

case $target in
  *-windows-*) archive="cargo-dist-$target.zip" ;;
  *) archive="cargo-dist-$target.tar.xz" ;;
esac

unpacked=$(mktemp -d)
trap 'rm -rf "$unpacked"' EXIT

curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --retry 3 \
  --output "$unpacked/$archive" \
  "https://github.com/axodotdev/cargo-dist/releases/download/v$version/$archive"

if command -v sha256sum >/dev/null; then
  actual=$(sha256sum "$unpacked/$archive")
else
  actual=$(shasum -a 256 "$unpacked/$archive")
fi
if [ "${actual%% *}" != "$checksum" ]; then
  echo "checksum of $archive does not match: expected $checksum, got ${actual%% *}" >&2
  exit 1
fi

case $archive in
  *.zip) 7z x "-o$unpacked" "$unpacked/$archive" >/dev/null ;;
  *) tar -xf "$unpacked/$archive" -C "$unpacked" ;;
esac

bin="${CARGO_HOME:-$HOME/.cargo}/bin"
mkdir -p "$bin"
dist=$(find "$unpacked" -type f \( -name dist -o -name dist.exe \) | head -n 1)
cp "$dist" "$bin/"
"$bin/$(basename "$dist")" --version
