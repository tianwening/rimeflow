import Database from "better-sqlite3";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

export type AppDatabase = Database.Database;

export interface DeviceRow {
  device_id: string;
  group_id: string;
  display_name: string;
  platform: string;
  ed25519_public_key: string;
  x25519_public_key: string;
  token_hash: string;
  status: "active" | "revoked";
  created_at: number;
  last_seen_at: number | null;
  revoked_at: number | null;
  member_cert: string | null;
}

export interface ClientRow {
  device_id: string;
  group_id: string;
  display_name: string;
  platform: string;
  ed25519_public_key: string;
  x25519_public_key: string;
  status: "active" | "revoked";
  created_at: number;
  last_seen_at: number | null;
  member_cert: string | null;
}

export interface GroupRow {
  group_id: string;
  owner_device_id: string | null;
  epoch: number;
  created_at: number;
}

export interface InviteRow {
  invite_id: string;
  group_id: string;
  inviter_device_id: string;
  invite_hash: string;
  invite_payload: string;
  epoch: number;
  created_at: number;
  expires_at: number;
  consumed_at: number | null;
}

export interface PairingRequestRow {
  request_id: string;
  invite_id: string;
  group_id: string;
  joiner_device_id: string;
  display_name: string;
  platform: string;
  ed25519_public_key: string;
  x25519_public_key: string;
  join_payload: string;
  confirm_payload: string | null;
  request_secret_hash: string;
  joiner_token: string | null;
  status: "pending" | "confirmed" | "rejected" | "expired";
  created_at: number;
  expires_at: number;
  resolved_at: number | null;
}

export interface MessageRow {
  server_sequence: number;
  message_id: string;
  group_id: string;
  sender_device_id: string;
  recipient_device_id: string | null;
  kind: string;
  envelope_json: string;
  created_at: number;
  expires_at: number | null;
  delivered_at: number | null;
}

interface Migration {
  version: number;
  sql: string;
}

const MIGRATIONS: readonly Migration[] = [
  {
    version: 1,
    sql: `
      CREATE TABLE server_metadata (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
      ) STRICT;

      INSERT INTO server_metadata (key, value)
      VALUES ('phase', 'phase-0');
    `,
  },
  {
    version: 2,
    sql: `
      CREATE TABLE device_groups (
        group_id TEXT PRIMARY KEY,
        epoch INTEGER NOT NULL DEFAULT 1,
        created_at INTEGER NOT NULL
      ) STRICT;

      CREATE TABLE devices (
        device_id TEXT PRIMARY KEY,
        group_id TEXT NOT NULL REFERENCES device_groups(group_id),
        display_name TEXT NOT NULL,
        platform TEXT NOT NULL,
        ed25519_public_key TEXT NOT NULL,
        x25519_public_key TEXT NOT NULL,
        token_hash TEXT NOT NULL UNIQUE,
        status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'revoked')),
        created_at INTEGER NOT NULL,
        last_seen_at INTEGER,
        revoked_at INTEGER
      ) STRICT;

      CREATE INDEX idx_devices_group ON devices(group_id);

      CREATE TABLE pairing_invites (
        invite_id TEXT PRIMARY KEY,
        group_id TEXT NOT NULL REFERENCES device_groups(group_id),
        inviter_device_id TEXT NOT NULL REFERENCES devices(device_id),
        invite_hash TEXT NOT NULL,
        invite_payload TEXT NOT NULL,
        epoch INTEGER NOT NULL,
        created_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL,
        consumed_at INTEGER
      ) STRICT;

      CREATE INDEX idx_invites_expires ON pairing_invites(expires_at);

      CREATE TABLE pairing_requests (
        request_id TEXT PRIMARY KEY,
        invite_id TEXT NOT NULL REFERENCES pairing_invites(invite_id),
        group_id TEXT NOT NULL,
        joiner_device_id TEXT NOT NULL,
        display_name TEXT NOT NULL,
        platform TEXT NOT NULL,
        ed25519_public_key TEXT NOT NULL,
        x25519_public_key TEXT NOT NULL,
        join_payload TEXT NOT NULL,
        confirm_payload TEXT,
        request_secret_hash TEXT NOT NULL,
        joiner_token TEXT,
        status TEXT NOT NULL DEFAULT 'pending'
          CHECK (status IN ('pending', 'confirmed', 'rejected', 'expired')),
        created_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL,
        resolved_at INTEGER
      ) STRICT;

      CREATE INDEX idx_pairing_requests_invite ON pairing_requests(invite_id, status);

      CREATE TABLE messages (
        server_sequence INTEGER PRIMARY KEY AUTOINCREMENT,
        message_id TEXT NOT NULL UNIQUE,
        group_id TEXT NOT NULL,
        sender_device_id TEXT NOT NULL,
        recipient_device_id TEXT,
        kind TEXT NOT NULL,
        envelope_json TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        expires_at INTEGER,
        delivered_at INTEGER
      ) STRICT;

      CREATE INDEX idx_messages_group_seq ON messages(group_id, server_sequence);
      CREATE INDEX idx_messages_recipient_seq ON messages(recipient_device_id, server_sequence);
      CREATE INDEX idx_messages_expires ON messages(expires_at);

      CREATE TABLE device_cursors (
        device_id TEXT PRIMARY KEY REFERENCES devices(device_id),
        last_acked_sequence INTEGER NOT NULL DEFAULT 0,
        updated_at INTEGER NOT NULL
      ) STRICT;

      UPDATE server_metadata SET value = 'phase-1' WHERE key = 'phase';
    `,
  },
  {
    version: 3,
    sql: `
      ALTER TABLE device_groups ADD COLUMN owner_device_id TEXT;
      ALTER TABLE devices ADD COLUMN member_cert TEXT;

      UPDATE device_groups
      SET owner_device_id = (
        SELECT d.device_id
        FROM devices d
        WHERE d.group_id = device_groups.group_id
        ORDER BY d.created_at ASC, d.rowid ASC
        LIMIT 1
      )
      WHERE owner_device_id IS NULL;
    `,
  },
];

