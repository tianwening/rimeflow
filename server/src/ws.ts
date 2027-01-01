import { createNodeWebSocket } from "@hono/node-ws";
import type { Hono } from "hono";
import type { WSContext } from "hono/ws";

import { findActiveDeviceByToken, findDeviceById, type AppEnv } from "./auth.js";
import { parseClientCapabilities, SERVER_CAPABILITIES } from "./capabilities.js";
import { getCursor, latestGroupSequence, type AppDatabase } from "./db.js";
import type { Connection, SyncHub } from "./hub.js";
import { PROTOCOL_VERSION } from "./protocol-version.js";
import { ackMessage, listPending, sendMessage } from "./sync.js";

export type InjectWebSocket = ReturnType<typeof createNodeWebSocket>["injectWebSocket"];

const HELLO_TIMEOUT_MS = 10_000;
const MAX_FRAME_BYTES = 300 * 1024;

function sendJson(ws: WSContext, payload: Record<string, unknown>): void {
  try {
    ws.send(JSON.stringify(payload));
  } catch {
    // The socket is closing; onClose cleans up the connection.
  }
}

function sendError(ws: WSContext, code: string, status?: number): void {
  sendJson(ws, status === undefined ? { type: "error", code } : { type: "error", code, status });
}

function parseFrame(data: unknown): Record<string, unknown> | null {
  if (typeof data !== "string") {
    return null;
  }
  try {
    const parsed: unknown = JSON.parse(data);
    if (typeof parsed === "object" && parsed !== null && !Array.isArray(parsed)) {
      return parsed as Record<string, unknown>;
    }
    return null;
  } catch {
    return null;
  }
}

