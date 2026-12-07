#!/usr/bin/env bash
# Give fish back, then remove the binaries.
set -euo pipefail

BIN_DIR="${PREFIX:-/usr/local}/bin"

if command -v catsh >/dev/null 2>&1; then
    catsh --restore-fish || true
fi

for name in cat catsh :3 tricolon; do
    [ -e "$BIN_DIR/$name" ] && sudo rm -f "$BIN_DIR/$name" || true
done

echo "cat removed. If your login shell still points at catsh, run: chsh -s /usr/bin/fish"
echo "stomach kept at ~/.config/cat/stomach"
