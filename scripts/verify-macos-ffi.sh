#!/usr/bin/env bash

set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
library_dir="${root}/packages/target/macos-universal"
probe_dir="${library_dir}/ffi-probe"

if [[ "${RIMEFLOW_SKIP_BUILD:-0}" != "1" ]]; then
  "${root}/scripts/build-macos-sync-core.sh"
fi

mkdir -p "${probe_dir}"
cat > "${probe_dir}/rimeflow_core.h" <<'EOF'
#include <stddef.h>
#include <stdint.h>

uint32_t rimeflow_core_abi_version(void);
const char *rimeflow_core_version(void);
uint32_t rimeflow_core_echo_version(char *out, size_t out_len);
EOF

cat > "${probe_dir}/probe.swift" <<'EOF'
import Foundation

let abi = rimeflow_core_abi_version()
guard abi == 1, let versionPointer = rimeflow_core_version() else {
  fputs("invalid core ABI or version pointer\n", stderr)
  exit(1)
}
let version = String(cString: versionPointer)
var buffer = [CChar](repeating: 0, count: 64)
let written = rimeflow_core_echo_version(&buffer, buffer.count)
let echoed = String(cString: buffer)
guard !version.isEmpty, echoed == version, Int(written) == echoed.utf8.count + 1 else {
  fputs("version round-trip through C ABI failed\n", stderr)
  exit(1)
}
print("abi=\(abi) version=\(version) echo=\(echoed) written=\(written)")
EOF

header="${probe_dir}/rimeflow_core.h"
source="${probe_dir}/probe.swift"

for arch in arm64 x86_64; do
  case "${arch}" in
    arm64) swift_target="arm64-apple-macos13.0" ;;
    x86_64) swift_target="x86_64-apple-macos13.0" ;;
  esac
  xcrun swiftc -O -target "${swift_target}" \
    -import-objc-header "${header}" "${source}" \
    "${library_dir}/librimeflow_sync_core.a" \
    -o "${probe_dir}/probe-static-${arch}"
  xcrun swiftc -O -target "${swift_target}" \
    -import-objc-header "${header}" "${source}" \
    -L "${library_dir}" -lrimeflow_sync_core \
    -Xlinker -rpath -Xlinker "${library_dir}" \
    -o "${probe_dir}/probe-dynamic-${arch}"
done

host_arch="$(uname -m)"
if [[ "${host_arch}" != "arm64" && "${host_arch}" != "x86_64" ]]; then
  echo "error: unsupported macOS host architecture: ${host_arch}" >&2
  exit 1
fi

for probe in "probe-static-${host_arch}" "probe-dynamic-${host_arch}"; do
  output="$("${probe_dir}/${probe}")"
  printf '%s: %s\n' "${probe}" "${output}"
  if [[ "${output}" != abi=1\ version=*\ echo=*\ written=* ]]; then
    echo "error: unexpected FFI output from ${probe}" >&2
    exit 1
  fi
done

for probe in probe-static-x86_64 probe-dynamic-x86_64; do
  [[ "$(lipo -archs "${probe_dir}/${probe}")" == "x86_64" ]]
done
for probe in probe-static-arm64 probe-dynamic-arm64; do
  [[ "$(lipo -archs "${probe_dir}/${probe}")" == "arm64" ]]
done

for arch in arm64 x86_64; do
  dynamic_deps="$(otool -L "${probe_dir}/probe-dynamic-${arch}" | tail -n +2)"
  if [[ "${dynamic_deps}" != *"@rpath/librimeflow_sync_core.dylib"* ]]; then
    echo "error: ${arch} dynamic probe does not reference @rpath/librimeflow_sync_core.dylib" >&2
    exit 1
  fi
  if printf '%s\n' "${dynamic_deps}" | grep -F "${root}" >/dev/null; then
    echo "error: ${arch} dynamic probe embeds a build-tree dylib path" >&2
    exit 1
  fi
done

echo "Swift FFI verification passed (runtime=${host_arch}, link=arm64+x86_64)"
