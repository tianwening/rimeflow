#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

printf 'RimeFlow environment report\n'
printf 'OS: '
uname -a
printf '\n'

for tool in git gh node pnpm cargo rustc cmake; do
  if command -v "$tool" >/dev/null 2>&1; then
    version=$("$tool" --version 2>&1 | head -n 1)
    printf '%-12s %s\n' "$tool" "$version"
  else
    printf '%-12s missing\n' "$tool"
  fi
done

printf '\nGitHub CLI:\n'
if command -v gh >/dev/null 2>&1; then
  gh auth status 2>&1 || true
else
  printf 'gh is not installed\n'
fi

case "$(uname -s)" in
  Darwin)
    printf '\nmacOS client prerequisites:\n'
    if command -v xcodebuild >/dev/null 2>&1 && xcodebuild -version >/dev/null 2>&1; then
      xcodebuild -version 2>&1 | head -n 3 || true
    elif [ -d /Applications/Xcode.app/Contents/Developer ]; then
      printf 'Xcode available at /Applications/Xcode.app (active xcode-select points elsewhere)\n'
      DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer xcodebuild -version 2>&1 | head -n 3 || true
    else
      printf 'xcodebuild unavailable: install full Xcode or set DEVELOPER_DIR\n'
    fi
    printf 'swift: '
    swift --version 2>&1 | head -n 1 || true
    ;;
  MINGW*|MSYS*|CYGWIN*)
    printf '\nWindows client prerequisites:\n'
    for tool in msbuild cl nuget; do
      if command -v "$tool" >/dev/null 2>&1; then
        printf '%s: available\n' "$tool"
      else
        printf '%s: missing\n' "$tool"
      fi
    done
    ;;
  Linux)
    printf '\nAndroid client prerequisites:\n'
    for tool in java javac; do
      if command -v "$tool" >/dev/null 2>&1; then
        "$tool" -version 2>&1 | head -n 1 || true
      else
        printf '%s: missing\n' "$tool"
      fi
    done
    printf 'ANDROID_HOME=%s\n' "${ANDROID_HOME:-<unset>}"
    printf 'ANDROID_NDK_ROOT=%s\n' "${ANDROID_NDK_ROOT:-<unset>}"
    ;;
esac

printf '\nRepository pins:\n'
if command -v node >/dev/null 2>&1; then
  node scripts/verify-pins.mjs
else
  printf 'Node.js unavailable; pin verification skipped.\n'
fi
