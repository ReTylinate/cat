#!/usr/bin/env bash
# Publish a cat release. TRI_PKG is the matching tricolon package to bundle.
set -euo pipefail
ver="${1:?usage: publish-release.sh VERSION}"
: "${TRI_PKG:?set TRI_PKG to the tricolon package to bundle}"
cd "$(dirname "$0")/.."

cat_pkg=$(ls packaging/arch/cat-shell/*.pkg.tar.zst)
tri_sum=$(sha256sum "$TRI_PKG" | cut -d' ' -f1)
cat_sum=$(sha256sum "$cat_pkg" | cut -d' ' -f1)

printf '%s  %s\n%s  %s\n' \
    "$tri_sum" "$(basename "$TRI_PKG")" \
    "$cat_sum" "$(basename "$cat_pkg")" >/tmp/SHA256SUMS.cat

gh release create "cat-v$ver" \
    --title "cat $ver" \
    --notes-file "docs/RELEASE-cat-$ver.md" \
    "$TRI_PKG" "$cat_pkg" /tmp/SHA256SUMS.cat

echo "released cat $ver with :3 bundled"
