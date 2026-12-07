#!/usr/bin/env bash
# Publish both packages to AUR. Requires ~/.ssh/aur registered on the account.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
export GIT_SSH_COMMAND='ssh -i ~/.ssh/aur -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new'

for p in tricolon-git cat-shell-git; do
    git clone "ssh://aur@aur.archlinux.org/$p.git" "$work/$p"
    d="$root/packaging/arch/${p%-git}"
    cp "$d/PKGBUILD" "$d/.SRCINFO" "$work/$p/"
    [ -f "$d/cat-shell.install" ] && cp "$d/cat-shell.install" "$work/$p/"
    cd "$work/$p"
    git add -A
    git commit -m "Update ${p%-git}"
    git push
done
echo "published: tricolon-git, cat-shell-git"
