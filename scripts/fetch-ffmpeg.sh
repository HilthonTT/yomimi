#!/usr/bin/env bash
# Downloads static ffmpeg + ffprobe builds and names them for Tauri's externalBin.
#
#   ./scripts/fetch-ffmpeg.sh                              # host target
#   ./scripts/fetch-ffmpeg.sh --target aarch64-apple-darwin
#   FFMPEG_VARIANT=lgpl ./scripts/fetch-ffmpeg.sh          # Linux/Windows LGPL build (no libx264)
#
# Linux and Windows builds come from BtbN/FFmpeg-Builds, macOS builds from ffmpeg.martin-riedl.de.
set -euo pipefail

TARGET=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --target) TARGET="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [[ -z "$TARGET" ]]; then
  TARGET="$(rustc -vV | sed -n 's/^host: //p')"
fi

VARIANT="${FFMPEG_VARIANT:-gpl}"
VERSION="${FFMPEG_VERSION:-8.1}"   # must be a release BtbN still publishes
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/src-tauri/binaries"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

extract_zip() {
  local zip="$1" dest="$2"
  mkdir -p "$dest"
  if command -v unzip >/dev/null 2>&1; then
    unzip -q -o "$zip" -d "$dest"
  elif command -v 7z >/dev/null 2>&1; then
    7z x -y -bd -o"$dest" "$zip" >/dev/null
  else
    local py
    py="$(command -v python3 || command -v python)" || { echo "Need unzip, 7z or Python to extract $zip" >&2; exit 1; }
    "$py" -m zipfile -e "$zip" "$dest"
  fi
}

btbn() {
  local platform="$1" ext="$2"
  local name="ffmpeg-n${VERSION}-latest-${platform}-${VARIANT}-${VERSION}"
  local url="https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/${name}.${ext}"
  echo "Downloading $url"
  curl -fL --retry 3 -o "$TMP/ff.$ext" "$url"
  if [[ "$ext" == "zip" ]]; then
    extract_zip "$TMP/ff.zip" "$TMP"
  else
    tar -xf "$TMP/ff.$ext" -C "$TMP"
  fi
  SRC_DIR="$TMP/$name/bin"
}

riedl() {
  local arch="$1"
  local page
  page="$(curl -fsSL https://ffmpeg.martin-riedl.de/)"
  for tool in ffmpeg ffprobe; do
    local path
    path="$(grep -oE "/download/macos/${arch}/[^\"]+/${tool}\.zip" <<<"$page" | head -1)"
    [[ -n "$path" ]] || { echo "No macOS ${arch} ${tool} build listed" >&2; exit 1; }
    local url="https://ffmpeg.martin-riedl.de${path}"
    echo "Downloading $url"
    curl -fL --retry 3 -o "$TMP/$tool.zip" "$url"
    extract_zip "$TMP/$tool.zip" "$TMP/bin"
  done
  SRC_DIR="$TMP/bin"
}

EXE=""
case "$TARGET" in
  x86_64-unknown-linux-gnu)  btbn linux64 tar.xz ;;
  aarch64-unknown-linux-gnu) btbn linuxarm64 tar.xz ;;
  x86_64-pc-windows-msvc)    btbn win64 zip; EXE=".exe" ;;
  aarch64-pc-windows-msvc)   btbn winarm64 zip; EXE=".exe" ;;
  aarch64-apple-darwin)      riedl arm64 ;;
  x86_64-apple-darwin)       riedl amd64 ;;
  universal-apple-darwin)
    "$0" --target aarch64-apple-darwin
    "$0" --target x86_64-apple-darwin
    for tool in ffmpeg ffprobe; do
      lipo -create -output "$OUT/$tool-universal-apple-darwin" \
        "$OUT/$tool-aarch64-apple-darwin" "$OUT/$tool-x86_64-apple-darwin"
    done
    exit 0 ;;
  *) echo "Unsupported target: $TARGET" >&2; exit 1 ;;
esac

for tool in ffmpeg ffprobe; do
  install -m 755 "$SRC_DIR/$tool$EXE" "$OUT/$tool-$TARGET$EXE"
  echo "-> src-tauri/binaries/$tool-$TARGET$EXE"
done
