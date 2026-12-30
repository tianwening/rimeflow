#!/usr/bin/env bash
set -euo pipefail

repo="${RIMEFLOW_REPO:-tianwening/rimeflow}"
expected_bundle_id="io.github.tianwening.inputmethod.RimeFlow"
expected_cert_leaf="${RIMEFLOW_SIGNING_CERT_LEAF_SHA1:-f22e2c9b378da2f66315b4c3310a65e03bbe02f3}"
app_path="/Library/Input Methods/RimeFlow.app"
tag="latest"
local_pkg=""
requested_arch=""
dry_run=0
downloaded_pkg=""
downloaded_checksum=""

detect_macos_arch() {
  local machine
  machine="$(uname -m)"
  case "${machine}" in
    arm64)
      printf 'arm64\n'
      ;;
    x86_64)
      if [[ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" == "1" ]]; then
        printf 'arm64\n'
      else
        printf 'x86_64\n'
      fi
      ;;
    *)
      echo "error: unsupported macOS architecture: ${machine}" >&2
      exit 1
      ;;
  esac
}

usage() {
  cat <<'EOF'
Usage: install-macos.sh [--tag <vX.Y.Z>] [--pkg <path>] [--arch <arm64|x86_64>] [--dry-run]

Download, verify and install a RimeFlow macOS package. With no --tag, the
latest published (non-draft, non-prerelease) GitHub release is used.

  --tag <tag>   Install a specific release tag, e.g. v1.1.2.
  --pkg <path>  Verify and install a local package (dry-run friendly).
  --arch <arch> Select arm64 or x86_64 explicitly; defaults to native hardware.
  --dry-run     Download/verify only; do not run the installer.
  -h, --help    Show this help.

User data under ~/Library/RimeFlow is never modified by this script.
EOF
}

cleanup() {
  if [[ -n "${downloaded_pkg}" && -f "${downloaded_pkg}" ]]; then
    rm "${downloaded_pkg}"
  fi
  if [[ -n "${downloaded_checksum}" && -f "${downloaded_checksum}" ]]; then
    rm "${downloaded_checksum}"
  fi
}
trap cleanup EXIT

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tag)
      [[ $# -ge 2 ]] || { echo "error: --tag requires a value" >&2; exit 2; }
      tag="$2"
      shift 2
      ;;
    --pkg)
      [[ $# -ge 2 ]] || { echo "error: --pkg requires a path" >&2; exit 2; }
      local_pkg="$2"
      shift 2
      ;;
    --arch)
      [[ $# -ge 2 ]] || { echo "error: --arch requires a value" >&2; exit 2; }
      requested_arch="$2"
      shift 2
      ;;
    --dry-run)
      dry_run=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ -n "${requested_arch}" ]]; then
  target_arch="${requested_arch}"
elif [[ -n "${RIMEFLOW_MACOS_ARCH:-}" ]]; then
  target_arch="${RIMEFLOW_MACOS_ARCH}"
else
  target_arch="$(detect_macos_arch)"
fi
case "${target_arch}" in
  arm64|x86_64) ;;
  *)
    echo "error: --arch must be arm64 or x86_64" >&2
    exit 2
    ;;
esac

if [[ -n "${local_pkg}" ]]; then
  [[ -f "${local_pkg}" ]] || { echo "error: package not found: ${local_pkg}" >&2; exit 1; }
  pkg_path="$(cd "$(dirname "${local_pkg}")" && pwd -P)/$(basename "${local_pkg}")"
  if [[ -f "${pkg_path}.sha256" ]]; then
    checksum_path="${pkg_path}.sha256"
  else
    checksum_path=""
    echo "warning: no sidecar checksum at ${pkg_path}.sha256; skipping checksum check." >&2
  fi
