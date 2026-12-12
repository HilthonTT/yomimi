#!/usr/bin/env bash
set -euo pipefail

TAG="${1:?usage: tidy-release.sh <tag> [owner/repo]}"
REPO="${2:-${GITHUB_REPOSITORY:-HilthonTT/yomimi}}"
VERSION="${TAG#v}"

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

if [[ "$has_updater" != 0 && ${#renames[@]} -gt 0 ]]; then
  manifest_dir=$(mktemp -d)
  gh release download "$TAG" --repo "$REPO" --pattern latest.json --dir "$manifest_dir"
  for ((i = 0; i < ${#renames[@]}; i += 2)); do
    old="${renames[i]}" new="${renames[i + 1]}"
    OLD="/$old\"" NEW="/$new\"" python3 -c 'import os,sys; p=sys.argv[1]; s=open(p).read(); open(p,"w").write(s.replace(os.environ["OLD"], os.environ["NEW"]))' "$manifest_dir/latest.json"
  done
  gh release upload "$TAG" "$manifest_dir/latest.json" --repo "$REPO" --clobber
  rm -rf "$manifest_dir"
  echo "updated latest.json links"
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
rm -rf "$notes" "$sums_dir"
echo "Published $TAG"
