#!/usr/bin/env bash
# Publish already-built packages. Usage: publish-release.sh VERSION
set -euo pipefail
ver="${1:?usage: publish-release.sh VERSION}"
cd "$(dirname "$0")/.."

tri_pkg=$(ls packaging/arch/tricolon/*.pkg.tar.zst)
cat_pkg=$(ls packaging/arch/cat-shell/*.pkg.tar.zst)
tri_sum=$(sha256sum "$tri_pkg" | cut -d' ' -f1)
cat_sum=$(sha256sum "$cat_pkg" | cut -d' ' -f1)

printf '%s  %s\n' "$tri_sum" "$(basename "$tri_pkg")" >/tmp/SHA256SUMS.tricolon
printf '%s  %s\n%s  %s\n' \
    "$tri_sum" "$(basename "$tri_pkg")" \
    "$cat_sum" "$(basename "$cat_pkg")" >/tmp/SHA256SUMS.cat

gh release create "tricolon-v$ver" \
    --title ":3 $ver" \
    --notes-file "docs/RELEASE-tricolon-$ver.md" \
    "$tri_pkg" /tmp/SHA256SUMS.tricolon

gh release create "cat-v$ver" \
    --title "cat $ver" \
    --notes-file "docs/RELEASE-cat-$ver.md" \
    "$tri_pkg" "$cat_pkg" /tmp/SHA256SUMS.cat

echo "released :3 and cat at $ver"
