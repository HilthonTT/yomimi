#!/usr/bin/env bash
set -euo pipefail

TAG="${1:?usage: tidy-release.sh <tag> [owner/repo]}"
REPO="${2:-${GITHUB_REPOSITORY:-HilthonTT/yomimi}}"
VERSION="${TAG#v}"

changes=$(mktemp)
"$(dirname "$0")/release-notes.sh" "$TAG" >"$changes"

id=$(gh api "repos/$REPO/releases" --paginate --jq ".[] | select(.tag_name == \"$TAG\") | .id" | head -1)
[[ -n "$id" ]] || { echo "No release for $TAG" >&2; exit 1; }

clear_name() {
  case "$1" in
    *setup.exe) echo "yomimi-windows-x64-setup.exe" ;;
    *.msi) echo "yomimi-windows-x64.msi" ;;
    *aarch64.dmg) echo "yomimi-macos-apple-silicon.dmg" ;;
    *x64.dmg) echo "yomimi-macos-intel.dmg" ;;
    *.AppImage) echo "yomimi-linux-x86_64.AppImage" ;;
    *.deb) echo "yomimi-linux-amd64.deb" ;;
    *.rpm) echo "yomimi-linux-x86_64.rpm" ;;
    *) echo "" ;;
  esac
}

assets=$(gh api "repos/$REPO/releases/$id" --jq '.assets[] | "\(.id)\t\(.name)"')
has_updater=$(grep -c $'\tlatest.json$' <<<"$assets" || true)
renames=()

while IFS=$'\t' read -r asset name; do
  [[ -n "$asset" ]] || continue
  if [[ "$name" == *.app.tar.gz && "$has_updater" == 0 ]]; then
    gh api -X DELETE "repos/$REPO/releases/assets/$asset" >/dev/null
    echo "removed $name"
    continue
  fi
  new=$(clear_name "$name")
  if [[ -n "$new" && "$new" != "$name" ]]; then
    gh api -X PATCH "repos/$REPO/releases/assets/$asset" -f name="$new" >/dev/null
    renames+=("$name" "$new")
    echo "$name -> $new"
  fi
  sleep 1
done <<<"$assets"

if [[ "$has_updater" != 0 ]]; then
  # Point latest.json at the renamed files, and take each signature from its .sig
  # asset: Windows installers are signed again after code signing.
  manifest_dir=$(mktemp -d)
  gh release download "$TAG" --repo "$REPO" --pattern latest.json --pattern '*.sig' --dir "$manifest_dir"
  printf '%s\n' "${renames[@]}" >"$manifest_dir/renames.txt"
  python3 - "$manifest_dir" "$changes" <<'PY'
import json, os, sys
d = sys.argv[1]
path = os.path.join(d, "latest.json")
manifest = json.load(open(path))
# The app shows these notes before updating and in its "What's new" window.
manifest["notes"] = open(sys.argv[2]).read().strip()
pairs = open(os.path.join(d, "renames.txt")).read().split("\n")
renames = dict(zip(pairs[0::2], pairs[1::2]))
for platform in manifest.get("platforms", {}).values():
    base, name = platform["url"].rsplit("/", 1)
    sig = os.path.join(d, name + ".sig")
    if os.path.exists(sig):
        platform["signature"] = open(sig).read().strip()
    if name in renames:
        platform["url"] = f"{base}/{renames[name]}"
json.dump(manifest, open(path, "w"), indent=2)
PY
  gh release upload "$TAG" "$manifest_dir/latest.json" --repo "$REPO" --clobber
  rm -rf "$manifest_dir"
  echo "updated latest.json"
fi

sums_jq='.assets[] | select(.name | endswith(".sig") or . == "latest.json" or . == "SHA256SUMS.txt" | not) | "\(.digest | ltrimstr("sha256:"))  \(.name)"'
sums_dir=$(mktemp -d)
gh api "repos/$REPO/releases/$id" --jq "$sums_jq" >"$sums_dir/SHA256SUMS.txt"
gh release upload "$TAG" "$sums_dir/SHA256SUMS.txt" --repo "$REPO" --clobber

base="https://github.com/$REPO/releases/download/$TAG"
link() { echo "[\`$1\`]($base/$1)"; }

notes=$(mktemp)
{
  echo "yomimi $VERSION, a desktop app to read manga and watch anime, with AniList and MyAnimeList sync."
  echo
  if [[ -s "$changes" ]]; then
    echo "## What's new"
    echo
    cat "$changes"
    echo
  fi
  echo "## Download"
  echo
  echo "| System | File |"
  echo "| --- | --- |"
  echo "| **Windows** 10 and 11 | $(link yomimi-windows-x64-setup.exe) |"
  echo "| **macOS**, Apple Silicon (M1 and later) | $(link yomimi-macos-apple-silicon.dmg) |"
  echo "| **macOS**, Intel | $(link yomimi-macos-intel.dmg) |"
  echo "| **Linux** | $(link yomimi-linux-x86_64.AppImage) |"
  echo
  echo "Other packages: $(link yomimi-windows-x64.msi) for Windows Installer, $(link yomimi-linux-amd64.deb) for Debian and Ubuntu, $(link yomimi-linux-x86_64.rpm) for Fedora and openSUSE."
  echo
  if [[ "${WINDOWS_SIGNED:-}" == 1 ]]; then
    echo "The Windows installers are code-signed. The macOS builds are not, so Gatekeeper warns the first time you open yomimi there. The [install guide](https://hilthontt.github.io/yomimi/docs/getting-started#install) shows how to get past that. Every file is built from this tag by the [release workflow](https://github.com/$REPO/blob/$TAG/.github/workflows/release.yml)."
  else
    echo "The builds are not code-signed, so Windows SmartScreen and macOS Gatekeeper warn the first time you open yomimi. The [install guide](https://hilthontt.github.io/yomimi/docs/getting-started#install) shows how to get past that. Every file is built from this tag by the [release workflow](https://github.com/$REPO/blob/$TAG/.github/workflows/release.yml)."
  fi
  echo
  echo "yomimi hosts no content. Read the [disclaimer](https://github.com/$REPO/blob/$TAG/DISCLAIMER.md)."
  echo
  echo "### SHA-256 checksums"
  echo
  echo '```'
  cat "$sums_dir/SHA256SUMS.txt"
  echo '```'
  echo
  echo "The same list is in $(link SHA256SUMS.txt)."
} >"$notes"

gh release edit "$TAG" --repo "$REPO" --notes-file "$notes" --draft=false --latest >/dev/null
rm -rf "$notes" "$sums_dir" "$changes"
echo "Published $TAG"
