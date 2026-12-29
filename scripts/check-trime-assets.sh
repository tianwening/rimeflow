#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
theme="$repo_root/clients/android/app/src/main/assets/shared/trime.yaml"
custom_theme="$repo_root/clients/android/app/src/main/assets/shared/trime.custom.yaml"

if [ ! -f "$theme" ]; then
  printf 'Missing Trime theme: %s\n' "$theme" >&2
  exit 1
fi

if [ ! -f "$custom_theme" ]; then
  printf 'Missing RimeFlow Trime theme patch: %s\n' "$custom_theme" >&2
  exit 1
fi

if grep -Eq '^  qwerty:' "$theme"; then
  printf '%s\n' 'Trime bundled full-keyboard preset: present (qwerty)'
else
  printf '%s\n' 'Trime bundled full-keyboard preset: missing' >&2
  exit 1
fi

for preset in rimeflow_t9 qwerty default number symbols; do
  if grep -Eq "^    ${preset}:" "$custom_theme"; then
    printf 'RimeFlow theme patch preset: present (%s)\n' "$preset"
  else
    printf 'RimeFlow theme patch preset: missing (%s)\n' "$preset" >&2
    exit 1
  fi
done

for scheme in default rimeflow_dark; do
  if grep -Eq "^    ${scheme}:" "$custom_theme"; then
    printf 'RimeFlow color scheme: present (%s)\n' "$scheme"
  else
    printf 'RimeFlow color scheme: missing (%s)\n' "$scheme" >&2
    exit 1
  fi
done

for color in rf_key_back rf_fn_back rf_accent_back rf_toolbar_button rf_toolbar_accent; do
  if grep -q "${color}:" "$custom_theme"; then
    printf 'RimeFlow color token: present (%s)\n' "$color"
  else
    printf 'RimeFlow color token: missing (%s)\n' "$color" >&2
    exit 1
  fi
done

printf '%s\n' 'Runtime keyboard behavior still requires emulator or device verification.'
