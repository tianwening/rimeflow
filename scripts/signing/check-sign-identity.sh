#!/usr/bin/env bash
# Verify that a macOS code signing identity can actually sign, and that the
# resulting designated requirement is bound to the certificate (not ad-hoc).

set -euo pipefail

name="${1:-${RIMEFLOW_MACOS_SIGNING_NAME:-RimeFlow Stable Signing}}"
keychain="${RIMEFLOW_SIGN_KEYCHAIN:-}"

probe="$(mktemp "${TMPDIR:-/tmp}/rimeflow-sign-probe.XXXXXX")"
cleanup() {
  if [[ -e "${probe}" ]]; then
    rm "${probe}"
  fi
}
trap cleanup EXIT

cp /usr/bin/true "${probe}"
chmod 755 "${probe}"

sign_args=(--force --sign "${name}" --timestamp=none)
if [[ -n "${keychain}" ]]; then
  sign_args+=(--keychain "${keychain}")
fi

if ! codesign "${sign_args[@]}" "${probe}" >/dev/null 2>&1; then
  echo "Signing identity is unavailable: ${name}" >&2
  echo "Generate it with scripts/signing/generate-macos-cert.sh," >&2
  echo "then import it with scripts/signing/import-mac-cert.sh." >&2
  exit 1
fi

if ! codesign --verify --strict "${probe}" >/dev/null 2>&1; then
  echo "Probe signature failed verification: ${name}" >&2
  exit 1
fi

requirement="$(codesign -d -r- "${probe}" 2>&1 || true)"
if [[ "${requirement}" != *"certificate leaf"* ]]; then
  echo "Probe is not bound to a certificate leaf: ${name}" >&2
  printf '%s\n' "${requirement}" >&2
  exit 1
fi

echo "Signing identity is usable: ${name}"
