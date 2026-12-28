import { serve } from "@hono/node-server";
import { join } from "node:path";

import { createApp, SERVICE_NAME, SERVICE_VERSION } from "./app.js";
import { loadConfig } from "./config.js";
import { openDatabase } from "./db.js";
import { registerPhase0WebSocket } from "./ws.js";

const config = loadConfig();
const databasePath = join(config.dataDir, "rimeflow.sqlite");
const db = openDatabase(databasePath);
const app = createApp(db);
const injectWebSocket = registerPhase0WebSocket(app);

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
  server.close(() => {
    db.close();
    process.exitCode = 0;
  });
}

process.once("SIGINT", () => shutdown("SIGINT"));
process.once("SIGTERM", () => shutdown("SIGTERM"));
