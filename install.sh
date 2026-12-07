#!/usr/bin/env bash
# Install cat without pacman. Used by tests and by people who dislike packages.
set -euo pipefail

PREFIX="${PREFIX:-/usr/local}"
BIN_DIR="$PREFIX/bin"
SHELLS=/etc/shells

usage() {
    echo "usage: install.sh [--prefix DIR] [--no-chsh] [--with-fish]"
    exit 2
}

NO_CHSH=0
WITH_FISH=0
while [ $# -gt 0 ]; do
    case "$1" in
        --prefix) PREFIX="$2"; BIN_DIR="$PREFIX/bin"; shift 2 ;;
        --no-chsh) NO_CHSH=1; shift ;;
        --with-fish) WITH_FISH=1; shift ;;
        -h|--help) usage ;;
        *) echo "unknown argument: $1"; usage ;;
    esac
done

root() {
    if [ "$(id -u)" -eq 0 ]; then "$@"; else sudo "$@"; fi
}

if ! command -v fish >/dev/null 2>&1; then
    if [ "$WITH_FISH" -eq 1 ]; then
        root pacman -S --noconfirm fish
    else
        echo "note: no fish on PATH. cat will be born starving."
        echo "      feed it later with: cat --install-fish <version>"
        echo "      or rerun with --with-fish."
    fi
fi

echo "building"
cargo build --release --workspace

echo "installing to $BIN_DIR"
root install -d "$BIN_DIR"
root install -m755 target/release/tricolon "$BIN_DIR/tricolon"
root ln -sf "$BIN_DIR/tricolon" "$BIN_DIR/:3"
root install -m755 target/release/catsh "$BIN_DIR/catsh"
if [ ! -e "$BIN_DIR/cat" ]; then
    root ln -sf "$BIN_DIR/catsh" "$BIN_DIR/cat"
fi

if ! grep -qx "$BIN_DIR/catsh" "$SHELLS" 2>/dev/null; then
    echo "$BIN_DIR/catsh" | root tee -a "$SHELLS" >/dev/null
fi

if [ "$NO_CHSH" -eq 0 ]; then
    echo "run 'cat' to finish setup (backup, login shell, first hunt)."
else
    echo "run 'cat' to finish setup. Login shell left alone."
fi
