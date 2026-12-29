#!/bin/bash

set -euo pipefail

usage() {
  cat <<'EOF'
usage: validate-rime-profile.sh --deployer PATH --shared-dir DIR \
  [--resource-dir DIR] [--mode user|shared|none] [--expect SCHEMA_ID]... \
  [--workdir DIR]

Validates a Rime profile in an isolated temporary directory. The default
`user` mode copies the resource directory into a fresh Rime user directory,
matching the standard Weasel/Squirrel/Trime import flow. `shared` overlays the
resource onto the shared data directory for testing an app bundle. `none`
deploys the shared directory without a resource overlay.
EOF
}

deployer=""
shared_dir=""
resource_dir=""
mode="user"
workdir=""
expected_schemas=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --deployer)
      deployer="${2:-}"
      shift 2
      ;;
    --shared-dir)
      shared_dir="${2:-}"
      shift 2
      ;;
    --resource-dir)
      resource_dir="${2:-}"
      shift 2
      ;;
    --mode)
      mode="${2:-}"
      shift 2
      ;;
    --expect)
      expected_schemas+=("${2:-}")
      shift 2
      ;;
    --workdir)
      workdir="${2:-}"
      shift 2
      ;;
    --help|-h)
      usage
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

[[ -x "$deployer" ]] || {
  echo "rime_deployer is not executable: ${deployer:-<missing>}" >&2
  exit 2
}
[[ -d "$shared_dir" ]] || {
  echo "shared data directory is missing: ${shared_dir:-<missing>}" >&2
  exit 2
}
case "$mode" in
  user|shared|none) ;;
  *)
    echo "invalid mode: $mode" >&2
    exit 2
    ;;
esac
if [[ "$mode" != "none" && ! -d "$resource_dir" ]]; then
  echo "resource directory is missing: ${resource_dir:-<missing>}" >&2
  exit 2
fi

owned_workdir=0
if [[ -z "$workdir" ]]; then
  workdir="$(mktemp -d "${TMPDIR:-/tmp}/rimeflow-rime-profile.XXXXXX")"
  owned_workdir=1
elif [[ -e "$workdir" ]]; then
  if [[ ! -d "$workdir" ]] || [[ -n "$(ls -A "$workdir")" ]]; then
    echo "workdir must be absent or empty: $workdir" >&2
    exit 2
  fi
else
  mkdir -p "$workdir"
fi

cleanup() {
  if [[ "$owned_workdir" -eq 1 && "${RIMEFLOW_KEEP_WORKDIR:-0}" != "1" ]]; then
    rm -rf "$workdir"
  fi
}
trap cleanup EXIT

mkdir -p "$workdir/shared" "$workdir/user"
cp -R "$shared_dir/." "$workdir/shared/"

case "$mode" in
  user)
    cp -R "$resource_dir/." "$workdir/user/"
    ;;
  shared)
    cp -R "$resource_dir/." "$workdir/shared/"
    ;;
  none) ;;
esac

log="$workdir/deploy.log"
set +e
"$deployer" --build "$workdir/user" "$workdir/shared" "$workdir/user/build" \
  >"$log" 2>&1
deploy_status=$?
set -e

if [[ "$deploy_status" -ne 0 ]]; then
  echo "Rime deployment failed (exit $deploy_status)" >&2
  tail -n 100 "$log" >&2
  echo "workdir kept for inspection: $workdir" >&2
  exit "$deploy_status"
fi

if [[ ! -f "$workdir/user/build/default.yaml" ]]; then
  echo "Rime deployment produced no build/default.yaml" >&2
  tail -n 100 "$log" >&2
  exit 1
fi

for schema in "${expected_schemas[@]}"; do
  if [[ ! -f "$workdir/user/build/$schema.schema.yaml" ]]; then
    echo "expected compiled schema was not produced: $schema" >&2
    find "$workdir/user/build" -maxdepth 1 -type f -name '*.schema.yaml' -print >&2
    exit 1
  fi
done

cache_kib="$(du -sk "$workdir/user/build" | awk '{print $1}')"
echo "rime profile deployment ok (mode=$mode, cache=${cache_kib} KiB)"
for schema in "${expected_schemas[@]}"; do
  echo "compiled schema: $schema"
done

if [[ "$owned_workdir" -eq 0 || "${RIMEFLOW_KEEP_WORKDIR:-0}" == "1" ]]; then
  echo "workdir: $workdir"
fi
