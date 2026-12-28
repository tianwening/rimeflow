import { serve } from "@hono/node-server";
import { join } from "node:path";

import { createApp, SERVICE_NAME, SERVICE_VERSION } from "./app.js";
import { loadConfig } from "./config.js";
import { openDatabase, runCleanup } from "./db.js";
import { SyncHub } from "./hub.js";
import { registerSyncWebSocket } from "./ws.js";

const config = loadConfig();
const databasePath = join(config.dataDir, "rimeflow.sqlite");
const db = openDatabase(databasePath);
const hub = new SyncHub(db);
const app = createApp(db, hub);
const injectWebSocket = registerSyncWebSocket(app, db, hub);

const cleanupIntervalMs = 5 * 60 * 1000;
const cleanupTimer = setInterval(() => {
  try {
    runCleanup(db);
  } catch (error) {
    console.error(
      "cleanup failed:",
      error instanceof Error ? error.name : "unknown error",
    );
  }
}, cleanupIntervalMs);
cleanupTimer.unref();

const server = serve(
  {
    fetch: app.fetch,
    hostname: config.host,
    port: config.port,
  },
  (info) => {
    console.log(
      `${SERVICE_NAME} ${SERVICE_VERSION} listening on http://${info.address}:${info.port}`,
    );
  },
);

injectWebSocket(server);

let shuttingDown = false;
function shutdown(signal: string): void {
  if (shuttingDown) {
    return;
  }
  shuttingDown = true;
  console.log(`Received ${signal}; shutting down`);
  clearInterval(cleanupTimer);
  hub.closeAll();
  server.close(() => {
    db.close();
    process.exitCode = 0;
  });
}

process.once("SIGINT", () => shutdown("SIGINT"));
process.once("SIGTERM", () => shutdown("SIGTERM"));