else
  if [[ "${tag}" == "latest" ]]; then
    api_url="https://api.github.com/repos/${repo}/releases/latest"
    if ! release_json="$(curl -fsSL --retry 3 --connect-timeout 15 \
      -H "Accept: application/vnd.github+json" \
      -H "User-Agent: rimeflow-install-macos" \
      "${api_url}")"; then
      echo "error: no published stable release found for ${repo}." >&2
      echo "hint: pass --tag <tag> to install a specific release." >&2
      exit 1
    fi
    tag="$(printf '%s' "${release_json}" | plutil -extract tag_name raw -o - -- -)"
  fi
  if [[ ! "${tag}" =~ ^[A-Za-z0-9._-]+$ ]]; then
    echo "error: invalid release tag: ${tag}" >&2
    exit 2
  fi
  if [[ "${tag}" != v* ]]; then
    tag="v${tag}"
  fi
  version="${tag#v}"
  asset_name="RimeFlow-${version}-${target_arch}.pkg"
  base_url="https://github.com/${repo}/releases/download/${tag}"
  downloaded_pkg="$(mktemp "${TMPDIR:-/tmp}/rimeflow-update.XXXXXX.pkg")"
  downloaded_checksum="${downloaded_pkg}.sha256"
  pkg_path="${downloaded_pkg}"
  checksum_path="${downloaded_checksum}"
  echo "Downloading ${asset_name} from ${tag}..."
  curl -fL --retry 3 --connect-timeout 15 -o "${pkg_path}" "${base_url}/${asset_name}"
  curl -fL --retry 3 --connect-timeout 15 -o "${checksum_path}" "${base_url}/${asset_name}.sha256"
fi

if [[ -n "${checksum_path}" ]]; then
  expected_sha="$(awk 'NR==1 {print tolower($1)}' "${checksum_path}")"
  if [[ ! "${expected_sha}" =~ ^[0-9a-f]{64}$ ]]; then
    echo "error: invalid checksum file: ${checksum_path}" >&2
    exit 1
  fi
  actual_sha="$(shasum -a 256 "${pkg_path}" | awk '{print tolower($1)}')"
  if [[ "${actual_sha}" != "${expected_sha}" ]]; then
    echo "error: SHA-256 mismatch for ${pkg_path}" >&2
    exit 1
  fi
  echo "SHA-256 verified: ${actual_sha}"
fi

if [[ "${dry_run}" -eq 1 ]]; then
  echo "Dry run complete: ${pkg_path}"
  exit 0
fi

echo "Installing ${pkg_path} (administrator authorization is required)..."
if [[ "$(id -u)" -eq 0 ]]; then
  /usr/sbin/installer -pkg "${pkg_path}" -target /
else
  sudo /usr/sbin/installer -pkg "${pkg_path}" -target /
fi

info_plist="${app_path}/Contents/Info.plist"
if [[ ! -f "${info_plist}" ]]; then
  echo "error: installed application is missing: ${app_path}" >&2
  exit 1
fi
bundle_id="$(plutil -extract CFBundleIdentifier raw -o - "${info_plist}")"
if [[ "${bundle_id}" != "${expected_bundle_id}" ]]; then
  echo "error: unexpected installed bundle identifier: ${bundle_id}" >&2
  exit 1
fi
codesign --verify --deep --strict "${app_path}"
requirement="$(codesign -d -r- "${app_path}" 2>&1 || true)"
if [[ "${requirement}" != *"identifier \"${expected_bundle_id}\""* || \
      "${requirement}" != *"certificate leaf = H\"${expected_cert_leaf}\""* ]]; then
  echo "error: installed application is not signed by the pinned RimeFlow identity." >&2
  echo "${requirement}" >&2
  exit 1
fi
installed_version="$(plutil -extract CFBundleVersion raw -o - "${info_plist}")"
installed_archs="$(lipo -archs "${app_path}/Contents/MacOS/RimeFlow" | xargs)"
if [[ "${installed_archs}" != "${target_arch}" ]]; then
  echo "error: installed RimeFlow architecture mismatch: got ${installed_archs}, expected ${target_arch}" >&2
  exit 1
fi
echo "Installed RimeFlow ${installed_version} (${bundle_id}, ${installed_archs}); signature verified."
echo "User data under ~/Library/RimeFlow was left untouched."
