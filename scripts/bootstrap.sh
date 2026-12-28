#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

git submodule sync --recursive
git submodule update --init --recursive
sh scripts/configure-remotes.sh

if command -v node >/dev/null 2>&1; then
  node scripts/verify-pins.mjs
  node scripts/verify-pins.mjs --remotes
else
  printf '%s\n' 'Node.js is unavailable; skipped pin verification.'
fi
