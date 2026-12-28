#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

for name in clients/windows clients/macos clients/android; do
  path=$(git config -f .gitmodules --get "submodule.${name}.path")
  origin_url=$(git config -f .gitmodules --get "submodule.${name}.url")
  upstream_url=$(git config -f .gitmodules --get "submodule.${name}.upstream")

  if [ -z "$path" ] || [ -z "$origin_url" ] || [ -z "$upstream_url" ]; then
    printf 'Missing submodule configuration for %s\n' "$name" >&2
    exit 1
  fi

  if git -C "$path" remote get-url origin >/dev/null 2>&1; then
    git -C "$path" remote set-url origin "$origin_url"
  else
    git -C "$path" remote add origin "$origin_url"
  fi

  if git -C "$path" remote get-url upstream >/dev/null 2>&1; then
    git -C "$path" remote set-url upstream "$upstream_url"
  else
    git -C "$path" remote add upstream "$upstream_url"
  fi

  printf '%s: origin=%s upstream=%s\n' "$path" "$origin_url" "$upstream_url"
done
