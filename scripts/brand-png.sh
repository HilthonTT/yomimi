#!/usr/bin/env bash
# Draws the brand SVGs with scripts/brand.py, then renders the PNGs, the social preview and the
# app icons from them. Needs python3, cargo tauri and Chrome or Chromium (set CHROME to its path).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
brand="$root/assets/brand"
if [ -z "${CHROME:-}" ]; then
  for c in chromium chromium-browser google-chrome chrome-headless-shell; do
    if CHROME="$(command -v "$c")"; then break; fi
  done
fi
[ -n "${CHROME:-}" ] || { echo "Chrome or Chromium not found; set CHROME to its path" >&2; exit 1; }
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# render <file> <out.png> <width> <height> [scale]
render() {
  "$CHROME" --headless --no-sandbox --hide-scrollbars --allow-file-access-from-files \
    --user-data-dir="$tmp/profile" --default-background-color=00000000 --virtual-time-budget=3000 \
    --force-device-scale-factor="${5:-1}" --window-size="$3,$4" --screenshot="$2" "file://$1" 2>/dev/null
  [ -s "$2" ] || { echo "couldn't render $2" >&2; exit 1; }
}

python3 "$root/scripts/brand.py" "$brand"
cp "$brand/mark-flat.svg" "$root/public/mark.svg"
render "$brand/logo.svg" "$brand/logo.png" 940 380 2
render "$brand/mark.svg" "$brand/mark.png" 512 512 2
render "$brand/banner.svg" "$brand/banner.png" 2400 1260
render "$root/scripts/social-preview.html" "$brand/social-preview.png" 1280 640

cp "$brand/mark.png" "$root/src-tauri/app-icon.png"
(cd "$root" && cargo tauri icon src-tauri/app-icon.png --output "$tmp/icons" >/dev/null)
# Only the sizes the app already uses; the command makes ones for phones too.
for icon in "$root"/src-tauri/icons/*; do
  cp "$tmp/icons/$(basename "$icon")" "$icon"
done
echo "Brand images written to $brand and src-tauri/icons"
