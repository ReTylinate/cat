#!/usr/bin/env bash
# One-shot: populate /tmp/tricolon from the cat tree.
set -euo pipefail
src="/mnt/c/Users/disgu/Documents/Default Project"
dst=/tmp/tricolon

mkdir -p "$dst/crates" "$dst/docs" "$dst/packaging/arch"
cp -r "$src/crates/kitty-core" "$dst/crates/"
cp -r "$src/crates/tricolon" "$dst/crates/"
cp "$src/docs/tricolon.1" "$dst/docs/"
cp -r "$src/packaging/arch/tricolon" "$dst/packaging/arch/"
cp "$src/LICENSE" "$dst/"
cp "$src/.gitattributes" "$dst/"

cat >"$dst/Cargo.toml" <<'EOF'
[workspace]
resolver = "2"
members = ["crates/kitty-core", "crates/tricolon"]

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "MIT"

[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
toml = "0.8"
libc = "0.2"
syn = { version = "2", features = ["full", "parsing"] }

[profile.release]
strip = true
lto = "thin"
EOF

cat >"$dst/.gitignore" <<'EOF'
/target
**/*.rs.bk
*.profraw
.DS_Store
core.*
packaging/**/src/
packaging/**/pkg/
packaging/**/*-git/
packaging/**/*.pkg.tar.*
dist/
EOF

mkdir -p "$dst/.github/workflows"
cat >"$dst/.github/workflows/ci.yml" <<'EOF'
name: ci
on:
  push:
  pull_request:
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - run: cargo fmt --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
  arch:
    runs-on: ubuntu-latest
    container: archlinux:latest
    steps:
      - run: pacman -Syu --noconfirm rust gcc git bash tree libarchive python base-devel fakeroot namcap
      - uses: actions/checkout@v4
      - run: cargo test --workspace
      - run: cargo run -q -p tricolon -- --no-clippy --no-color .
      - run: |
          useradd -m builder || true
          chown -R builder .
          runuser -u builder -- env CARGO_TARGET_DIR="$PWD/target" bash -lc 'cd packaging/arch/tricolon && makepkg --nodeps -f'
      - run: namcap packaging/arch/tricolon/*.pkg.tar.zst
EOF

cd "$dst"
git add -A
git commit -qm ":3 source, CI and packaging"
git push origin main

echo "done"
