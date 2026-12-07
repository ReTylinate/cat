#!/usr/bin/env bash
# Dev harness: run a command inside the Arch container with a fast target dir.
set -euo pipefail
SRC="/mnt/c/Users/disgu/Documents/Default Project"

if ! docker info >/dev/null 2>&1; then
    echo "docker daemon is not up; starting it" >&2
    sudo -n dockerd >/tmp/dockerd.log 2>&1 &
    for _ in $(seq 1 30); do
        docker info >/dev/null 2>&1 && break
        sleep 1
    done
fi

docker start cat-dev >/dev/null 2>&1 || true
docker exec -e CARGO_TARGET_DIR=/target -it cat-dev bash -lc "cd /src && $*"
