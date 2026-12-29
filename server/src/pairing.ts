import { randomUUID } from "node:crypto";

import type { Hono, MiddlewareHandler } from "hono";

import { hashSecret, newToken, safeEqual, type AppEnv } from "./auth.js";
import type {
  AppDatabase,
  DeviceRow,
  InviteRow,
  PairingRequestRow,
} from "./db.js";
import {
  isNonEmptyString,
  isSafeId,
  MAX_INVITE_TTL_MS,
  MAX_PAIRING_REQUEST_TTL_MS,
} from "./validation.js";

const PLATFORMS = new Set(["windows", "macos", "android", "ios", "other"]);
const PUBLIC_KEY_PATTERN = /^[A-Za-z0-9_-]{16,256}$/;
const INVITE_HASH_PATTERN = /^[0-9a-f]{64}$/;
const MAX_PAYLOAD_BYTES = 64 * 1024;

async function readJson(c: { req: { json: () => Promise<unknown> } }): Promise<Record<string, unknown> | null> {
  try {
    const body = await c.req.json();
    if (typeof body === "object" && body !== null && !Array.isArray(body)) {
      return body as Record<string, unknown>;
    }
    return null;
  } catch {
    return null;
  }
}

function inviteState(invite: InviteRow, now: number): "pending" | "consumed" | "expired" {
  if (invite.consumed_at !== null) {
    return "consumed";
  }
  if (invite.expires_at <= now) {
    return "expired";
  }
  return "pending";
}

function validateDeviceFields(body: Record<string, unknown>): string | null {
  if (!isSafeId(body.device_id)) {
    return "invalid_device_id";
  }
  if (!isNonEmptyString(body.display_name, 64) || body.display_name.trim().length === 0) {
    return "invalid_display_name";
  }
  if (typeof body.platform !== "string" || !PLATFORMS.has(body.platform)) {
    return "invalid_platform";
  }
  if (typeof body.ed25519_public_key !== "string" || !PUBLIC_KEY_PATTERN.test(body.ed25519_public_key)) {
    return "invalid_ed25519_public_key";
  }
  if (typeof body.x25519_public_key !== "string" || !PUBLIC_KEY_PATTERN.test(body.x25519_public_key)) {
    return "invalid_x25519_public_key";
  }
  return null;
}

