import { createNodeWebSocket } from "@hono/node-ws";
import type { Hono } from "hono";

export type InjectWebSocket = ReturnType<typeof createNodeWebSocket>["injectWebSocket"];

export function registerPhase0WebSocket(app: Hono): InjectWebSocket {
  const { injectWebSocket, upgradeWebSocket } = createNodeWebSocket({ app });

  app.get(
    "/ws",
    upgradeWebSocket(() => ({
      onOpen(_event, ws) {
        ws.send(
          JSON.stringify({
            type: "error",
            code: "sync_not_implemented",
            message: "RimeFlow sync is not available in Phase 0",
          }),
        );
        ws.close(1008, "RimeFlow sync is not available in Phase 0");
      },
    })),
  );

  return injectWebSocket;
}
