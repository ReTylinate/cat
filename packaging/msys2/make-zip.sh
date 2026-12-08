#!/usr/bin/env bash
# Build the Windows zip for cat. OUT must be a directory.
set -euo pipefail
ver="${1:?usage: make-zip.sh VERSION}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
out="${OUT:-$root/dist/win}"
cd "$root"
cargo build --release --locked -p cat-shell
bin="${CARGO_TARGET_DIR:-$root/target}/release"
stage="$(mktemp -d)"
install -m755 "$bin/catsh.exe" "$stage/catsh.exe"
cp docs/cat.1 "$stage/catsh.1"
cp packaging/msys2/install-cat.sh "$stage/install.sh"
chmod +x "$stage/install.sh"
mkdir -p "$out"
(cd "$stage" && zip -9qr "$out/cat-$ver-win64.zip" .)
rm -rf "$stage"
ls -l "$out/cat-$ver-win64.zip"
