#!/usr/bin/env bash
set -euo pipefail
mkdir -p ~/.ssh
chmod 700 ~/.ssh
if [ ! -f ~/.ssh/aur ]; then
    ssh-keygen -t ed25519 -N '' -C 'aur@ReTylinate' -f ~/.ssh/aur
fi
cat ~/.ssh/aur.pub
