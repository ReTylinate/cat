# cat

A fish-inspired shell that eats your fish, plus **`:3`**, a code-health and
network-diagnostics toy.

Target platform: Arch Linux and CachyOS. Linux only. The shell is a fish
front-end: fish executes, cat edits, prompts, and keeps the cat fed.

```
$ cat cat          # the real help
$ :3               # does my code work
$ :3 --tree        # tree with health badges
$ :3 -c -ul        # network test as a cat face
```

## Install

`cat` releases bundle `:3`; the cat release carries both packages.

```sh
# from the cat release, both assets in one directory:
sudo pacman -U tricolon-git-*-x86_64.pkg.tar.zst cat-shell-git-*-x86_64.pkg.tar.zst
cat                     # first run: backup, chsh, hunt
```

`:3` also has its own release stream if you want it alone:

```sh
sudo pacman -U tricolon-git-*-x86_64.pkg.tar.zst
```

Or build locally:

```sh
cargo build --release
./install.sh            # or: bash scripts/pkg.sh
```

No AUR account exists for this project (registration is closed), so use the
release packages, `install.sh`, or `makepkg -si`.

## First run

With a fish on `PATH`, cat backs up its config, makes itself your login shell,
hunts the fish for ten seconds, and eats it. Without one, cat is born starving
(`:<`), stays bash-only, and tells you to run `cat --install-fish <version>`.
Two fish in one cat is fatal: cat eats the second and crashes, erasing both.

A cat that launches starving twice forgets how to hunt. A third starving
launch and it gives up, restores what it can, and uninstalls itself. So does
a fatal double-fish. Both only put fish and configs back if they existed
when cat first arrived.

See `cat cat` for the full rules and recovery.

## `:3`

| | |
|---|---|
| `:3` / `:3 file` | scan directory or file |
| `:3 --tree -L 2` | tree with `✓ ! ✗ ?` badges |
| `:3 -c [url]` | latency, restricted to `url` when given |
| `:3 -c -ul [url]` | signal-scaled face |
| `:3 -u` / `-ul [file]` | chaos / drama |
| `:3 -c -u [-p]` | arm / persist the L→W filter |

Exit codes: `0` fine, `1` findings, `2` usage, `3` nothing to scan.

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
pacman's database stays honest. The self-uninstaller is for script installs
and for the starving/overfed exits.
