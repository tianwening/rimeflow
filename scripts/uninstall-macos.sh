#!/usr/bin/env bash
set -euo pipefail

app_path="/Library/Input Methods/RimeFlow.app"
bundle_id="io.github.tianwening.inputmethod.RimeFlow"
pkg_ids=(
  "io.github.tianwening.inputmethod.RimeFlow"
  "io.github.tianwening.rimeflow.inputmethod"
)
lsregister="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
dry_run=0
assume_yes=0

usage() {
  cat <<'EOF'
Usage: uninstall-macos.sh [--dry-run] [--yes]

Disable and remove the RimeFlow input method from /Library/Input Methods.
The existing official Squirrel.app is never touched. User data under
~/Library/RimeFlow is preserved. The removed application bundle is moved to
the console user's Trash so the operation is recoverable without recursive
deletion.

  --dry-run   Show what would be removed; change nothing.
  --yes       Skip the interactive confirmation prompt.
  -h, --help  Show this help.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) dry_run=1; shift ;;
    --yes) assume_yes=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "error: unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [[ "${dry_run}" -eq 0 && "${assume_yes}" -eq 0 ]]; then
  if [[ ! -t 0 ]]; then
    echo "error: non-interactive uninstall requires --yes" >&2
    exit 2
  fi
  read -r -p "Uninstall RimeFlow from ${app_path}? User data will be kept. [y/N] " reply
  case "${reply}" in
    y|Y|yes|YES) ;;
    *) echo "Cancelled."; exit 1 ;;
  esac
fi

console_user="$(/usr/bin/stat -f%Su /dev/console || true)"
if [[ -z "${console_user}" || "${console_user}" == "root" || "${console_user}" == "loginwindow" ]]; then
  console_user="${SUDO_USER:-$(/usr/bin/id -un)}"
fi
user_home="$(/usr/bin/dscl . -read "/Users/${console_user}" NFSHomeDirectory 2>/dev/null | awk '{print $2}')"
if [[ -z "${user_home}" ]]; then
  user_home="/Users/${console_user}"
fi

echo "RimeFlow app:      ${app_path}"
echo "Console user:      ${console_user}"
echo "User data kept:    ${user_home}/Library/RimeFlow"

if [[ "${dry_run}" -eq 1 ]]; then
  echo "Dry run: would disable RimeFlow input sources, stop RimeFlow, move the app to Trash, and forget its package receipts."
  exit 0
fi

run_as_console_user() {
  if [[ "$(/usr/bin/id -u)" -eq 0 && -n "${console_user}" ]]; then
    /usr/bin/sudo -u "${console_user}" "$@"
  else
    "$@"
  fi
}

app_executable="${app_path}/Contents/MacOS/RimeFlow"
if [[ -x "${app_executable}" ]]; then
  run_as_console_user "${app_executable}" --disable-input-source || \
    echo "warning: could not disable all RimeFlow input sources" >&2
  run_as_console_user "${app_executable}" --quit || true
  sleep 1
fi

if [[ "$(/usr/bin/id -u)" -eq 0 ]]; then
  privileged=()
else
  privileged=(/usr/bin/sudo)
fi

if [[ -d "${app_path}" ]]; then
  trash_dir="${user_home}/.Trash"
  mkdir -p "${trash_dir}"
  stamp="$(/bin/date +%Y%m%d-%H%M%S)"
  trash_target="${trash_dir}/RimeFlow-uninstalled-${stamp}.app"
  "${privileged[@]}" /bin/mv "${app_path}" "${trash_target}"
  "${privileged[@]}" /usr/sbin/chown -R "${console_user}" "${trash_target}"
  echo "Moved removed app to: ${trash_target}"
else
  echo "Application is already absent: ${app_path}"
fi

"${privileged[@]}" "${lsregister}" -u "${app_path}" >/dev/null 2>&1 || true
for pkg_id in "${pkg_ids[@]}"; do
  if /usr/sbin/pkgutil --pkg-info "${pkg_id}" >/dev/null 2>&1; then
    "${privileged[@]}" /usr/sbin/pkgutil --forget "${pkg_id}" >/dev/null
    echo "Forgot package receipt: ${pkg_id}"
  fi
done

echo "RimeFlow uninstalled. Official Squirrel and ~/Library/RimeFlow were left untouched."
