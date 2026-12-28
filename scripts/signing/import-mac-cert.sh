#!/usr/bin/env bash
# Import RimeFlow's self-signed signing identity into a dedicated keychain.
#
# Usage:
#   scripts/signing/import-mac-cert.sh <p12> <passphrase-file> [keychain]
#   scripts/signing/import-mac-cert.sh --check [keychain]
#   scripts/signing/import-mac-cert.sh --cleanup [keychain]
#
# The dedicated keychain keeps the user's login keychain untouched. No trust
# settings are added: codesign can sign with a self-signed certificate as long
# as the identity is present, while adding trust would prompt for authorization.

set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
login_keychain="${HOME}/Library/Keychains/login.keychain-db"
default_keychain="${HOME}/Library/Keychains/rimeflow-signing.keychain-db"
identity_name="${RIMEFLOW_MACOS_SIGNING_NAME:-RimeFlow Stable Signing}"

action=""
case "${1:-}" in
  --check|--cleanup)
    action="$1"
    shift
    ;;
esac

case "${action}" in
  "")
    if [[ $# -lt 2 ]]; then
      echo "Usage: $0 <p12> <passphrase-file> [keychain] | --check [keychain] | --cleanup [keychain]" >&2
      exit 1
    fi
    keychain="${3:-${RIMEFLOW_SIGN_KEYCHAIN:-${default_keychain}}}"
    ;;
  *)
    keychain="${1:-${RIMEFLOW_SIGN_KEYCHAIN:-${default_keychain}}}"
    ;;
esac

keychain_parent="$(dirname "${keychain}")"
if [[ -d "${keychain_parent}" ]]; then
  keychain="$(cd "${keychain_parent}" && pwd -P)/$(basename "${keychain}")"
fi

if [[ "${keychain}" == "${login_keychain}" ]]; then
  echo "Refusing to modify the login keychain: ${login_keychain}" >&2
  echo "Use a dedicated signing keychain instead." >&2
  exit 1
fi

keychain_paths() {
  security list-keychains | sed 's/^[[:space:]]*"//; s/"[[:space:]]*$//'
}

has_identity() {
  security find-certificate -c "${identity_name}" -p "${1}" >/dev/null 2>&1
}

front_of_search_list() {
  if keychain_paths | grep -Fqx "${keychain}"; then
    return 0
  fi
  list_file="$(mktemp "${TMPDIR:-/tmp}/rimeflow-keychains.XXXXXX")"
  keychain_paths > "${list_file}"
  rest=()
  while IFS= read -r line; do
    [[ -n "${line}" ]] && rest+=("${line}")
  done < "${list_file}"
  rm "${list_file}"
  security list-keychains -s "${keychain}" ${rest[@]+"${rest[@]}"}
  if ! keychain_paths | grep -Fqx "${login_keychain}"; then
    security list-keychains -s ${rest[@]+"${rest[@]}"} >/dev/null 2>&1 || true
    echo "Keychain search list update failed; restored previous list." >&2
    return 1
  fi
}

remove_from_search_list() {
  if keychain_paths | grep -Fqx "${keychain}"; then
    rest=()
    while IFS= read -r line; do
      [[ -n "${line}" ]] && rest+=("${line}")
    done < <(keychain_paths | grep -Fxv "${keychain}" || true)
    security list-keychains -s ${rest[@]+"${rest[@]}"}
  fi
}

prune_dead_entries() {
  dead=()
  while IFS= read -r line; do
    [[ -n "${line}" ]] || continue
    [[ -e "${line}" ]] || dead+=("${line}")
  done < <(keychain_paths)
  [[ ${#dead[@]} -eq 0 ]] && return 0
  rest=()
  while IFS= read -r line; do
    [[ -n "${line}" ]] || continue
    skip=0
    for d in "${dead[@]}"; do
      [[ "${line}" == "${d}" ]] && skip=1
    done
    [[ "${skip}" -eq 0 ]] && rest+=("${line}")
  done < <(keychain_paths)
  security list-keychains -s ${rest[@]+"${rest[@]}"}
  echo "Removed ${#dead[@]} stale keychain search-list entries."
}

check_identity() {
  RIMEFLOW_SIGN_KEYCHAIN="${keychain}" \
    RIMEFLOW_MACOS_SIGNING_NAME="${identity_name}" \
    bash "${script_dir}/check-sign-identity.sh" "${identity_name}"
}

case "${action}" in
  --check)
    if ! has_identity "${keychain}"; then
      echo "Signing identity not found: ${identity_name} (${keychain})" >&2
      exit 1
    fi
    check_identity
    ;;
  --cleanup)
    if has_identity "${keychain}"; then
      if security delete-identity -c "${identity_name}" "${keychain}" >/dev/null 2>&1; then
        echo "Deleted signing identity: ${identity_name}"
      else
        echo "Could not delete signing identity; removing keychain instead." >&2
      fi
    else
      echo "Signing identity not present: ${identity_name}"
    fi
    remove_from_search_list
    if [[ -f "${keychain}" ]]; then
      security delete-keychain "${keychain}" >/dev/null 2>&1 || true
    fi
    prune_dead_entries
    if [[ -e "${keychain}" ]]; then
      echo "Keychain still exists: ${keychain}" >&2
      exit 1
    fi
    echo "Removed signing keychain: ${keychain}"
    ;;
  *)
    p12="${1:?PKCS#12 file is required}"
    pass_file="${2:?passphrase file is required}"
    [[ -f "${p12}" ]] || { echo "PKCS#12 file not found: ${p12}" >&2; exit 1; }
    [[ -f "${pass_file}" ]] || { echo "Passphrase file not found: ${pass_file}" >&2; exit 1; }
    passphrase="$(cat "${pass_file}")"
    [[ -n "${passphrase}" ]] || { echo "Passphrase file is empty: ${pass_file}" >&2; exit 1; }

    if has_identity "${keychain}"; then
      echo "Signing identity already present: ${identity_name} (${keychain})"
      security unlock-keychain -p "${passphrase}" "${keychain}" >/dev/null 2>&1 || true
      security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "${passphrase}" "${keychain}" >/dev/null 2>&1 || true
    else
      if [[ ! -f "${keychain}" ]]; then
        security create-keychain -p "${passphrase}" "${keychain}"
        security set-keychain-settings -lut 21600 "${keychain}"
      fi
      security unlock-keychain -p "${passphrase}" "${keychain}"
      security import "${p12}" -k "${keychain}" -P "${passphrase}" -T /usr/bin/codesign
      security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "${passphrase}" "${keychain}" >/dev/null
    fi

    front_of_search_list
    if ! has_identity "${keychain}"; then
      echo "Signing identity still missing after import: ${identity_name}" >&2
      exit 1
    fi
    check_identity
    echo "Signing identity ready: ${identity_name} (${keychain})"
    ;;
esac
