#!/usr/bin/env bash
# Dev harness: run a command inside the Arch container with a fast target dir.
set -euo pipefail
SRC="/mnt/c/Users/disgu/Documents/Default Project"
docker start cat-dev >/dev/null 2>&1 || true
docker exec -e CARGO_TARGET_DIR=/target -it cat-dev bash -lc "cd /src && $*"
