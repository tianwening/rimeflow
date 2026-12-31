#!/usr/bin/env bash

set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 <Squirrel.app|RimeFlow.app> [expected_bundle_identifier]" >&2
  exit 2
fi

app="$1"
expected_bundle_id="${2:-im.rime.inputmethod.Squirrel}"
expected_archs="${MACOS_REQUIRED_ARCHS:-}"

if [[ ! -d "${app}" || "${app}" != *.app ]]; then
  echo "error: application bundle not found: ${app}" >&2
  exit 1
fi

plist="${app}/Contents/Info.plist"
if [[ ! -f "${plist}" ]]; then
  echo "error: missing Info.plist: ${plist}" >&2
  exit 1
fi
plutil -lint "${plist}" >/dev/null

bundle_id="$(plutil -extract CFBundleIdentifier raw -o - "${plist}")"
if [[ "${bundle_id}" != "${expected_bundle_id}" ]]; then
  echo "error: bundle identifier mismatch: got ${bundle_id}, expected ${expected_bundle_id}" >&2
  exit 1
fi

case "${bundle_id}" in
  im.rime.inputmethod.Squirrel)
    expected_connection="Squirrel_Connection"
    ;;
  io.github.tianwening.inputmethod.RimeFlow)
    expected_connection="RimeFlow_Connection"
    ;;
  *)
    expected_connection=""
    ;;
esac
if [[ -n "${expected_connection}" ]]; then
  connection_name="$(plutil -extract InputMethodConnectionName raw -o - "${plist}")"
  if [[ "${connection_name}" != "${expected_connection}" ]]; then
    echo "error: connection name mismatch: got ${connection_name}, expected ${expected_connection}" >&2
    exit 1
  fi
fi
if [[ "${bundle_id}" == "io.github.tianwening.inputmethod.RimeFlow" ]]; then
  public_key="$(plutil -extract SUPublicEDKey raw -o - "${plist}" 2>/dev/null || true)"
  if [[ -z "${public_key}" || "${public_key}" == *"{{"* ]]; then
    echo "error: RimeFlow SUPublicEDKey is missing or unresolved" >&2
    exit 1
  fi
  icon_file="$(plutil -extract CFBundleIconFile raw -o - "${plist}" 2>/dev/null || true)"
  icon_name="$(plutil -extract CFBundleIconName raw -o - "${plist}" 2>/dev/null || true)"
  if [[ "${icon_file}" != "RimeFlow.icns" && "${icon_file}" != "RimeFlow" && "${icon_name}" != "RimeFlow" ]]; then
    echo "error: RimeFlow icon metadata mismatch: CFBundleIconFile=${icon_file}, CFBundleIconName=${icon_name}" >&2
    exit 1
  fi
  if [[ ! -s "${app}/Contents/Resources/RimeFlow.icns" ]]; then
    echo "error: missing RimeFlow app icon" >&2
    exit 1
  fi
  if [[ ! -s "${app}/Contents/Resources/rimeflow.pdf" ]]; then
    echo "error: missing RimeFlow input-menu icon" >&2
    exit 1
  fi
  for icon_key in \
    tsInputModeAlternateMenuIconFileKey \
    tsInputModeMenuIconFileKey \
    tsInputModePaletteIconFileKey; do
    for input_mode in Hans Hant; do
      menu_icon_ref="$(
        /usr/libexec/PlistBuddy \
          -c "Print :ComponentInputModeDict:tsInputModeListKey:${bundle_id}.${input_mode}:${icon_key}" \
          "${plist}" 2>/dev/null || true
      )"
      if [[ "${menu_icon_ref}" != "rimeflow.pdf" ]]; then
        echo "error: RimeFlow ${input_mode} ${icon_key} must reference rimeflow.pdf (got: ${menu_icon_ref})" >&2
        exit 1
      fi
    done
  done
  if [[ -e "${app}/Contents/Resources/Rime.icns" || -e "${app}/Contents/Resources/rime.pdf" ]]; then
    echo "error: RimeFlow bundle contains upstream Rime icons" >&2
    exit 1
  fi
  repo_root="$(cd "$(dirname "$0")/.." && pwd -P)"
  for icon_name in RimeFlow.icns rimeflow.pdf; do
    source_icon="${repo_root}/clients/macos/resources/${icon_name}"
    if [[ -f "${source_icon}" ]] && ! cmp -s "${app}/Contents/Resources/${icon_name}" "${source_icon}"; then
      echo "error: bundled ${icon_name} does not match clients/macos/resources/${icon_name}" >&2
      exit 1
    fi
  done
fi

executable_name="$(plutil -extract CFBundleExecutable raw -o - "${plist}")"
executable="${app}/Contents/MacOS/${executable_name}"
if [[ ! -x "${executable}" ]]; then
  echo "error: executable not found: ${executable}" >&2
  exit 1
fi

