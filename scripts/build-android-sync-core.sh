#!/usr/bin/env bash

set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
android_dir="${root}/clients/android"
manifest="${root}/packages/Cargo.toml"

if [[ -z "${ANDROID_HOME:-}" ]]; then
  for candidate in "${HOME}/Library/Android/sdk" "/opt/homebrew/share/android-commandlinetools" "/usr/local/share/android-commandlinetools"; do
    if [[ -d "${candidate}" ]]; then
      export ANDROID_HOME="${candidate}"
      break
    fi
  done
fi

if [[ -z "${ANDROID_NDK_HOME:-}" && -n "${ANDROID_HOME:-}" && -d "${ANDROID_HOME}/ndk" ]]; then
  latest_ndk="$(ls -1 "${ANDROID_HOME}/ndk" | sort -V | tail -n 1)"
  export ANDROID_NDK_HOME="${ANDROID_HOME}/ndk/${latest_ndk}"
fi

cargo_bin="${CARGO:-cargo}"
abi_list=("$@")
if [[ "${#abi_list[@]}" -eq 0 ]]; then
  abi_list=("arm64-v8a")
fi

for abi in "${abi_list[@]}"; do
  case "${abi}" in
    arm64-v8a) target="aarch64-linux-android" ;;
    armeabi-v7a) target="armv7-linux-androideabi" ;;
    x86_64) target="x86_64-linux-android" ;;
    x86) target="i686-linux-android" ;;
    *)
      echo "error: unsupported Android ABI: ${abi}" >&2
      exit 1
      ;;
  esac

  (
    cd "${root}/packages"
    "${cargo_bin}" ndk -t "${abi}" build --locked --release -p rimeflow-sync-core
  )

  output_dir="${android_dir}/app/src/main/jniLibs/${abi}"
  mkdir -p "${output_dir}"
  cp "${root}/packages/target/${target}/release/librimeflow_sync_core.so" \
    "${output_dir}/librimeflow_sync_core.so"
  echo "built ${abi}: ${output_dir}/librimeflow_sync_core.so"
done
