#!/usr/bin/env bash
set -euo pipefail
printf 'y\n' | gh auth login --hostname github.com --git-protocol https --web
