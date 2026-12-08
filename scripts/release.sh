#!/usr/bin/env bash
# Cut a cat release. Needs the matching tricolon package in TRI_PKG.
set -euo pipefail
ver="${1:?usage: release.sh VERSION}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

if [ -n "$(git status --porcelain)" ]; then
    echo "working tree is dirty" >&2
    exit 1
fi

CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/target}" bash scripts/pkg.sh
bash scripts/publish-release.sh "$ver"
