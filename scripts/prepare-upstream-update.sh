#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
client=${1:-}
ref=${2:-}

case "$client" in
  windows) path=clients/windows ;;
  macos) path=clients/macos ;;
  android) path=clients/android ;;
  *)
    printf 'Usage: %s <windows|macos|android> <upstream-ref>\n' "$0" >&2
    exit 2
    ;;
esac

if [ -z "$ref" ]; then
  printf 'Usage: %s <windows|macos|android> <upstream-ref>\n' "$0" >&2
  exit 2
fi

cd "$repo_root"
if [ -n "$(git -C "$path" status --porcelain)" ]; then
  printf '%s\n' "Submodule $path has local changes; clean it before preparing an update." >&2
  exit 1
fi

git -C "$path" fetch upstream --tags
commit=$(git -C "$path" rev-parse --verify "${ref}^{commit}")
safe_ref=$(printf '%s' "$ref" | tr '/ ' '--')
branch="chore/upstream-${safe_ref}"

if git -C "$path" show-ref --verify --quiet "refs/heads/$branch"; then
  printf 'Branch %s already exists in %s\n' "$branch" "$path" >&2
  exit 1
fi

git -C "$path" switch -c "$branch" "$commit"

printf '\nCreated %s at %s in %s.\n' "$branch" "$commit" "$path"
printf '%s\n' 'Next steps:'
printf '  1. Review and adapt RimeFlow changes in %s.\n' "$path"
printf '  2. Run the relevant build and test workflow.\n'
printf '  3. Push %s to origin and open a pull request in the fork.\n' "$branch"
printf '  4. After merge, run scripts/pin-submodule.sh %s <merged-commit>.\n' "$client"
