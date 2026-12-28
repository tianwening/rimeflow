#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
theme="$repo_root/clients/android/app/src/main/assets/shared/trime.yaml"

if [ ! -f "$theme" ]; then
  printf 'Missing Trime theme: %s\n' "$theme" >&2
  exit 1
fi

if grep -Eq '^  qwerty:' "$theme"; then
  printf '%s\n' 'Trime bundled full-keyboard preset: present (qwerty)'
else
  printf '%s\n' 'Trime bundled full-keyboard preset: missing' >&2
  exit 1
fi

if grep -Eq '^  (t9|nine_key|ninekey):' "$theme"; then
  printf '%s\n' 'Trime bundled nine-key preset: present'
else
  printf '%s\n' 'Trime bundled nine-key preset: not included in this release tag'
fi

printf '%s\n' 'Runtime keyboard behavior still requires emulator or device verification.'
