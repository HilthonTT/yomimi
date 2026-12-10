#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/_site}"
case "$out" in
  /*) ;;
  *) out="$PWD/$out" ;;
esac
cd "$root/site"
npm ci --no-audit --no-fund
npm run build
rm -rf "$out"
cp -r "$root/site/.vitepress/dist" "$out"
touch "$out/.nojekyll"
echo "Site built in $out"
