#!/usr/bin/env bash
set -euo pipefail
printf 'y\n' | gh auth refresh --hostname github.com --scopes workflow