export function openDatabase(fileName: string): AppDatabase {
  if (fileName !== ":memory:") {
    mkdirSync(dirname(fileName), { recursive: true });
  }

  const db = new Database(fileName);
  db.pragma("journal_mode = WAL");
  db.pragma("foreign_keys = ON");

  db.exec(`
    CREATE TABLE IF NOT EXISTS schema_migrations (
      version INTEGER PRIMARY KEY,
      applied_at TEXT NOT NULL
    ) STRICT;
  `);

  const applied = new Set(
    (
      db.prepare("SELECT version FROM schema_migrations").all() as Array<{
        version: number;
      }>
    ).map((row) => row.version),
  );

  const applyMigration = db.transaction((migration: Migration): void => {
    db.exec(migration.sql);
    db.prepare(
      "INSERT INTO schema_migrations (version, applied_at) VALUES (?, ?)",
    ).run(migration.version, new Date().toISOString());
  });

  for (const migration of MIGRATIONS) {
    if (!applied.has(migration.version)) {
      applyMigration(migration);
    }
  }

  return db;
}

export function checkDatabase(db: AppDatabase): boolean {
  const row = db.prepare("SELECT 1 AS ok").get() as { ok: number };
  return row.ok === 1;
}

export function touchDevice(db: AppDatabase, deviceId: string, now: number): void {
  db.prepare("UPDATE devices SET last_seen_at = ? WHERE device_id = ?").run(
    now,
    deviceId,
  );
}

export function getCursor(db: AppDatabase, deviceId: string): number {
  const row = db
    .prepare("SELECT last_acked_sequence AS seq FROM device_cursors WHERE device_id = ?")
    .get(deviceId) as { seq: number } | undefined;
  return row?.seq ?? 0;
}

export function advanceCursor(db: AppDatabase, deviceId: string, sequence: number, now: number): number {
  const current = getCursor(db, deviceId);
  const next = Math.max(current, sequence);
  db.prepare(
    `INSERT INTO device_cursors (device_id, last_acked_sequence, updated_at)
     VALUES (?, ?, ?)
     ON CONFLICT(device_id) DO UPDATE SET
       last_acked_sequence = MAX(last_acked_sequence, excluded.last_acked_sequence),
       updated_at = excluded.updated_at`,
  ).run(deviceId, next, now);
  return getCursor(db, deviceId);
}

export function latestGroupSequence(db: AppDatabase, groupId: string): number {
  const row = db
    .prepare("SELECT COALESCE(MAX(server_sequence), 0) AS seq FROM messages WHERE group_id = ?")
    .get(groupId) as { seq: number };
  return row.seq;
}

export function runCleanup(db: AppDatabase, now: number = Date.now()): {
  messages: number;
  invites: number;
  requests: number;
} {
  const messages = db
    .prepare("DELETE FROM messages WHERE expires_at IS NOT NULL AND expires_at <= ?")
    .run(now).changes;
  const requests = db
    .prepare(
      "UPDATE pairing_requests SET status = 'expired', resolved_at = ? WHERE status = 'pending' AND expires_at <= ?",
    )
    .run(now, now).changes;
  db.prepare(
    `DELETE FROM pairing_requests
     WHERE invite_id IN (
       SELECT invite_id FROM pairing_invites WHERE consumed_at IS NULL AND expires_at <= ?
     )`,
  ).run(now);
  const invites = db
    .prepare(
      "DELETE FROM pairing_invites WHERE consumed_at IS NULL AND expires_at <= ?",
    )
    .run(now).changes;
  return { messages, invites, requests };
}
