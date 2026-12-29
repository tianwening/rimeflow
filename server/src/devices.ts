import type { Hono, MiddlewareHandler } from "hono";

import type { AppEnv } from "./auth.js";
import type { AppDatabase, DeviceRow } from "./db.js";
import type { SyncHub } from "./hub.js";
import { isNonEmptyString, isSafeId } from "./validation.js";

interface PublicDevice {
  device_id: string;
  display_name: string;
  platform: string;
  ed25519_public_key: string;
  x25519_public_key: string;
  status: string;
  created_at: number;
  last_seen_at: number | null;
  member_cert: string | null;
}

function toPublicDevice(row: DeviceRow): PublicDevice {
  return {
    device_id: row.device_id,
    display_name: row.display_name,
    platform: row.platform,
    ed25519_public_key: row.ed25519_public_key,
    x25519_public_key: row.x25519_public_key,
    status: row.status,
    created_at: row.created_at,
    last_seen_at: row.last_seen_at,
    member_cert: row.member_cert ?? null,
  };
}

export function registerDeviceRoutes(
  app: Hono<AppEnv>,
  db: AppDatabase,
  auth: MiddlewareHandler<AppEnv>,
  hub: SyncHub,
): void {
  app.get("/api/v1/devices", auth, (c) => {
    const device = c.get("device");
    const rows = db
      .prepare(
        `SELECT * FROM devices WHERE group_id = ? ORDER BY created_at ASC`,
      )
      .all(device.group_id) as DeviceRow[];
    return c.json({ devices: rows.map(toPublicDevice) });
  });

  app.patch("/api/v1/devices/:device_id", auth, async (c) => {
    const device = c.get("device");
    const targetId = c.req.param("device_id");
    if (!isSafeId(targetId)) {
      return c.json({ error: "invalid_device_id" }, 400);
    }
    let body: unknown;
    try {
      body = await c.req.json();
    } catch {
      return c.json({ error: "invalid_json" }, 400);
    }
    const record = body as Record<string, unknown> | null;
    if (!record || !isNonEmptyString(record.display_name, 64) || record.display_name.trim().length === 0) {
      return c.json({ error: "invalid_display_name" }, 400);
    }
    const target = db
      .prepare("SELECT * FROM devices WHERE device_id = ? AND group_id = ?")
      .get(targetId, device.group_id) as DeviceRow | undefined;
    if (!target) {
      return c.json({ error: "device_not_found" }, 404);
    }
    db.prepare("UPDATE devices SET display_name = ? WHERE device_id = ?").run(
      record.display_name.trim(),
      targetId,
    );
    return c.json({ device_id: targetId, display_name: record.display_name.trim() });
  });

  app.delete("/api/v1/devices/:device_id", auth, (c) => {
    const device = c.get("device");
    const targetId = c.req.param("device_id");
    if (targetId === device.device_id) {
      return c.json({ error: "cannot_revoke_self" }, 400);
    }
    const target = db
      .prepare("SELECT * FROM devices WHERE device_id = ? AND group_id = ?")
      .get(targetId, device.group_id) as DeviceRow | undefined;
    if (!target) {
      return c.json({ error: "device_not_found" }, 404);
    }
    if (target.status === "revoked") {
      return c.json({ device_id: targetId, revoked: true, already_revoked: true });
    }
    const now = Date.now();
    const revoke = db.transaction((): number => {
      db.prepare("UPDATE devices SET status = 'revoked', revoked_at = ? WHERE device_id = ?").run(
        now,
        targetId,
      );
      db.prepare(
        "DELETE FROM messages WHERE sender_device_id = ? OR recipient_device_id = ?",
      ).run(targetId, targetId);
      db.prepare("UPDATE device_groups SET epoch = epoch + 1 WHERE group_id = ?").run(
        device.group_id,
      );
      const row = db
        .prepare("SELECT epoch FROM device_groups WHERE group_id = ?")
        .get(device.group_id) as { epoch: number };
      return row.epoch;
    });
    const epoch = revoke();
    hub.closeDevice(targetId);
    return c.json({ device_id: targetId, revoked: true, group_epoch: epoch });
  });
}
