#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage:
  scripts/deploy-server.sh --domain <host> [--port <port>] [--dry-run]
  scripts/deploy-server.sh --local-only [--port <port>] [--dry-run]

Deploys the self-hosted RimeFlow relay from this checkout.

Options:
  --domain <host>   Public DNS name pointing at this host. Starts Caddy with
                    automatic HTTPS on TCP 80/443 and UDP 443.
  --local-only      Start only the relay on 127.0.0.1 for an existing tunnel,
                    private network, or reverse proxy. Does not publish HTTPS.
  --port <port>     Loopback port for the relay (default: 8787). Must not be
                    80 or 443.
  --dry-run         Validate and print the deployment without changing files
                    or starting containers.
  --skip-public-check
                    Do not probe the public HTTPS URL after starting Caddy.
                    Useful for NAT hairpin, DNS lag, or automated installs.
  -h, --help        Show this help.

Requirements:
  Docker Engine with the Compose v2 plugin. In --domain mode, DNS and inbound
  TCP 80/443 must reach this machine, and UDP 443 should be reachable for
  HTTP/3. Do not expose port 8787 directly to the internet.
EOF
}

die() {
  printf 'Error: %s\n' "$*" >&2
  exit 1
}

require_value() {
  if [ "$#" -lt 2 ] || [ -z "$2" ]; then
    die "$1 requires a value"
  fi
}

domain=""
port="8787"
local_only=0
dry_run=0
skip_public_check=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --domain)
      require_value "$@"
      domain="$2"
      shift 2
      ;;
    --domain=*)
      domain="${1#*=}"
      shift
      ;;
    --port)
      require_value "$@"
      port="$2"
      shift 2
      ;;
    --port=*)
      port="${1#*=}"
      shift
      ;;
    --local-only)
      local_only=1
      shift
      ;;
    --dry-run)
      dry_run=1
      shift
      ;;
    --skip-public-check)
      skip_public_check=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die "unknown option: $1"
      ;;
  esac
done

if [ "$local_only" -eq 1 ] && [ -n "$domain" ]; then
  die "--domain and --local-only cannot be used together"
fi
if [ "$local_only" -eq 0 ] && [ -z "$domain" ]; then
  usage >&2
  die "specify --domain <host> or --local-only"
fi

if [ -n "$domain" ]; then
  domain="$(printf '%s' "$domain" | tr '[:upper:]' '[:lower:]')"
  case "$domain" in
    localhost|*.localhost|*.local|*.internal|*.test|*.invalid|*.example)
      die "use a public DNS name that can obtain a trusted certificate"
      ;;
  esac
  if ! printf '%s' "$domain" | grep -Eq '^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$'; then
    die "domain must be a hostname such as sync.example.com (without scheme or path)"
  fi
fi

if ! printf '%s' "$port" | grep -Eq '^(0|[1-9][0-9]{0,4})$'; then
  die "port must be an integer without leading zeros"
fi
if [ "$port" -lt 1 ] || [ "$port" -gt 65535 ]; then
  die "port must be between 1 and 65535"
fi
if [ "$port" = "80" ] || [ "$port" = "443" ]; then
  die "port 80 and 443 are reserved for Caddy; choose another loopback port"
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
compose_file="$repo_root/compose.yaml"
proxy_compose_file="$repo_root/deploy/compose.yaml"
caddyfile="$repo_root/deploy/Caddyfile"
env_file="$repo_root/deploy/.env"

for required_file in "$compose_file" "$proxy_compose_file" "$caddyfile"; do
  [ -f "$required_file" ] || die "missing deployment file: $required_file"
done

compose_available=0
if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
  compose_available=1
fi

if [ "$dry_run" -eq 1 ]; then
  printf 'RimeFlow deployment dry run\n'
  if [ "$local_only" -eq 1 ]; then
    printf 'Mode: local only (127.0.0.1:%s)\n' "$port"
  else
    printf 'Mode: Caddy automatic HTTPS\nDomain: https://%s\n' "$domain"
  fi
  if [ "$compose_available" -eq 1 ]; then
    if [ "$local_only" -eq 1 ]; then
      RIMEFLOW_PORT="$port" docker compose -f "$compose_file" config >/dev/null
    else
      RIMEFLOW_DOMAIN="$domain" RIMEFLOW_PORT="$port" \
        docker compose -f "$compose_file" -f "$proxy_compose_file" config >/dev/null
    fi
    printf 'Docker Compose configuration: valid\n'
  else
    printf 'Docker Compose is unavailable on this machine; skipped Compose validation.\n'
  fi
  printf 'No files were changed and no containers were started.\n'
  exit 0
fi

command -v docker >/dev/null 2>&1 || die "Docker is not installed"
docker compose version >/dev/null 2>&1 || die "Docker Compose v2 is required"
docker info >/dev/null 2>&1 || die "cannot connect to the Docker daemon"

if [ -f "$env_file" ] && ! grep -q '^# Managed by scripts/deploy-server.sh$' "$env_file"; then
  die "refusing to overwrite $env_file because it was not created by this script"
fi

previous_mode=""
if [ -f "$env_file" ]; then
  previous_mode="$(sed -n 's/^RIMEFLOW_DEPLOY_MODE=//p' "$env_file" | head -n 1)"