export function registerPairingRoutes(
  app: Hono<AppEnv>,
  db: AppDatabase,
  auth: MiddlewareHandler<AppEnv>,
): void {
  app.post("/api/v1/devices/register", async (c) => {
    const body = await readJson(c);
    if (!body) {
      return c.json({ error: "invalid_json" }, 400);
    }
    const invalid = validateDeviceFields(body);
    if (invalid) {
      return c.json({ error: invalid }, 400);
    }

    const deviceId = body.device_id as string;
    const existing = db
      .prepare("SELECT device_id FROM devices WHERE device_id = ?")
      .get(deviceId) as { device_id: string } | undefined;
    if (existing) {
      return c.json({ error: "device_exists" }, 409);
    }

    const now = Date.now();
    const groupId = `grp_${randomUUID().replaceAll("-", "")}`;
    const token = newToken();

    const register = db.transaction(() => {
      db.prepare(
        "INSERT INTO device_groups (group_id, owner_device_id, epoch, created_at) VALUES (?, ?, 1, ?)",
      ).run(groupId, deviceId, now);
      db.prepare(
        `INSERT INTO devices (
           device_id, group_id, display_name, platform, ed25519_public_key,
           x25519_public_key, token_hash, status, created_at, last_seen_at
         ) VALUES (?, ?, ?, ?, ?, ?, ?, 'active', ?, ?)`,
      ).run(
        deviceId,
        groupId,
        (body.display_name as string).trim(),
        body.platform as string,
        body.ed25519_public_key as string,
        body.x25519_public_key as string,
        hashSecret(token),
        now,
        now,
      );
      db.prepare(
        "INSERT INTO device_cursors (device_id, last_acked_sequence, updated_at) VALUES (?, 0, ?)",
      ).run(deviceId, now);
    });
    register();

    return c.json({ device_id: deviceId, group_id: groupId, token }, 201);
  });

  app.post("/api/v1/pairing/invites", auth, async (c) => {
    const device = c.get("device");
    const body = await readJson(c);
    if (!body) {
      return c.json({ error: "invalid_json" }, 400);
    }
    if (!isSafeId(body.invite_id)) {
      return c.json({ error: "invalid_invite_id" }, 400);
    }
    if (typeof body.invite_hash !== "string" || !INVITE_HASH_PATTERN.test(body.invite_hash)) {
      return c.json({ error: "invalid_invite_hash" }, 400);
    }
    if (typeof body.invite_payload !== "string" || body.invite_payload.length === 0 || body.invite_payload.length > 16 * 1024) {
      return c.json({ error: "invalid_invite_payload" }, 400);
    }
    const now = Date.now();
    if (
      typeof body.expires_at !== "number" ||
      !Number.isFinite(body.expires_at) ||
      body.expires_at <= now ||
      body.expires_at > now + MAX_INVITE_TTL_MS
    ) {
      return c.json({ error: "invalid_expiry" }, 400);
    }
    const exists = db
      .prepare("SELECT invite_id FROM pairing_invites WHERE invite_id = ?")
      .get(body.invite_id) as { invite_id: string } | undefined;
    if (exists) {
      return c.json({ error: "invite_exists" }, 409);
    }
    const group = db
      .prepare("SELECT owner_device_id, epoch FROM device_groups WHERE group_id = ?")
      .get(device.group_id) as { owner_device_id: string | null; epoch: number };
    if (group.owner_device_id && group.owner_device_id !== device.device_id) {
      return c.json({ error: "owner_only" }, 403);
    }
    db.prepare(
      `INSERT INTO pairing_invites (
         invite_id, group_id, inviter_device_id, invite_hash, invite_payload,
         epoch, created_at, expires_at
       ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
    ).run(
      body.invite_id as string,
      device.group_id,
      device.device_id,
      body.invite_hash as string,
      body.invite_payload as string,
      group.epoch,
      now,
      body.expires_at as number,
    );
    return c.json({ invite_id: body.invite_id, expires_at: body.expires_at }, 201);
  });

  app.get("/api/v1/pairing/invites/:invite_id", (c) => {
    const invite = db
      .prepare("SELECT * FROM pairing_invites WHERE invite_id = ?")
      .get(c.req.param("invite_id")) as InviteRow | undefined;
    if (!invite) {
      return c.json({ error: "pairing_not_found" }, 404);
    }
    return c.json({
      invite_id: invite.invite_id,
      group_id: invite.group_id,
      inviter_device_id: invite.inviter_device_id,
      invite_payload: invite.invite_payload,
      epoch: invite.epoch,
      state: inviteState(invite, Date.now()),
      expires_at: invite.expires_at,
    });
  });

  app.post("/api/v1/pairing/invites/:invite_id/join", async (c) => {
    const invite = db
      .prepare("SELECT * FROM pairing_invites WHERE invite_id = ?")
      .get(c.req.param("invite_id")) as InviteRow | undefined;
    if (!invite) {
      return c.json({ error: "pairing_not_found" }, 404);
    }
    const now = Date.now();
    const state = inviteState(invite, now);
    if (state === "consumed") {
      return c.json({ error: "pairing_already_used" }, 409);
    }
    if (state === "expired") {
      return c.json({ error: "pairing_expired" }, 410);
    }
    const body = await readJson(c);
    if (!body) {
      return c.json({ error: "invalid_json" }, 400);
    }
    const invalid = validateDeviceFields(body);
    if (invalid) {
      return c.json({ error: invalid }, 400);
    }
    if (!isNonEmptyString(body.invite_secret, 128)) {
      return c.json({ error: "invalid_invite_secret" }, 400);
    }
    if (typeof body.join_payload !== "string" || body.join_payload.length === 0 || body.join_payload.length > MAX_PAYLOAD_BYTES) {
      return c.json({ error: "invalid_join_payload" }, 400);
    }
    const expectedHash = hashSecret(`rimeflow-invite-v1:${body.invite_secret}`);
    if (!safeEqual(expectedHash, invite.invite_hash)) {
      return c.json({ error: "pairing_invalid" }, 403);
    }
    const existing = db
      .prepare("SELECT device_id FROM devices WHERE device_id = ?")
      .get(body.device_id as string) as { device_id: string } | undefined;
    if (existing) {
      return c.json({ error: "device_exists" }, 409);
    }
    const requestId = `pair_${randomUUID().replaceAll("-", "")}`;
    const requestSecret = newToken();
    const expiresAt = now + MAX_PAIRING_REQUEST_TTL_MS;
    db.prepare(
      `INSERT INTO pairing_requests (
         request_id, invite_id, group_id, joiner_device_id, display_name, platform,
         ed25519_public_key, x25519_public_key, join_payload, request_secret_hash,
         status, created_at, expires_at
       ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)`,
    ).run(
      requestId,
      invite.invite_id,
      invite.group_id,
      body.device_id as string,
      (body.display_name as string).trim(),
      body.platform as string,
      body.ed25519_public_key as string,
      body.x25519_public_key as string,
      body.join_payload as string,
      hashSecret(requestSecret),
      now,
      expiresAt,
    );
    return c.json({ request_id: requestId, request_secret: requestSecret, expires_at: expiresAt }, 201);
  });

  app.get("/api/v1/pairing/requests", auth, (c) => {
    const device = c.get("device");
    const inviteId = c.req.query("invite_id");
    if (!inviteId) {
      return c.json({ error: "invite_id_required" }, 400);
    }
    const invite = db
      .prepare("SELECT * FROM pairing_invites WHERE invite_id = ?")
      .get(inviteId) as InviteRow | undefined;
    if (!invite || invite.inviter_device_id !== device.device_id) {
      return c.json({ error: "pairing_not_found" }, 404);
    }
    const now = Date.now();
    db.prepare(
      "UPDATE pairing_requests SET status = 'expired', resolved_at = ? WHERE invite_id = ? AND status = 'pending' AND expires_at <= ?",
    ).run(now, inviteId, now);
    const rows = db
      .prepare(
        `SELECT request_id, joiner_device_id, display_name, platform, ed25519_public_key,
                x25519_public_key, join_payload, created_at, expires_at
         FROM pairing_requests
         WHERE invite_id = ? AND status = 'pending'
         ORDER BY created_at ASC`,
      )
      .all(inviteId) as Array<{
      request_id: string;
      joiner_device_id: string;
      display_name: string;
      platform: string;
      ed25519_public_key: string;
      x25519_public_key: string;
      join_payload: string;
      created_at: number;
      expires_at: number;
    }>;
    return c.json({
      requests: rows.map((row) => ({
        request_id: row.request_id,
        device_id: row.joiner_device_id,
        display_name: row.display_name,
        platform: row.platform,
        ed25519_public_key: row.ed25519_public_key,
        x25519_public_key: row.x25519_public_key,
        join_payload: row.join_payload,
        created_at: row.created_at,
        expires_at: row.expires_at,
      })),
    });
  });

  app.post("/api/v1/pairing/requests/:request_id/confirm", auth, async (c) => {
    const device = c.get("device");
    const request = db
      .prepare("SELECT * FROM pairing_requests WHERE request_id = ?")
      .get(c.req.param("request_id")) as PairingRequestRow | undefined;
    if (!request || request.group_id !== device.group_id) {
      return c.json({ error: "pairing_not_found" }, 404);
    }
    const group = db
      .prepare("SELECT owner_device_id FROM device_groups WHERE group_id = ?")
      .get(device.group_id) as { owner_device_id: string | null } | undefined;
    if (group?.owner_device_id && group.owner_device_id !== device.device_id) {
      return c.json({ error: "owner_only" }, 403);
    }
    const now = Date.now();
    if (request.status !== "pending") {
      return c.json({ error: "pairing_not_pending" }, 409);
    }
    if (request.expires_at <= now) {
      db.prepare("UPDATE pairing_requests SET status = 'expired', resolved_at = ? WHERE request_id = ?").run(
        now,
        request.request_id,
      );
      return c.json({ error: "pairing_expired" }, 410);
    }
    const body = await readJson(c);
    if (!body) {
      return c.json({ error: "invalid_json" }, 400);
    }
    if (typeof body.confirm_payload !== "string" || body.confirm_payload.length === 0 || body.confirm_payload.length > MAX_PAYLOAD_BYTES) {
      return c.json({ error: "invalid_confirm_payload" }, 400);
    }
    const memberCert = body.member_cert === undefined || body.member_cert === null ? null : body.member_cert;
    if (memberCert !== null && (typeof memberCert !== "string" || memberCert.length === 0 || memberCert.length > 16 * 1024)) {
      return c.json({ error: "invalid_member_cert" }, 400);
    }

    const confirm = db.transaction((): { ok: true; token: string } | { ok: false; error: string } => {
      const exists = db
        .prepare("SELECT device_id FROM devices WHERE device_id = ?")
        .get(request.joiner_device_id) as { device_id: string } | undefined;
      if (exists) {
        return { ok: false, error: "device_exists" };
      }
      const token = newToken();
      db.prepare(
        `INSERT INTO devices (
           device_id, group_id, display_name, platform, ed25519_public_key,
           x25519_public_key, token_hash, status, created_at, last_seen_at, member_cert
         ) VALUES (?, ?, ?, ?, ?, ?, ?, 'active', ?, ?, ?)`,
      ).run(
        request.joiner_device_id,
        request.group_id,
        request.display_name,
        request.platform,
        request.ed25519_public_key,
        request.x25519_public_key,
        hashSecret(token),
        now,
        now,
        memberCert,
      );
      db.prepare(
        "INSERT OR IGNORE INTO device_cursors (device_id, last_acked_sequence, updated_at) VALUES (?, 0, ?)",
      ).run(request.joiner_device_id, now);
      db.prepare(
        `UPDATE pairing_requests
         SET status = 'confirmed', confirm_payload = ?, joiner_token = ?, resolved_at = ?
         WHERE request_id = ?`,
      ).run(body.confirm_payload as string, token, now, request.request_id);
      db.prepare("UPDATE pairing_invites SET consumed_at = ? WHERE invite_id = ?").run(
        now,
        request.invite_id,
      );
      return { ok: true, token };
    });

    const outcome = confirm();
    if (!outcome.ok) {
      return c.json({ error: outcome.error }, 409);
    }
    return c.json({ device_id: request.joiner_device_id, status: "confirmed" });
  });

  app.post("/api/v1/pairing/requests/:request_id/reject", auth, (c) => {
    const device = c.get("device");
    const request = db
      .prepare("SELECT * FROM pairing_requests WHERE request_id = ?")
      .get(c.req.param("request_id")) as PairingRequestRow | undefined;
    if (!request || request.group_id !== device.group_id) {
      return c.json({ error: "pairing_not_found" }, 404);
    }
    if (request.status !== "pending") {
      return c.json({ error: "pairing_not_pending" }, 409);
    }
    db.prepare(
      "UPDATE pairing_requests SET status = 'rejected', resolved_at = ? WHERE request_id = ?",
    ).run(Date.now(), request.request_id);
    return c.json({ request_id: request.request_id, status: "rejected" });
  });

  app.get("/api/v1/pairing/requests/:request_id", (c) => {
    const request = db
      .prepare("SELECT * FROM pairing_requests WHERE request_id = ?")
      .get(c.req.param("request_id")) as PairingRequestRow | undefined;
    if (!request) {
      return c.json({ error: "pairing_not_found" }, 404);
    }
    const secret = c.req.query("secret");
    if (!secret || !safeEqual(hashSecret(secret), request.request_secret_hash)) {
      return c.json({ error: "pairing_invalid" }, 403);
    }
    const now = Date.now();
    let status = request.status;
    if (status === "pending" && request.expires_at <= now) {
      db.prepare("UPDATE pairing_requests SET status = 'expired', resolved_at = ? WHERE request_id = ?").run(
        now,
        request.request_id,
      );
      status = "expired";
    }
    if (status === "confirmed") {
      let token: string | null = request.joiner_token;
      if (token !== null) {
        db.prepare("UPDATE pairing_requests SET joiner_token = NULL WHERE request_id = ?").run(
          request.request_id,
        );
      }
      return c.json({
        request_id: request.request_id,
        status,
        device_id: request.joiner_device_id,
        group_id: request.group_id,
        confirm_payload: request.confirm_payload,
        token,
        token_delivered_before: token === null,
      });
    }
    return c.json({ request_id: request.request_id, status, expires_at: request.expires_at });
  });
}

export function isDeviceActiveInGroup(db: AppDatabase, device: DeviceRow): boolean {
  const row = db
    .prepare("SELECT status FROM devices WHERE device_id = ? AND group_id = ?")
    .get(device.device_id, device.group_id) as { status: string } | undefined;
  return row?.status === "active";
}
