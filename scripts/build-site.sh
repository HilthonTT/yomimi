#!/usr/bin/env bash
# Assembles the GitHub Pages site: website/ plus the brand assets and screenshots.
# Usage: scripts/build-site.sh [out-dir]   (default: _site)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/_site}"
rm -rf "$out"
mkdir -p "$out/media/brand" "$out/media/screenshots"
cp -r "$root/website/." "$out/"
cp "$root"/assets/brand/{mark.svg,mark-flat.svg,banner.png} "$out/media/brand/"
cp "$root"/docs/screenshots/*.png "$out/media/screenshots/"
touch "$out/.nojekyll"
echo "Site built in $out"