fi

if [ "$local_only" -eq 1 ] && [ "$previous_mode" = "caddy" ] && [ -f "$env_file" ]; then
  docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" \
    stop caddy >/dev/null 2>&1 || true
fi

umask 077
{
  printf '# Managed by scripts/deploy-server.sh\n'
  if [ "$local_only" -eq 1 ]; then
    printf 'RIMEFLOW_DEPLOY_MODE=local\n'
  else
    printf 'RIMEFLOW_DEPLOY_MODE=caddy\n'
    printf 'RIMEFLOW_DOMAIN=%s\n' "$domain"
  fi
  printf 'RIMEFLOW_PORT=%s\n' "$port"
} > "$env_file"

export RIMEFLOW_PORT="$port"
if [ "$local_only" -eq 0 ]; then
  export RIMEFLOW_DOMAIN="$domain"
fi

if [ "$local_only" -eq 1 ]; then
  docker compose --env-file "$env_file" -f "$compose_file" config >/dev/null
  docker compose --env-file "$env_file" -f "$compose_file" up -d --build server
else
  docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" config >/dev/null
  docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" \
    up -d --build server caddy
fi

server_id="$(
  if [ "$local_only" -eq 1 ]; then
    docker compose --env-file "$env_file" -f "$compose_file" ps -q server
  else
    docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" ps -q server
  fi | head -n 1
)"
[ -n "$server_id" ] || die "server container was not created"

ready=0
attempt=0
while [ "$attempt" -lt 60 ]; do
  state="$(
    docker inspect \
      --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' \
      "$server_id" 2>/dev/null || true
  )"
  if [ "$state" = "healthy" ]; then
    ready=1
    break
  fi
  sleep 2
  attempt=$((attempt + 1))
done

if [ "$ready" -ne 1 ]; then
  if [ "$local_only" -eq 1 ]; then
    docker compose --env-file "$env_file" -f "$compose_file" ps >&2 || true
    docker compose --env-file "$env_file" -f "$compose_file" logs --tail=80 server >&2 || true
  else
    docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" ps >&2 || true
    docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" \
      logs --tail=80 server caddy >&2 || true
  fi
  die "relay did not become healthy in time"
fi

if [ "$local_only" -eq 1 ]; then
  printf '\nRimeFlow relay is ready.\n'
  printf 'Upstream: http://127.0.0.1:%s\n' "$port"
  printf 'HTTPS is not exposed by this mode. Put an authenticated TLS tunnel or proxy in front of it.\n'
  printf 'Examples: Tailscale Serve for a private tailnet, or a named Cloudflare Tunnel.\n'
else
  caddy_id="$(
    docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" \
      ps -q caddy | head -n 1
  )"
  [ -n "$caddy_id" ] || die "Caddy container was not created"
  sleep 3
  caddy_running="$(docker inspect --format '{{.State.Running}}' "$caddy_id" 2>/dev/null || true)"
  if [ "$caddy_running" != "true" ]; then
    docker compose --env-file "$env_file" -f "$compose_file" -f "$proxy_compose_file" \
      logs --tail=80 caddy >&2 || true
    die "Caddy did not stay running (check ports 80/443 and DNS/TLS errors above)"
  fi
  public_ok=0
  if [ "$skip_public_check" -eq 0 ] && command -v curl >/dev/null 2>&1; then
    attempt=0
    while [ "$attempt" -lt 5 ]; do
      if curl -fsS --connect-timeout 3 --max-time 5 "https://$domain/healthz" >/dev/null 2>&1; then
        public_ok=1
        break
      fi
      sleep 3
      attempt=$((attempt + 1))
    done
  fi
  printf '\nRimeFlow relay is ready.\n'
  printf 'Public URL: https://%s\n' "$domain"
  if [ "$skip_public_check" -eq 1 ]; then
    printf 'HTTPS check: skipped (--skip-public-check)\n'
  elif ! command -v curl >/dev/null 2>&1; then
    printf 'HTTPS check: skipped because curl is not installed\n'
  elif [ "$public_ok" -eq 1 ]; then
    printf 'HTTPS check: passed\n'
  else
    printf 'HTTPS check: not yet reachable from this host. Verify DNS and inbound TCP 80/443,\n'
    printf 'or check Caddy logs if a certificate could not be issued.\n'
  fi
fi

printf '\nNext steps:\n'
printf '1. In each RimeFlow client, use the HTTPS URL above as the sync server.\n'
printf '2. Pair devices, then explicitly enable clipboard sync (it is off by default).\n'
printf '3. Leave auto-write off unless you accept remote clipboard replacement.\n'
printf '\nManagement commands from %s:\n' "$repo_root"
printf '  Logs: docker compose --env-file deploy/.env -f compose.yaml'
if [ "$local_only" -eq 0 ]; then
  printf ' -f deploy/compose.yaml'
fi
printf ' logs -f\n'
printf '  Stop: docker compose --env-file deploy/.env -f compose.yaml'
if [ "$local_only" -eq 0 ]; then
  printf ' -f deploy/compose.yaml'
fi
printf ' down\n'
printf '\nStopping with "down" keeps the rimeflow-data volume. Do not remove it unless you intend to delete server state.\n'
