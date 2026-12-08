#!/usr/bin/env bash
# Build the cat package from this tree. Run as a normal user.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/packaging/arch/cat-shell"
rm -rf cat-shell-git src pkg
rm -f ./*.pkg.tar.*
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/target}" makepkg --nodeps -f
