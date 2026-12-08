:3 0.1.0 — arm64
================

`:3` cross-built for aarch64 (`aarch64-unknown-linux-gnu`), shipped as both
an Arch package and a Debian package.

Arch Linux (aarch64)
--------------------

    sudo pacman -U tricolon-git-r12.8b01c71-1-aarch64.pkg.tar.zst
    :3

Debian (arm64)
--------------

    sudo apt-get install ./tricolon_0.1.0_arm64.deb
    :3

Both installs provide `/usr/bin/:3` and the man page. The Debian package
depends on `libc6` and `libgcc-s1`; `curl` and `libarchive-tools` are
recommended for `--install-fish`.

These binaries were produced by cross-compiling on x86_64 and checked with
`qemu-aarch64`; they were not run on physical aarch64 hardware.
