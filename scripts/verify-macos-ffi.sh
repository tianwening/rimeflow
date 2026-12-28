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
void rimeflow_core_free_string(char *ptr);
char *rimeflow_core_generate_identity(const char *display_name, const char *platform);
char *rimeflow_core_seal_envelope(
    const char *identity_json,
    const char *peer_json,
    const char *group_id,
    const char *kind,
    const uint8_t *plaintext,
    size_t plaintext_len,
    int64_t now_unix_ms,
    int64_t ttl_ms);
char *rimeflow_core_open_envelope(
    const char *identity_json,
    const char *sender_json,
    const char *envelope_json);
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

func callJson(_ pointer: UnsafeMutablePointer<CChar>?) -> [String: Any] {
  guard let pointer else { return ["ok": false, "error": "null"] }
  let text = String(cString: pointer)
  rimeflow_core_free_string(pointer)
  let data = Data(text.utf8)
  return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? ["ok": false]
}

func generate(_ name: String) -> [String: Any] {
  let json = name.withCString { rimeflow_core_generate_identity($0, "macos") }
  return callJson(json)
}

let aliceResult = generate("Alice")
let bobResult = generate("Bob")
guard (aliceResult["ok"] as? Bool) == true, (bobResult["ok"] as? Bool) == true,
      let alice = aliceResult["identity"] as? [String: Any],
      let bob = bobResult["identity"] as? [String: Any],
      let aliceData = try? JSONSerialization.data(withJSONObject: alice),
      let bobData = try? JSONSerialization.data(withJSONObject: bob),
      let aliceJson = String(data: aliceData, encoding: .utf8),
      let bobJson = String(data: bobData, encoding: .utf8) else {
  fputs("identity generation through C ABI failed\n", stderr)
  exit(1)
}
let bobPeer: [String: Any] = [
  "device_id": bob["device_id"]!,
  "ed25519_public_key": bob["ed25519_public_key"]!,
  "x25519_public_key": bob["x25519_public_key"]!,
]
let alicePeer: [String: Any] = [
  "device_id": alice["device_id"]!,
  "ed25519_public_key": alice["ed25519_public_key"]!,
  "x25519_public_key": alice["x25519_public_key"]!,
]
let bobPeerJson = String(data: try! JSONSerialization.data(withJSONObject: bobPeer), encoding: .utf8)!
let alicePeerJson = String(data: try! JSONSerialization.data(withJSONObject: alicePeer), encoding: .utf8)!
let plaintext = Array("hello from Swift FFI".utf8)
let sealed = plaintext.withUnsafeBufferPointer { buffer in
  aliceJson.withCString { aliceC in
    bobPeerJson.withCString { peerC in
      "grp_ffi_probe".withCString { groupC in
        "clipboard".withCString { kindC in
          rimeflow_core_seal_envelope(
            aliceC, peerC, groupC, kindC, buffer.baseAddress, buffer.count, 1_700_000_000_000, 60_000)
        }
      }
    }
  }
}
let sealedResult = callJson(sealed)
guard (sealedResult["ok"] as? Bool) == true,
      let envelope = sealedResult["envelope"] as? [String: Any],
      let envelopeJson = String(data: try! JSONSerialization.data(withJSONObject: envelope), encoding: .utf8) else {
  fputs("sealing through C ABI failed\n", stderr)
  exit(1)
}
let opened = bobJson.withCString { bobC in
  alicePeerJson.withCString { peerC in
    envelopeJson.withCString { envelopeC in
      rimeflow_core_open_envelope(bobC, peerC, envelopeC)
    }
  }
}
let openedResult = callJson(opened)
guard (openedResult["ok"] as? Bool) == true,
      (openedResult["plaintext"] as? String) == "hello from Swift FFI" else {
  fputs("opening through C ABI failed\n", stderr)
  exit(1)
}
print("ffi-roundtrip=ok")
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
  if [[ "${output}" != *"ffi-roundtrip=ok"* ]]; then
    echo "error: FFI crypto round-trip failed from ${probe}" >&2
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
