#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
client=${1:-}

if ! command -v node >/dev/null 2>&1; then
  printf '%s\n' 'Node.js is required to prepare the pinned rime-ice resources.' >&2
  exit 2
fi

rime_ice_dir="$repo_root/build/resources/rime-ice"
node "$repo_root/scripts/prepare-rime-ice.mjs" --output "$rime_ice_dir"
if command -v cygpath >/dev/null 2>&1; then
  RIMEFLOW_RIME_ICE_DIR="$(cygpath -w "$rime_ice_dir")"
else
  RIMEFLOW_RIME_ICE_DIR="$rime_ice_dir"
fi
export RIMEFLOW_RIME_ICE_DIR

case "$client" in
  windows)
    case "$(uname -s)" in
      MINGW*|MSYS*|CYGWIN*)
        if [ -z "${BOOST_ROOT:-}" ]; then
          printf '%s\n' 'BOOST_ROOT must point to a Boost source tree.' >&2
          exit 2
        fi
        cd "$repo_root/clients/windows"
        cmd.exe /c build.bat all
        ;;
      *)
        printf '%s\n' 'Weasel builds require Windows with Visual Studio C++ tools.' >&2
        exit 2
        ;;
    esac
    ;;
  macos)
    if [ "$(uname -s)" != "Darwin" ]; then
      printf '%s\n' 'Squirrel builds require macOS.' >&2
      exit 2
    fi
    if ! command -v xcodebuild >/dev/null 2>&1; then
      printf '%s\n' 'Squirrel builds require Xcode, not only Command Line Tools.' >&2
      exit 2
    fi
    make -C "$repo_root/clients/macos" package
    ;;
  android)
    if ! command -v java >/dev/null 2>&1; then
      printf '%s\n' 'Trime builds require a JDK.' >&2
      exit 2
    fi
    if [ -z "${ANDROID_HOME:-}" ] && [ -z "${ANDROID_SDK_ROOT:-}" ]; then
      printf '%s\n' 'Set ANDROID_HOME or ANDROID_SDK_ROOT before building Trime.' >&2
      exit 2
    fi
    make -C "$repo_root/clients/android" debug
    ;;
  *)
    printf 'Usage: %s <windows|macos|android>\n' "$0" >&2
    exit 2
    ;;
esac
