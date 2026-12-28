import { Hono } from "hono";

import { checkDatabase, type AppDatabase } from "./db.js";
import { PROTOCOL_VERSION } from "./protocol-version.js";

export const SERVICE_NAME = "rimeflow-server";
export const SERVICE_VERSION = "0.1.0";

export function createApp(db: AppDatabase): Hono {
  const app = new Hono();

  app.get("/healthz", (c) =>
    c.json({
      status: "ok",
      service: SERVICE_NAME,
      version: SERVICE_VERSION,
      protocol_version: PROTOCOL_VERSION,
    }),
  );

  app.get("/readyz", (c) => {
    try {
      if (!checkDatabase(db)) {
        return c.json({ status: "unavailable" }, 503);
      }
      return c.json({ status: "ready", database: "ok" });
    } catch {
      return c.json({ status: "unavailable", database: "error" }, 503);
    }
  });

  app.get("/api/v1/meta", (c) =>
    c.json({
      service: SERVICE_NAME,
      version: SERVICE_VERSION,
      phase: "phase-0",
      protocol_version: PROTOCOL_VERSION,
      capabilities: {
        pairing: false,
        clipboard_sync: false,
        rime_dictionary_sync: false,
      },
    }),
  );

  return app;
}