executable_archs="$(lipo -archs "${executable}" 2>/dev/null | xargs)"
if [[ "${bundle_id}" == "io.github.tianwening.inputmethod.RimeFlow" ]]; then
  if [[ -z "${expected_archs}" ]]; then
    expected_archs="${executable_archs}"
  fi
  read -r -a arch_list <<< "${expected_archs}"
  if [[ ${#arch_list[@]} -ne 1 ]]; then
    echo "error: RimeFlow build must contain exactly one architecture (found: ${expected_archs})" >&2
    exit 1
  fi

  feed_base="${RIMEFLOW_MACOS_FEED_BASE:-https://github.com/tianwening/rimeflow/releases/latest/download}"
  feed_base="${feed_base%/}"
  expected_feed="${feed_base}/appcast-${expected_archs}.xml"
  feed_url="$(plutil -extract SUFeedURL raw -o - "${plist}" 2>/dev/null || true)"
  if [[ "${feed_url}" != "${expected_feed}" ]]; then
    echo "error: RimeFlow SUFeedURL mismatch: got ${feed_url}, expected ${expected_feed}" >&2
    exit 1
  fi
else
  if [[ -z "${expected_archs}" ]]; then
    expected_archs="arm64 x86_64"
  fi
fi

archs="${executable_archs}"
for required_arch in ${expected_archs}; do
  if [[ " ${archs} " != *" ${required_arch} "* ]]; then
    echo "error: missing ${required_arch} slice in ${executable} (found: ${archs})" >&2
    exit 1
  fi
done

mach_o_count=0
while IFS= read -r -d '' binary; do
  if [[ -L "${binary}" ]]; then
    continue
  fi
  if ! file -b "${binary}" 2>/dev/null | grep -Fq "Mach-O"; then
    continue
  fi
  mach_o_count=$((mach_o_count + 1))
  binary_archs="$(lipo -archs "${binary}" 2>/dev/null | xargs)"
  for required_arch in ${expected_archs}; do
    if [[ " ${binary_archs} " != *" ${required_arch} "* ]]; then
      echo "error: missing ${required_arch} slice in ${binary} (found: ${binary_archs})" >&2
      exit 1
    fi
  done
  if [[ "${bundle_id}" == "io.github.tianwening.inputmethod.RimeFlow" && "${binary_archs}" != "${expected_archs}" ]]; then
    echo "error: non-single-architecture Mach-O in RimeFlow bundle: ${binary} (found: ${binary_archs}, expected: ${expected_archs})" >&2
    exit 1
  fi
done < <(find "${app}" -type f -print0)
if [[ "${mach_o_count}" -eq 0 ]]; then
  echo "error: no Mach-O binaries found in ${app}" >&2
  exit 1
fi

if ! otool -L "${executable}" | grep -Fq \
  "librime.1.dylib (compatibility version 1.0.0, current version 1.19.0)"; then
  echo "error: executable is not linked against librime 1.19.0" >&2
  exit 1
fi

required_files=(
  "Contents/Frameworks/librime.1.dylib"
  "Contents/Frameworks/rime-plugins/librime-lua.dylib"
  "Contents/Frameworks/rime-plugins/librime-octagram.dylib"
  "Contents/MacOS/rime_deployer"
  "Contents/SharedSupport/default.yaml"
  "Contents/SharedSupport/luna_pinyin.schema.yaml"
  "Contents/SharedSupport/opencc/TSCharacters.ocd2"
  "Contents/SharedSupport/grammar.yaml"
  "Contents/SharedSupport/zh-hant-t-essay-bgc.gram"
  "Contents/SharedSupport/zh-hant-t-essay-bgw.gram"
)
for relative_path in "${required_files[@]}"; do
  if [[ ! -s "${app}/${relative_path}" ]]; then
    echo "error: required bundle file is missing or empty: ${relative_path}" >&2
    exit 1
  fi
done

tis_source_id="$(plutil -extract TISInputSourceID raw -o - "${plist}")"
if [[ "${tis_source_id}" != "${bundle_id}" ]]; then
  echo "error: TISInputSourceID mismatch: got ${tis_source_id}, expected ${bundle_id}" >&2
  exit 1
fi

for mode in Hans Hant; do
  mode_id="$(/usr/libexec/PlistBuddy -c \
    "Print :ComponentInputModeDict:tsInputModeListKey:${bundle_id}.${mode}:TISInputSourceID" \
    "${plist}")"
  if [[ "${mode_id}" != "${bundle_id}.${mode}" ]]; then
    echo "error: input mode ${mode} is not isolated under ${bundle_id}" >&2
    exit 1
  fi
done

installed_dir="${MACOS_EXPECTED_INSTALL_DIR:-/Library/Input Methods}"
if ! strings -a "${executable}" | grep -F "${installed_dir}/" >/dev/null; then
  echo "error: executable does not contain installation directory: ${installed_dir}/" >&2
  exit 1
fi
if strings -a "${executable}" | grep -F "/Library/Input Library/" >/dev/null; then
  echo "error: executable contains the obsolete input method registration path" >&2
  exit 1
fi

echo "verified ${app}"
echo "  bundle=${bundle_id}"
echo "  architectures=${archs}"
echo "  librime=1.19.0"
