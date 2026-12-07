cat 0.1.0
========

First release of `cat`, the fish-eating shell. **`:3` is bundled**: this
release carries both packages and cat depends on `:3`, so one install gets
the shell and the diagnostics suite. `:3` is also released separately.

Install
-------

    sudo pacman -U tricolon-git-*.pkg.tar.zst cat-shell-git-*.pkg.tar.zst
    cat

Install `tricolon` first, as shown. `fish` is an optional dependency; without
it the cat is born starving, runs bash only, and wears `:<` until fed with
`cat --install-fish`.

Or build from source: `./install.sh`, or `makepkg -si` in each
`packaging/arch/` directory.

What is in it
-------------

- Exact dispatch: bare `cat` opens the shell, `cat cat` help, every other
  argument goes to the real coreutils `cat`.
- Fish execution with a bash bridge, `fish!`/`bash!`, config and abbreviation
  loading, prompt toggle, idle nap, shutdown sprint, hunt.
- The hunger model: eat, starve, forget how to hunt, overeat and crash.
  Three starving launches or two fish uninstall cat and restore only what
  existed before it arrived.
- `:3` bundled from the matching tricolon release.

Caveats
-------

- No AUR account exists (registration is closed). Use these packages or build
  locally.
- Log out and back in after the first run so the login shell change applies.
- Exit status 139 means the cat ate two fish.
