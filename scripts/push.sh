#!/usr/bin/env bash
# Push using gh's token when the credential helper is not cooperating.
set -euo pipefail
cd "$(dirname "$0")/.."
export TOKEN="$(gh auth token)"
git -c credential.helper= \
    -c 'credential.helper=!f() { echo username=x-access-token; echo password=$TOKEN; }; f' \
    push -u origin main
