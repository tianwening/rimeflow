import {
  advanceCursor,
  getCursor,
  latestGroupSequence,
  type AppDatabase,
  type DeviceRow,
  type MessageRow,
} from "./db.js";
import {
  DEFAULT_MESSAGE_TTL_MS,
  validateEnvelope,
  type EnvelopeWire,
} from "./validation.js";

export interface StoredMessage {
  server_sequence: number;
  envelope: EnvelopeWire;
}

export type BroadcastFn = (
  groupId: string,
  senderDeviceId: string,
  message: StoredMessage,
) => void;

export interface SyncResult {
  status: number;
  body: Record<string, unknown>;
}

interface RateBucket {
  windowStart: number;
  count: number;
}

const RATE_LIMIT_PER_MINUTE = 300;
const rateBuckets = new Map<string, RateBucket>();

function checkRateLimit(deviceId: string, now: number): boolean {
  const bucket = rateBuckets.get(deviceId);
  if (!bucket || now - bucket.windowStart >= 60_000) {
    rateBuckets.set(deviceId, { windowStart: now, count: 1 });
    return true;
  }
  if (bucket.count >= RATE_LIMIT_PER_MINUTE) {
    return false;
  }
  bucket.count += 1;
  return true;
}

export function resetRateLimits(): void {
  rateBuckets.clear();
}

export function sendMessage(
  db: AppDatabase,
  device: DeviceRow,
  rawEnvelope: unknown,
  broadcast?: BroadcastFn,
  now: number = Date.now(),
): SyncResult {
  const validated = validateEnvelope(rawEnvelope, device, now);
  if (!validated.ok) {
    return { status: validated.status, body: { error: validated.code } };
  }
  const envelope = validated.envelope;

  const recipientId = envelope.recipient_device_id ?? null;
  if (recipientId !== null) {
    const recipient = db
      .prepare("SELECT device_id, group_id, status FROM devices WHERE device_id = ?")
      .get(recipientId) as
      | { device_id: string; group_id: string; status: string }
      | undefined;
    if (!recipient || recipient.group_id !== device.group_id || recipient.status !== "active") {
      return { status: 403, body: { error: "invalid_recipient" } };
    }
  }

  if (!checkRateLimit(device.device_id, now)) {
    return { status: 429, body: { error: "rate_limited" } };
  }

  const existing = db
    .prepare(
      "SELECT server_sequence, sender_device_id, group_id FROM messages WHERE message_id = ?",
    )
    .get(envelope.message_id) as
    | { server_sequence: number; sender_device_id: string; group_id: string }
    | undefined;
  if (existing) {
    if (existing.sender_device_id === device.device_id && existing.group_id === device.group_id) {
      return { status: 200, body: { server_sequence: existing.server_sequence, duplicate: true } };
    }
    return { status: 409, body: { error: "duplicate_message_id" } };
  }

  const serialized = JSON.stringify(envelope);
  const info = db
    .prepare(
      `INSERT INTO messages (
         message_id, group_id, sender_device_id, recipient_device_id, kind,
         envelope_json, created_at, expires_at
       ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
    )
    .run(
      envelope.message_id,
      device.group_id,
      device.device_id,
      recipientId,
      envelope.kind,
      serialized,
      now,
      validated.expiresAt ?? now + DEFAULT_MESSAGE_TTL_MS,
    );
  const serverSequence = Number(info.lastInsertRowid);
  broadcast?.(device.group_id, device.device_id, { server_sequence: serverSequence, envelope });
  return { status: 200, body: { server_sequence: serverSequence } };
}

export interface PendingMessage {
  server_sequence: number;
  envelope: EnvelopeWire;
}

export function listPending(
  db: AppDatabase,
  device: DeviceRow,
  after?: number,
  limit = 100,
  now: number = Date.now(),
): { messages: PendingMessage[]; latest_sequence: number; cursor: number } {
  const cursor = after ?? getCursor(db, device.device_id);
  const boundedLimit = Math.max(1, Math.min(Math.trunc(limit), 500));
  const rows = db
    .prepare(
      `SELECT server_sequence, envelope_json FROM messages
       WHERE group_id = ?
         AND server_sequence > ?
         AND (recipient_device_id IS NULL OR recipient_device_id = ?)
         AND sender_device_id <> ?
         AND (expires_at IS NULL OR expires_at > ?)
       ORDER BY server_sequence ASC
       LIMIT ?`,
    )
    .all(device.group_id, cursor, device.device_id, device.device_id, now, boundedLimit) as Array<{
    server_sequence: number;
    envelope_json: string;
  }>;

  return {
    messages: rows.map((row) => ({
      server_sequence: row.server_sequence,
      envelope: JSON.parse(row.envelope_json) as EnvelopeWire,
    })),
    latest_sequence: latestGroupSequence(db, device.group_id),
    cursor,
  };
}

export function ackMessage(
  db: AppDatabase,
  device: DeviceRow,
  serverSequence: number,
  now: number = Date.now(),
): { last_acked_server_sequence: number } {
  const cursor = advanceCursor(db, device.device_id, serverSequence, now);
  return { last_acked_server_sequence: cursor };
}

export function syncStatus(
  db: AppDatabase,
  device: DeviceRow,
  now: number = Date.now(),
): {
  latest_sequence: number;
  cursor: number;
  pending: number;
  group_epoch: number;
} {
  const cursor = getCursor(db, device.device_id);
  const pendingRow = db
    .prepare(
      `SELECT COUNT(*) AS count FROM messages
       WHERE group_id = ?
         AND server_sequence > ?
         AND (recipient_device_id IS NULL OR recipient_device_id = ?)
         AND sender_device_id <> ?
         AND (expires_at IS NULL OR expires_at > ?)`,
    )
    .get(device.group_id, cursor, device.device_id, device.device_id, now) as { count: number };
  const group = db
    .prepare("SELECT epoch FROM device_groups WHERE group_id = ?")
    .get(device.group_id) as { epoch: number } | undefined;
  return {
    latest_sequence: latestGroupSequence(db, device.group_id),
    cursor,
    pending: pendingRow.count,
    group_epoch: group?.epoch ?? 1,
  };
}

export function listMessagesSince(
  db: AppDatabase,
  groupId: string,
  after: number,
): MessageRow[] {
  return db
    .prepare(
      "SELECT * FROM messages WHERE group_id = ? AND server_sequence > ? ORDER BY server_sequence ASC",
    )
    .all(groupId, after) as MessageRow[];
}
