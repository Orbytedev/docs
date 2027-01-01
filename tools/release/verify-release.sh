#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 4 ]; then
  echo "usage: $0 <download-dir> <target> <version> <docleaf-dir>" >&2
  exit 2
fi
download=$1
target=$2
version=$3
docleaf=$4

name="docbinder-cli-$target"
unpacked=$(mktemp -d)
trap 'rm -rf "$unpacked"' EXIT

case $target in
  *-windows-*) archive="$name.zip" ;;
  *) archive="$name.tar.xz" ;;
esac

if command -v sha256sum >/dev/null; then
  (cd "$download" && sha256sum --check "$archive.sha256")
else
  (cd "$download" && shasum -a 256 --check "$archive.sha256")
fi

case $archive in
  *.zip) 7z x "-o$unpacked" "$download/$archive" >/dev/null ;;
  *) tar -xf "$download/$archive" -C "$unpacked" ;;
esac

if [ -z "$(find "$unpacked" -type f -name THIRD-PARTY-LICENSES.md)" ]; then
  echo "$archive has no THIRD-PARTY-LICENSES.md" >&2
  exit 1
fi

docs=$(find "$unpacked" -type f \( -name docs -o -name docs.exe \) | head -n 1)
if [ -z "$docs" ]; then
  echo "$archive has no docs binary" >&2
  exit 1
fi

reported=$("$docs" --version | tr -d '\r')
if [ "$reported" != "docs $version" ]; then
  echo "expected \"docs $version\", got \"$reported\"" >&2
  exit 1
fi

"$docs" check --root "$docleaf" "$docleaf"
