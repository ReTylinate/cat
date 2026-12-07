#!/usr/bin/env bash
# Build both packages from the current tree. Run as a normal user.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
ln -sfn "$root" /tmp/cat-src
export CAT_SRC=file:///tmp/cat-src
for p in tricolon cat-shell; do
    cd "$root/packaging/arch/$p"
    rm -rf "$p-git" src pkg
    rm -f ./*.pkg.tar.*
    CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/target}" makepkg --nodeps -f
done
