cat 0.1.0 — Windows (MSYS2)
===========================

`cat` for the MSYS2 environment (x86_64-pc-msys), with the matching `:3`
zip bundled.

Install
-------

Extract both zips, install `:3` first, then this one:

    tar -xf tricolon-*.zip -C /tmp/tricolon
    (cd /tmp/tricolon && ./install.sh)
    ./install.sh

That links `cat` and registers `catsh.exe` in `/etc/shells`. `fish` from
MSYS2 is an optional package; without it the cat is starving.

This is not a native Win32 build: it needs the MSYS2 POSIX runtime.
