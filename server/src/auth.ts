import { createHash, randomBytes, timingSafeEqual } from "node:crypto";

import type { MiddlewareHandler } from "hono";

import type { AppDatabase, DeviceRow } from "./db.js";
import { touchDevice } from "./db.js";
import type { SyncHub } from "./hub.js";

export interface AppEnv {
  Variables: {
    device: DeviceRow;
    hub: SyncHub;
  };
}

export function hashSecret(value: string): string {
  return createHash("sha256").update(value).digest("hex");
}

export function newToken(): string {
  return randomBytes(32).toString("base64url");
}

export function safeEqual(left: string, right: string): boolean {
  const a = Buffer.from(left);
  const b = Buffer.from(right);
  if (a.length !== b.length) {
    return false;
  }
  return timingSafeEqual(a, b);
}

export function extractBearer(header: string | undefined): string | null {
  if (!header) {
    return null;
  }
  const match = /^Bearer\s+(.+)$/i.exec(header.trim());
  return match?.[1]?.trim() ?? null;
}

export function findActiveDeviceByToken(
  db: AppDatabase,
  token: string,
): DeviceRow | null {
  if (!token) {
    return null;
  }
  const row = db
    .prepare("SELECT * FROM devices WHERE token_hash = ?")
    .get(hashSecret(token)) as DeviceRow | undefined;
  if (!row || row.status !== "active") {
    return null;
  }
  return row;
}

export function findDeviceById(
  db: AppDatabase,
  deviceId: string,
): DeviceRow | null {
  const row = db
    .prepare("SELECT * FROM devices WHERE device_id = ?")
    .get(deviceId) as DeviceRow | undefined;
  return row ?? null;
}

export function createAuthMiddleware(db: AppDatabase): MiddlewareHandler<AppEnv> {
  return async (c, next) => {
    const token = extractBearer(c.req.header("authorization"));
    const device = token ? findActiveDeviceByToken(db, token) : null;
    if (!device) {
      return c.json({ error: "unauthorized_device" }, 401);
    }
    touchDevice(db, device.device_id, Date.now());
    c.set("device", device);
    await next();
  };
}