function isNonNegativeSafeInteger(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

export function registerSyncWebSocket(
  app: Hono<AppEnv>,
  db: AppDatabase,
  hub: SyncHub,
): InjectWebSocket {
  const { injectWebSocket, upgradeWebSocket } = createNodeWebSocket({ app });

  app.get(
    "/ws",
    upgradeWebSocket(() => {
      const connection: Connection = {
        ws: null as unknown as WSContext,
        deviceId: null,
        groupId: null,
        authenticated: false,
        capabilities: [],
      };
      let helloTimer: ReturnType<typeof setTimeout> | null = null;

      function clearHelloTimer(): void {
        if (helloTimer !== null) {
          clearTimeout(helloTimer);
          helloTimer = null;
        }
      }

      function reject(ws: WSContext, code: string, closeCode: number, status?: number): void {
        sendError(ws, code, status);
        clearHelloTimer();
        try {
          ws.close(closeCode, code);
        } catch {
          // Ignore close failures.
        }
      }

      function handleHello(ws: WSContext, frame: Record<string, unknown>): void {
        if (frame.protocol_version !== PROTOCOL_VERSION) {
          reject(ws, "unsupported_protocol_version", 1008, 400);
          return;
        }
        if (typeof frame.token !== "string" || frame.token.length === 0) {
          reject(ws, "unauthorized_device", 1008, 401);
          return;
        }
        const device = findActiveDeviceByToken(db, frame.token);
        if (!device) {
          reject(ws, "unauthorized_device", 1008, 401);
          return;
        }
        const parsedCapabilities = parseClientCapabilities(frame.capabilities);
        if (!parsedCapabilities.ok) {
          reject(ws, "invalid_capabilities", 1008, 400);
          return;
        }
        connection.deviceId = device.device_id;
        connection.groupId = device.group_id;
        connection.authenticated = true;
        connection.capabilities = parsedCapabilities.capabilities;
        clearHelloTimer();
        hub.register(connection);

        const group = db
          .prepare("SELECT epoch FROM device_groups WHERE group_id = ?")
          .get(device.group_id) as { epoch: number } | undefined;
        sendJson(ws, {
          type: "hello_ok",
          protocol_version: PROTOCOL_VERSION,
          device_id: device.device_id,
          group_id: device.group_id,
          latest_sequence: latestGroupSequence(db, device.group_id),
          group_epoch: group?.epoch ?? 1,
          cursor: getCursor(db, device.device_id),
          server_capabilities: [...SERVER_CAPABILITIES],
          peer_capabilities: hub.peerCapabilities(device.group_id, device.device_id),
        });
      }

      function handleAuthenticatedFrame(ws: WSContext, frame: Record<string, unknown>): void {
        if (connection.deviceId === null) {
          reject(ws, "unauthorized_device", 1008, 401);
          return;
        }
        const device = findDeviceById(db, connection.deviceId);
        if (!device || device.status !== "active" || device.group_id !== connection.groupId) {
          reject(ws, "device_revoked", 1008, 401);
          return;
        }

        switch (frame.type) {
          case "send": {
            const result = sendMessage(db, device, frame.envelope, hub.broadcast);
            if (result.status !== 200) {
              sendJson(ws, {
                type: "error",
                code: String(result.body.error ?? "send_failed"),
                status: result.status,
              });
              return;
            }
            const envelope =
              typeof frame.envelope === "object" && frame.envelope !== null
                ? (frame.envelope as Record<string, unknown>)
                : {};
            sendJson(ws, {
              type: "sent",
              message_id: envelope.message_id,
              server_sequence: result.body.server_sequence,
              duplicate: result.body.duplicate === true,
            });
            return;
          }
          case "pending": {
            if (frame.after !== undefined && !isNonNegativeSafeInteger(frame.after)) {
              sendJson(ws, { type: "error", code: "invalid_after", status: 400 });
              return;
            }
            if (
              frame.limit !== undefined &&
              (!isNonNegativeSafeInteger(frame.limit) || frame.limit < 1)
            ) {
              sendJson(ws, { type: "error", code: "invalid_limit", status: 400 });
              return;
            }
            const limit =
              frame.limit === undefined
                ? 100
                : Math.max(1, Math.min(frame.limit as number, 500));
            const result = listPending(db, device, frame.after as number | undefined, limit);
            sendJson(ws, {
              type: "pending_result",
              messages: result.messages,
              latest_sequence: result.latest_sequence,
              cursor: result.cursor,
              acknowledged_sequence: getCursor(db, device.device_id),
            });
            return;
          }
          case "ack": {
            if (!isNonNegativeSafeInteger(frame.server_sequence)) {
              sendJson(ws, { type: "error", code: "invalid_server_sequence", status: 400 });
              return;
            }
            const result = ackMessage(db, device, frame.server_sequence);
            sendJson(ws, { type: "acked", ...result });
            return;
          }
          case "ping": {
            sendJson(ws, { type: "pong", server_time_unix_ms: Date.now() });
            return;
          }
          default: {
            sendJson(ws, { type: "error", code: "unknown_type", status: 400 });
          }
        }
      }

      return {
        onOpen(_event, ws) {
          connection.ws = ws;
          helloTimer = setTimeout(() => {
            if (!connection.authenticated) {
              reject(ws, "hello_timeout", 1008, 408);
            }
          }, HELLO_TIMEOUT_MS);
          helloTimer.unref?.();
        },
        onMessage(event, ws) {
          const data = event.data;
          if (typeof data === "string" && Buffer.byteLength(data, "utf8") > MAX_FRAME_BYTES) {
            reject(ws, "message_too_large", 1009, 413);
            return;
          }
          const frame = parseFrame(data);
          if (!frame) {
            sendJson(ws, { type: "error", code: "invalid_frame", status: 400 });
            return;
          }
          if (!connection.authenticated) {
            if (frame.type !== "hello") {
              reject(ws, "unauthorized_device", 1008, 401);
              return;
            }
            handleHello(ws, frame);
            return;
          }
          if (frame.type === "hello") {
            sendJson(ws, { type: "error", code: "already_authenticated", status: 400 });
            return;
          }
          handleAuthenticatedFrame(ws, frame);
        },
        onClose() {
          clearHelloTimer();
          hub.unregister(connection);
        },
        onError() {
          clearHelloTimer();
          hub.unregister(connection);
        },
      };
    }),
  );

  return injectWebSocket;
}
