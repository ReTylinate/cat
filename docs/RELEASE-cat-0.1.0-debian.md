cat 0.1.0 — Debian
==================

`cat` for amd64, with `:3` bundled.

Install
-------

    sudo apt-get install ./tricolon_0.1.0_amd64.deb ./cat-shell_0.1.0_amd64.deb
    cat

`cat-shell` depends on `tricolon`, `bash` and `coreutils`, and recommends
`fish`. It installs `/usr/bin/catsh`, registers it in `/etc/shells`, and
links `/usr/local/bin/cat`.

Removing both packages removes the symlink and the shells entry.
