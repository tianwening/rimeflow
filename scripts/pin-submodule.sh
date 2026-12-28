#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
client=${1:-}
commit=${2:-}

case "$client" in
  windows) path=clients/windows ;;
  macos) path=clients/macos ;;
  android) path=clients/android ;;
  *)
    printf 'Usage: %s <windows|macos|android> <commit>\n' "$0" >&2
    exit 2
    ;;
esac

if [ -z "$commit" ]; then
  printf 'Usage: %s <windows|macos|android> <commit>\n' "$0" >&2
  exit 2
fi

cd "$repo_root"
git -C "$path" cat-file -e "${commit}^{commit}"
if [ -n "$(git -C "$path" status --porcelain)" ]; then
  printf '%s\n' "Submodule $path has local changes; refusing to change its pin." >&2
  exit 1
fi

git -C "$path" checkout --detach "$commit"
git add "$path"
printf 'Pinned %s to %s and staged the gitlink.\n' "$path" "$commit"
