#!/usr/bin/env bash
# Dev harness. Prefers the Arch WSL distro; falls back to Docker.
set -euo pipefail

WIN_SRC='C:\Users\disgu\Documents\Default Project'
WSL_SRC='/mnt/c/Users/disgu/Documents/Default Project'

if command -v wsl.exe >/dev/null 2>&1 && wsl.exe -l -q 2>/dev/null | tr -d '\0\r' | grep -qx 'Arch'; then
    exec wsl.exe -d Arch -- bash -lc "cd '$WSL_SRC' && CARGO_TARGET_DIR=/home/dev/target $*"
fi

if ! docker info >/dev/null 2>&1; then
    echo "no Arch WSL and docker is down; start dockerd" >&2
    sudo -n dockerd >/tmp/dockerd.log 2>&1 &
    for _ in $(seq 1 30); do
        docker info >/dev/null 2>&1 && break
        sleep 1
    done
fi
docker start cat-dev >/dev/null 2>&1 || true
docker exec -e CARGO_TARGET_DIR=/target -it cat-dev bash -lc "cd /src && $*"
