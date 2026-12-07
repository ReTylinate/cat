#!/usr/bin/env bash
# Cut both release streams. Usage: scripts/release.sh 0.1.0
set -euo pipefail
ver="${1:?usage: release.sh VERSION}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

if [ -n "$(git status --porcelain)" ]; then
    echo "working tree is dirty" >&2
    exit 1
fi

CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/target}" bash scripts/pkg.sh

tri_pkg=$(ls packaging/arch/tricolon/*.pkg.tar.zst)
cat_pkg=$(ls packaging/arch/cat-shell/*.pkg.tar.zst)

# Separate sum files so each release describes only its own assets.
printf '%s  %s\n' "$(sha256sum "$tri_pkg" | cut -d' ' -f1)" "$(basename "$tri_pkg")" >/tmp/SHA256SUMS.tricolon
printf '%s  %s\n%s  %s\n' \
    "$(sha256sum "$tri_pkg" | cut -d' ' -f1)" "$(basename "$tri_pkg")" \
    "$(sha256sum "$cat_pkg" | cut -d' ' -f1)" "$(basename "$cat_pkg")" >/tmp/SHA256SUMS.cat

gh release create "tricolon-v$ver" \
    --title ":3 $ver" \
    --notes-file "docs/RELEASE-tricolon-$ver.md" \
    "$tri_pkg" /tmp/SHA256SUMS.tricolon

gh release create "cat-v$ver" \
    --title "cat $ver" \
    --notes-file "docs/RELEASE-cat-$ver.md" \
    "$tri_pkg" "$cat_pkg" /tmp/SHA256SUMS.cat

echo "released :3 and cat at $ver"
