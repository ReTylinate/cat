cat 0.1.0 — arm64
=================

`cat` cross-built for aarch64 (`aarch64-unknown-linux-gnu`), with the
matching `:3` package bundled in this release.

Arch Linux (aarch64)
--------------------

    sudo pacman -U tricolon-git-r12.8b01c71-1-aarch64.pkg.tar.zst \
                   cat-shell-git-r31.537ecd7-1-aarch64.pkg.tar.zst
    cat

Debian (arm64)
--------------

    sudo apt-get install ./tricolon_0.1.0_arm64.deb ./cat-shell_0.1.0_arm64.deb
    cat

`cat-shell` depends on `tricolon`, `bash` and `coreutils`, and recommends
`fish`. It installs `/usr/bin/catsh`, registers it in `/etc/shells`, and
links `/usr/local/bin/cat`.

These binaries were produced by cross-compiling on x86_64 and checked with
`qemu-aarch64`; they were not run on physical aarch64 hardware.
