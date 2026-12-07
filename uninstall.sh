#!/usr/bin/env bash
# Give everything back, then remove the binaries.
set -euo pipefail

BIN_DIR="${PREFIX:-/usr/local}/bin"

if command -v catsh >/dev/null 2>&1; then
    # tear-down restores only what existed before cat, then deletes these.
    catsh --uninstall || true
fi

for name in cat catsh :3 tricolon; do
    [ -e "$BIN_DIR/$name" ] && sudo rm -f "$BIN_DIR/$name" || true
done

echo "cat removed."
echo "If your login shell still points at catsh: chsh -s /usr/bin/fish"
