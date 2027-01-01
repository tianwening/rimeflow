import type { WSContext } from "hono/ws";

import { findDeviceById } from "./auth.js";
import type { AppDatabase } from "./db.js";
import type { StoredMessage } from "./sync.js";

export interface Connection {
  ws: WSContext;
  deviceId: string | null;
  groupId: string | null;
  authenticated: boolean;
  capabilities: string[];
}

export class SyncHub {
  private readonly connections = new Map<string, Set<Connection>>();

  constructor(private readonly db: AppDatabase) {}

  broadcast = (
    groupId: string,
    senderDeviceId: string,
    message: StoredMessage,
  ): void => {
    const group = this.connections.get(groupId);
    if (!group) {
      return;
    }
    const payload = JSON.stringify({
      type: "message",
      server_sequence: message.server_sequence,
      envelope: message.envelope,
    });
    const recipient = message.envelope.recipient_device_id ?? null;
    for (const connection of group) {
      if (!connection.authenticated || connection.deviceId === null) {
        continue;
      }
      if (connection.deviceId === senderDeviceId) {
        continue;
      }
      if (recipient !== null && connection.deviceId !== recipient) {
        continue;
      }
      const device = findDeviceById(this.db, connection.deviceId);
      if (!device || device.status !== "active") {
        continue;
      }
      try {
        connection.ws.send(payload);
      } catch {
        // A connection that is already closing is cleaned up by onClose.
      }
    }
  };

  register(connection: Connection): void {
    if (connection.groupId === null) {
      return;
    }
    let group = this.connections.get(connection.groupId);
    if (!group) {
      group = new Set();
      this.connections.set(connection.groupId, group);
    }
    group.add(connection);
  }

  unregister(connection: Connection): void {
    if (connection.groupId === null) {
      return;
    }
    const group = this.connections.get(connection.groupId);
    if (!group) {
      return;
    }
    group.delete(connection);
    if (group.size === 0) {
      this.connections.delete(connection.groupId);
    }
  }

  peerCapabilities(groupId: string, excludeDeviceId: string): Record<string, string[]> {
    const group = this.connections.get(groupId);
    if (!group) {
      return {};
    }
    const byDevice = new Map<string, Set<string>>();
    for (const connection of group) {
      if (
        !connection.authenticated ||
        connection.deviceId === null ||
        connection.deviceId === excludeDeviceId
      ) {
        continue;
      }
      const device = findDeviceById(this.db, connection.deviceId);
      if (!device || device.status !== "active") {
        continue;
      }
      let capabilities = byDevice.get(connection.deviceId);
      if (!capabilities) {
        capabilities = new Set();
        byDevice.set(connection.deviceId, capabilities);
      }
      for (const capability of connection.capabilities) {
        capabilities.add(capability);
      }
    }
    const output: Record<string, string[]> = {};
    for (const [deviceId, capabilities] of [...byDevice.entries()].sort(([left], [right]) =>
      left.localeCompare(right),
    )) {
      output[deviceId] = [...capabilities].sort();
    }
    return output;
  }

  closeDevice(deviceId: string): void {
    for (const group of this.connections.values()) {
      for (const connection of [...group]) {
        if (connection.deviceId !== deviceId) {
          continue;
        }
        try {
          connection.ws.send(JSON.stringify({ type: "error", code: "device_revoked" }));
        } catch {
          // Ignore send failures while closing.
        }
        try {
          connection.ws.close(1008, "device revoked");
        } catch {
          // Ignore close failures while closing.
        }
        group.delete(connection);
      }
    }
  }

  closeAll(): void {
    for (const group of this.connections.values()) {
      for (const connection of [...group]) {
        try {
          connection.ws.close(1001, "server shutting down");
        } catch {
          // Ignore close failures while shutting down.
        }
        group.delete(connection);
      }
    }
    this.connections.clear();
  }

  connectionCount(): number {
    let count = 0;
    for (const group of this.connections.values()) {
      count += group.size;
    }
    return count;
  }
}
