cat 0.1.0
========

First release of `cat` (the fish-eating shell) and `:3` (code health, tree
badges, network diagnostics).

Install
-------

    sudo pacman -U tricolon-git-*.pkg.tar.zst cat-shell-git-*.pkg.tar.zst
    cat

`fish` is an optional dependency. Without it the cat is born starving: bash
only, `:<` face, hunt disabled until fed with `cat --install-fish`.

Or build from source: `./install.sh`, or `makepkg -si` in each
`packaging/arch/` directory.

What is in it
-------------

- `:3` with directory and file scanning, tree badges, URL-restricted latency
  probes, signal faces, the L→W filter, history, drama and chaos modes, JSON.
- `cat` dispatch, fish execution with a bash bridge and `fish!`/`bash!`,
  config and abbreviation loading, prompt toggle, idle nap, shutdown sprint,
  ten-second hunt.
- Hunger model: eat, starve, forget how to hunt, or overeat and crash.
  Starving three times or eating two fish uninstalls cat, restoring only what
  existed before cat arrived.

Caveats
-------

- No AUR account exists (new registration is closed). Use the packages above
  or build locally.
- `chsh` was tested through both its success and failure paths on Arch, but
  always log out and back in after the first run.
- Alt+P and the nap are covered by the pty smoke test, not manual QA.

Exit status 139 means the cat ate two fish.
