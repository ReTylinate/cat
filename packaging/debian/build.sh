#!/usr/bin/env bash
# Build the cat .deb. The tricolon .deb must be installed at runtime.
set -euo pipefail
ver="${1:?usage: build.sh VERSION}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
arch="${ARCH:-$(dpkg --print-architecture)}"
out="${OUT:-$root/dist/debian}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cd "$root"
if [ -n "${BIN:-}" ]; then
    bin="$BIN"
else
    extra=""
    [ -n "${TARGET:-}" ] && extra="--target $TARGET"
    # shellcheck disable=SC2086
    cargo build --release --locked -p cat-shell $extra
    bin="${CARGO_TARGET_DIR:-$root/target}${TARGET:+/$TARGET}/release"
fi

dir="$work/cat-shell"
mkdir -p "$dir/DEBIAN" "$dir/usr/bin" "$dir/usr/share/man/man1" "$dir/usr/share/doc/cat-shell"

cat >"$dir/DEBIAN/control" <<EOF
Package: cat-shell
Version: $ver
Architecture: $arch
Maintainer: ReTylinate <ReTylinate@users.noreply.github.com>
Section: shells
Priority: optional
Depends: tricolon, bash, coreutils
Recommends: fish
Description: cat, the con-cat-enated shell
 A fish front-end with a bash bridge. Bundles :3. Eats fish,
 wears :< when starving, and uninstalls itself when overfed.
EOF

cat >"$dir/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
grep -qx /usr/bin/catsh /etc/shells 2>/dev/null || echo /usr/bin/catsh >>/etc/shells
if [ ! -e /usr/local/bin/cat ]; then
    mkdir -p /usr/local/bin
    ln -s /usr/bin/catsh /usr/local/bin/cat
fi
echo "run cat to finish setup"
EOF

cat >"$dir/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
if [ -L /usr/local/bin/cat ] && [ "$(readlink /usr/local/bin/cat)" = /usr/bin/catsh ]; then
    rm -f /usr/local/bin/cat
fi
sed -i '\|^/usr/bin/catsh$|d' /etc/shells 2>/dev/null || true
EOF

install -m755 "$bin/catsh" "$dir/usr/bin/catsh"
gzip -9c docs/cat.1 >"$dir/usr/share/man/man1/catsh.1.gz"
cp README.md "$dir/usr/share/doc/cat-shell/README.md"

chmod 644 "$dir/usr/share/man/man1/"*.gz
find "$dir" -type d -exec chmod 755 {} +
find "$dir" -type f -exec chmod 644 {} +
chmod 755 "$dir/usr/bin/catsh" "$dir/DEBIAN/postinst" "$dir/DEBIAN/prerm"

mkdir -p "$out"
dpkg-deb --root-owner-group -Zxz --build "$dir" "$out/cat-shell_${ver}_${arch}.deb"
ls -l "$out"/*.deb
