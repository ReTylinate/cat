# cat

A fish-inspired shell that eats your fish, plus **`:3`**, a code-health and
network-diagnostics toy.

Target platform: Arch Linux and CachyOS. Linux first; MSYS2 builds are a
side project. The shell is a fish front-end: fish executes, cat edits,
prompts, and keeps the cat fed.

```
$ cat cat          # the real help
$ cat              # the shell
```

## Install

`cat` releases bundle `:3`; the cat release carries both packages.

```sh
# from the cat release, both assets in one directory:
sudo pacman -U tricolon-git-*-x86_64.pkg.tar.zst cat-shell-git-*-x86_64.pkg.tar.zst
cat                     # first run: backup, chsh, hunt
```

`:3` comes bundled in; its own home is
https://github.com/ReTylinate/tricolon.

`:3` also has its own release stream if you want it alone:

```sh
sudo pacman -U tricolon-git-*-x86_64.pkg.tar.zst
```

Other platforms, from their release tags:

```sh
# Debian/Ubuntu, amd64 or arm64
sudo apt-get install ./tricolon_0.1.0_*.deb ./cat-shell_0.1.0_*.deb

# Windows: MSYS2 only, not native Win32
unzip tricolon-*-win64.zip; (cd tricolon-* && ./install.sh)
unzip cat-*-win64.zip;     (cd cat-* && ./install.sh)

# Arch aarch64: the -aarch64 packages
sudo pacman -U tricolon-git-*-aarch64.pkg.tar.zst cat-shell-git-*-aarch64.pkg.tar.zst
```

The arm64 binaries are cross-compiled and checked under `qemu-aarch64`, not
on physical hardware.

Or build locally:

```sh
cargo build --release
./install.sh            # or: bash scripts/pkg.sh
```

No AUR account exists for this project (registration is closed), so use the
release packages, `install.sh`, or `makepkg -si`.

That's it. You should already know how a cat works. If you have never owned
one, this is a good place to start.

## Development

Needs Rust, `fish`, `bash` and `libarchive`.

```sh
cargo test          # unit, integration, pty
cargo clippy --workspace --all-targets
python3 scripts/smoke.py
```

`scripts/arch.sh` runs a command in an Arch environment if one is set up
(native distro or container). `scripts/pkg.sh` builds both packages as a
normal user; `CAT_SRC` points `makepkg` at a clone.

CI runs the lint, test, smoke and packaging gates on every push.

## Recovery

`cat --restore-fish` puts the fish back. `cat --uninstall` gives everything
back and removes cat. Uninstalling restores configs too.
`~/.config/cat/stomach` holds everything eaten.

Do not launch cat again if you intend to keep a recovered fish.

Package users: prefer `pacman -R cat-shell-git` over `cat --uninstall` so
pacman's database stays honest.
