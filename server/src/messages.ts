import type { Hono, MiddlewareHandler } from "hono";
import type { ContentfulStatusCode } from "hono/utils/http-status";

import type { AppEnv } from "./auth.js";
import { getCursor, type AppDatabase } from "./db.js";
import { ackMessage, listPending, sendMessage, syncStatus } from "./sync.js";

function parseNonNegativeInteger(value: string | undefined): number | null | "invalid" {
  if (value === undefined) {
    return null;
  }
  if (!/^\d+$/.test(value)) {
    return "invalid";
  }
  const parsed = Number(value);
  if (!Number.isSafeInteger(parsed)) {
    return "invalid";
  }
  return parsed;
}

export function registerMessageRoutes(
  app: Hono<AppEnv>,
  db: AppDatabase,
  auth: MiddlewareHandler<AppEnv>,
): void {
  app.post("/api/v1/messages", auth, async (c) => {
    let body: unknown;
    try {
      body = await c.req.json();
    } catch {
      return c.json({ error: "invalid_json" }, 400);
    }
    const device = c.get("device");
    const hub = c.get("hub");
    const result = sendMessage(db, device, body, hub.broadcast);
    return c.json(result.body, result.status as ContentfulStatusCode);
  });

  app.get("/api/v1/messages/pending", auth, (c) => {
    const after = parseNonNegativeInteger(c.req.query("after"));
    if (after === "invalid") {
      return c.json({ error: "invalid_after" }, 400);
    }
    const limitRaw = parseNonNegativeInteger(c.req.query("limit"));
    if (limitRaw === "invalid") {
      return c.json({ error: "invalid_limit" }, 400);
    }
    const device = c.get("device");
    const limit = limitRaw === null ? 100 : Math.max(1, Math.min(limitRaw, 500));
    const result = listPending(db, device, after ?? undefined, limit);
    return c.json({
      messages: result.messages,
      latest_sequence: result.latest_sequence,
      cursor: result.cursor,
      acknowledged_sequence: getCursor(db, device.device_id),
    });
  });

  app.post("/api/v1/messages/ack", auth, async (c) => {
    let body: unknown;
    try {
      body = await c.req.json();
    } catch {
      return c.json({ error: "invalid_json" }, 400);
    }
    const record =
      typeof body === "object" && body !== null && !Array.isArray(body)
        ? (body as Record<string, unknown>)
        : null;
    const sequence = record?.server_sequence;
    if (
      typeof sequence !== "number" ||
      !Number.isSafeInteger(sequence) ||
      sequence < 0
    ) {
      return c.json({ error: "invalid_server_sequence" }, 400);
    }
    const device = c.get("device");
    const result = ackMessage(db, device, sequence);
    return c.json(result);
  });

  app.get("/api/v1/sync/status", auth, (c) => {
    const device = c.get("device");
    return c.json(syncStatus(db, device));
  });
}
