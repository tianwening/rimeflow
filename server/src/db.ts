import Database from "better-sqlite3";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

export type AppDatabase = Database.Database;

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
