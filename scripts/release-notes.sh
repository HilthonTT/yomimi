#!/usr/bin/env bash
# Prints the changes in a release as Markdown, from the Conventional Commit subjects since the
# previous tag: "feat" commits under "New", "fix" commits under "Fixes". Other types are left out.
# The same text is shown in the app's "What's new" window, so keep commit subjects readable.
set -euo pipefail

TAG="${1:?usage: release-notes.sh <tag>}"
prev=$(git describe --tags --abbrev=0 "$TAG^" 2>/dev/null || true)
range="${prev:+$prev..}$TAG"

git log --no-merges --format=%s "$range" | python3 -c '
import re, sys
groups = {"feat": [], "fix": []}
for line in sys.stdin:
    m = re.match(r"(feat|fix)(\([^)]*\))?!?:\s*(.+)", line.strip())
    if m:
        text = m.group(3)
        groups[m.group(1)].append(text[0].upper() + text[1:])
out = []
for kind, title in (("feat", "New"), ("fix", "Fixes")):
    if groups[kind]:
        out.append(f"### {title}\n")
        out.extend(f"- {t}" for t in groups[kind])
        out.append("")
print("\n".join(out).strip())
'
