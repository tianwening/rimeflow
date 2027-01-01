---
name: rimeflow-server
description: Deploy, update, troubleshoot, or verify a self-hosted RimeFlow relay on a VPS, NAS, home server, or private-network host. Use when a user asks to install RimeFlow sync, publish a sync URL, configure HTTPS for RimeFlow, or expose a home server through Tailscale or Cloudflare Tunnel.
---

# RimeFlow Self-Hosted Relay

Deploy the user's own RimeFlow relay. RimeFlow has no official public relay, and
the relay must never be described as a cloud backup or as able to read clipboard
plaintext.

## Before changing the host

1. Confirm the checkout is the RimeFlow repository and read `compose.yaml`,
   `deploy/compose.yaml`, `deploy/Caddyfile`, and `scripts/deploy-server.sh`.
2. Identify the host OS and architecture, whether it is a VPS or NAS, and
   whether it has a public IPv4/IPv6 address.
3. Check Docker and Compose v2:

   ```sh
   docker version
   docker compose version
   ```

   If Docker is missing, explain the required package for the detected OS and
   ask before installing or changing system services. Do not pipe an
   unauthenticated remote script into a root shell.

4. Ask for a DNS hostname and confirm that its A/AAAA records point to the
   host when using the public Caddy mode. Also confirm inbound TCP 80 and 443
   are allowed (and UDP 443 for HTTP/3). Never disable a firewall or expose an
   arbitrary port to make the install pass.
5. If the host is behind CGNAT or cannot receive inbound 80/443, do not run
   the public mode. Use `--local-only` and explain a named Cloudflare Tunnel
   (public hostname) or Tailscale Serve (devices joined to the same tailnet)
   instead.
6. Confirm the user wants the relay started on this host. Do not run against
   production infrastructure until target host and domain are explicit.

## Deploy

Validate first:

```sh
./scripts/deploy-server.sh --domain sync.example.com --dry-run
```

Then deploy from the repository root:

```sh
./scripts/deploy-server.sh --domain sync.example.com
```

The script:

- writes the non-secret configuration to `deploy/.env`;
- builds the relay and starts Caddy for automatic HTTPS;
- binds the relay container itself only to `127.0.0.1`;
- waits for the relay health check and checks HTTPS when `curl` is available.

If DNS is still propagating or the host cannot reach its own public hostname
(NAT hairpin), add `--skip-public-check` and verify the HTTPS URL from an
external device instead; do not treat the skipped check as proof of success.

For a NAS or host that already has a TLS proxy or tunnel:

```sh
./scripts/deploy-server.sh --local-only --port 8787
```

This exposes only `http://127.0.0.1:8787`; the user must put an authenticated
HTTPS/WSS tunnel or reverse proxy in front of it. Examples:

- **Tailscale Serve** (only devices in the user's tailnet):
  `tailscale serve --bg http://127.0.0.1:8787`, then use the HTTPS URL shown by
  `tailscale serve status`. HTTPS must be enabled for the tailnet.
- **Cloudflare Tunnel** (public hostname; TLS terminates at Cloudflare):
  create a named tunnel, route its hostname to `http://127.0.0.1:8787`, and run
  the tunnel as a service. Do not use a temporary Quick Tunnel as a permanent
  installation.
- **Existing Caddy/Nginx**: proxy both HTTP requests and WebSocket upgrades to
  `http://127.0.0.1:8787`, with a valid publicly trusted or tailnet-trusted
  certificate.

## Verify

Do not report success until these checks pass on the target host:

```sh
curl -fsS http://127.0.0.1:8787/readyz
curl -fsS https://sync.example.com/healthz
curl -fsS https://sync.example.com/readyz
curl -fsS https://sync.example.com/api/v1/meta
```

The metadata response must contain `"clipboard_sync": true` and
`"rime_dictionary_sync": false`. If using a tunnel or private mesh, verify
`https://<assigned-hostname>` instead of a public DNS name.

Check container status and logs without printing request bodies or tokens:

```sh
docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml ps
docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml logs --tail=100 server caddy
```

Failures to diagnose:

- **Certificate not issued**: DNS does not point to the host, inbound TCP
  80/443 is blocked, or another service owns port 80/443. Show the error and
  ask the user to fix DNS/firewall/proxy ownership; do not switch to plain HTTP.
- **Docker permission denied**: ask the user to run with a Docker-authorized
  account or grant access through the host's normal administrative process.
- **Tunnel gets 502**: confirm `http://127.0.0.1:8787/readyz` succeeds and the
  tunnel points to port 8787, not a container-only address.
- **WebSocket disconnects**: for an existing reverse proxy, preserve
  `Upgrade`/`Connection` and use a read timeout longer than the client's ping
  interval. Caddy from this repository handles WebSocket automatically.

## Upgrade and backup

Updating never requires deleting the data volume:

```sh
git pull --ff-only
./scripts/deploy-server.sh --domain sync.example.com
```

Preserve any local edits first; do not overwrite or discard a dirty checkout.
For a consistent backup, use SQLite's online backup API inside the running
container, copy only the completed backup out of `/tmp`, and store it with
restricted permissions:

```sh
CID="$(docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml ps -q server)"
docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml exec -T server \
  node --input-type=module -e \
  "import Database from 'better-sqlite3'; const db = new Database('/data/rimeflow.sqlite', { readonly: true }); await db.backup('/tmp/rimeflow-backup.sqlite'); db.close();"
docker cp "$CID:/tmp/rimeflow-backup.sqlite" "./rimeflow-backup-$(date +%Y%m%d-%H%M%S).sqlite"
chmod 600 ./rimeflow-backup-*.sqlite
```

Do not copy a live SQLite database, `-wal`, or `-shm` file directly.

## After deployment

Give the user the exact HTTPS base URL and tell them:

1. Enter that URL in each RimeFlow client's sync settings.
2. Pair the devices and verify the joining device's public key/fingerprint.
3. Clipboard sync is **off by default**; explicitly enable it after pairing.
4. Automatic writing to the system clipboard is separate and also off by
   default.
5. The server stores encrypted messages for a limited TTL and sees routing
   metadata; it cannot decrypt clipboard text. Their phone/computer still works
   fully offline when sync is off or the server is down.

Never print pairing codes, tokens, private keys, clipboard contents, or
complete invitation payloads in responses or logs.
