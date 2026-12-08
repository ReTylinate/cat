#!/usr/bin/env bash
set -euo pipefail
dest="${PREFIX:-/usr/local/bin}"
mkdir -p "$dest"
install -m755 catsh.exe "$dest/catsh.exe"
ln -sf "$dest/catsh.exe" "$dest/cat"
grep -qx "$dest/catsh.exe" /etc/shells 2>/dev/null || echo "$dest/catsh.exe" >>/etc/shells
echo "installed. run cat to finish setup."
