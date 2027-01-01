import assert from "node:assert/strict";
import test from "node:test";

import { createApp, SERVICE_NAME, SERVICE_VERSION } from "../src/app.js";
import { loadConfig } from "../src/config.js";
import { openDatabase } from "../src/db.js";

test("health endpoint reports service metadata", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const response = await app.request("/healthz");
    assert.equal(response.status, 200);
    assert.deepEqual(await response.json(), {
      status: "ok",
      service: SERVICE_NAME,
      version: SERVICE_VERSION,
      protocol_version: 1,
    });
  } finally {
    db.close();
  }
});

test("ready endpoint confirms SQLite access", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const response = await app.request("/readyz");
    assert.equal(response.status, 200);
    assert.deepEqual(await response.json(), {
      status: "ready",
      database: "ok",
    });
  } finally {
    db.close();
  }
});

test("meta endpoint advertises Phase 1 capabilities", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const response = await app.request("/api/v1/meta");
    assert.equal(response.status, 200);
    const body = (await response.json()) as {
      phase: string;
      capabilities: Record<string, boolean>;
    };
    assert.equal(body.phase, "phase-1");
    assert.deepEqual(body.capabilities, {
      pairing: true,
      clipboard_sync: true,
      rime_dictionary_sync: false,
      direct_signal: true,
      direct_endpoint: true,
      group_roster: true,
    });
  } finally {
    db.close();
  }
});

test("config validates the listening port", () => {
  assert.deepEqual(loadConfig({ RIMEFLOW_PORT: "9123" }), {
    host: "127.0.0.1",
    port: 9123,
    dataDir: "./data",
  });
  assert.throws(() => loadConfig({ RIMEFLOW_PORT: "70000" }), /Invalid RIMEFLOW_PORT/);
});
