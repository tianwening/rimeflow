import { Hono } from "hono";

import { createAuthMiddleware, type AppEnv } from "./auth.js";
import { checkDatabase, type AppDatabase } from "./db.js";
import { registerDeviceRoutes } from "./devices.js";
import { SyncHub } from "./hub.js";
import { registerMessageRoutes } from "./messages.js";
import { registerPairingRoutes } from "./pairing.js";
import { PROTOCOL_VERSION } from "./protocol-version.js";

export const SERVICE_NAME = "rimeflow-server";
export const SERVICE_VERSION = "0.1.0";

export function createApp(db: AppDatabase, hub: SyncHub = new SyncHub(db)): Hono<AppEnv> {
  const app = new Hono<AppEnv>();
  const auth = createAuthMiddleware(db);

  app.use("*", async (c, next) => {
    c.set("hub", hub);
    await next();
  });

  app.onError((_error, c) => c.json({ error: "internal_error" }, 500));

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
      phase: "phase-1",
      protocol_version: PROTOCOL_VERSION,
      capabilities: {
        pairing: true,
        clipboard_sync: true,
        rime_dictionary_sync: false,
        direct_signal: true,
        direct_endpoint: true,
        group_roster: true,
      },
    }),
  );

  registerDeviceRoutes(app, db, auth, hub);
  registerPairingRoutes(app, db, auth);
  registerMessageRoutes(app, db, auth);

  return app;
}
