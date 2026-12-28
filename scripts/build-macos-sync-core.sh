#!/usr/bin/env bash

set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
manifest="${root}/packages/Cargo.toml"
target_dir="${root}/packages/target"
output_dir="${target_dir}/macos-universal"

cargo build \
  --manifest-path "${manifest}" \
  --locked \
  --release \
  -p rimeflow-sync-core \
  --target aarch64-apple-darwin
cargo build \
  --manifest-path "${manifest}" \
  --locked \
  --release \
  -p rimeflow-sync-core \
  --target x86_64-apple-darwin

mkdir -p "${output_dir}"
lipo -create \
  "${target_dir}/aarch64-apple-darwin/release/librimeflow_sync_core.a" \
  "${target_dir}/x86_64-apple-darwin/release/librimeflow_sync_core.a" \
  -output "${output_dir}/librimeflow_sync_core.a"
lipo -create \
  "${target_dir}/aarch64-apple-darwin/release/librimeflow_sync_core.dylib" \
  "${target_dir}/x86_64-apple-darwin/release/librimeflow_sync_core.dylib" \
  -output "${output_dir}/librimeflow_sync_core.dylib"

for library in librimeflow_sync_core.a librimeflow_sync_core.dylib; do
  archs="$(lipo -archs "${output_dir}/${library}")"
  if [[ " ${archs} " != *" arm64 "* || " ${archs} " != *" x86_64 "* ]]; then
    echo "error: ${library} is not universal: ${archs}" >&2
    exit 1
  fi
  echo "${library}: ${archs}"
done
