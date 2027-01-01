import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import test from "node:test";

import { serve } from "@hono/node-server";

import { createApp } from "../src/app.js";
import { openDatabase } from "../src/db.js";
import { SyncHub } from "../src/hub.js";
import { registerSyncWebSocket } from "../src/ws.js";
import { envelope, pairDevice, registerDevice, requestJson } from "./helpers.js";

class TestSocket {
  private readonly socket: WebSocket;
  private readonly openPromise: Promise<void>;
  private readonly queue: any[] = [];
  private readonly waiters: Array<{
    resolve: (value: any) => void;
    reject: (error: Error) => void;
    timer: NodeJS.Timeout;
  }> = [];
  readonly closed: Promise<{ code: number; reason: string }>;

  constructor(url: string) {
    this.socket = new WebSocket(url);
    this.openPromise = new Promise((resolve, reject) => {
      this.socket.addEventListener("open", () => resolve());
      this.socket.addEventListener("error", () => reject(new Error("socket error")));
    });
    this.closed = new Promise((resolve) => {
      this.socket.addEventListener("close", (event: any) => {
        resolve({ code: event.code, reason: event.reason });
      });
    });
    this.socket.addEventListener("message", (event: any) => {
      const value = JSON.parse(String(event.data));
      const waiter = this.waiters.shift();
      if (waiter) {
        clearTimeout(waiter.timer);
        waiter.resolve(value);
      } else {
        this.queue.push(value);
      }
    });
  }

  static async connect(url: string): Promise<TestSocket> {
    const client = new TestSocket(url);
    await client.openPromise;
    return client;
  }

  send(value: unknown): void {
    this.socket.send(typeof value === "string" ? value : JSON.stringify(value));
  }

  next(timeoutMs = 3_000): Promise<any> {
    if (this.queue.length > 0) {
      return Promise.resolve(this.queue.shift());
    }
    return new Promise((resolve, reject) => {
      const waiter = {
        resolve,
        reject,
        timer: setTimeout(() => {
          const index = this.waiters.indexOf(waiter);
          if (index >= 0) {
            this.waiters.splice(index, 1);
          }
          reject(new Error("timeout waiting for websocket message"));
        }, timeoutMs),
      };
      this.waiters.push(waiter);
    });
  }

  close(): void {
    this.socket.close();
  }
}

test("websocket authenticates, relays, acks and enforces revocation", async () => {
  const db = openDatabase(":memory:");
  const hub = new SyncHub(db);
  const app = createApp(db, hub);
  const injectWebSocket = registerSyncWebSocket(app, db, hub);
  const server = serve({ fetch: app.fetch, hostname: "127.0.0.1", port: 0 });
  injectWebSocket(server);
  await new Promise<void>((resolve) => {
    if (server.listening) {
      resolve();
    } else {
      server.once("listening", () => resolve());
    }
  });
  const port = (server.address() as AddressInfo).port;
  const url = `ws://127.0.0.1:${port}/ws`;

  const alice = await registerDevice(app, "dev_ws_alice_01");
  const bob = await pairDevice(app, alice, "dev_ws_bob_0001");
  const aliceInfo = { deviceId: alice.deviceId, groupId: alice.groupId };
  const bobInfo = { deviceId: bob.deviceId, groupId: bob.groupId };
  const sockets: TestSocket[] = [];

  try {
    const bad = await TestSocket.connect(url);
    sockets.push(bad);
    bad.send({ type: "hello", protocol_version: 1, token: "wrong-token" });
    const badError = await bad.next();
    assert.deepEqual(badError, { type: "error", code: "unauthorized_device", status: 401 });
    assert.equal((await bad.closed).code, 1008);

    const premature = await TestSocket.connect(url);
    sockets.push(premature);
    premature.send({ type: "pending" });
    assert.equal((await premature.next()).code, "unauthorized_device");
    assert.equal((await premature.closed).code, 1008);

    const aliceSocket = await TestSocket.connect(url);
    sockets.push(aliceSocket);
    aliceSocket.send({ type: "hello", protocol_version: 1, token: alice.token });
    const aliceHello = await aliceSocket.next();
    assert.equal(aliceHello.type, "hello_ok");
    assert.equal(aliceHello.protocol_version, 1);
    assert.equal(aliceHello.device_id, alice.deviceId);
    assert.equal(aliceHello.group_id, alice.groupId);
    assert.equal(aliceHello.latest_sequence, 0);
    assert.equal(aliceHello.group_epoch, 1);
    assert.equal(aliceHello.cursor, 0);

    const bobSocket = await TestSocket.connect(url);
    sockets.push(bobSocket);
    bobSocket.send({ type: "hello", protocol_version: 1, token: bob.token });
    assert.equal((await bobSocket.next()).type, "hello_ok");
    assert.equal(hub.connectionCount(), 2);

    aliceSocket.send("not json");
    assert.equal((await aliceSocket.next()).code, "invalid_frame");

    aliceSocket.send({
      type: "hello",
      protocol_version: 1,
      token: alice.token,
    });
    assert.equal((await aliceSocket.next()).code, "already_authenticated");

    const first = envelope(aliceInfo);
    aliceSocket.send({ type: "send", envelope: first });
    const sent = await aliceSocket.next();
    assert.equal(sent.type, "sent");
    assert.equal(sent.message_id, first.message_id);
    assert.equal(sent.server_sequence, 1);
    assert.equal(sent.duplicate, false);

    const delivered = await bobSocket.next();
    assert.equal(delivered.type, "message");
    assert.equal(delivered.server_sequence, 1);
    assert.equal(delivered.envelope.message_id, first.message_id);

    aliceSocket.send({ type: "ping" });
    const pong = await aliceSocket.next();
    assert.equal(pong.type, "pong");
    assert.equal(typeof pong.server_time_unix_ms, "number");

    bobSocket.send({ type: "pending" });
    const pending = await bobSocket.next();
    assert.equal(pending.type, "pending_result");
    assert.equal(pending.messages.length, 1);
    assert.equal(pending.messages[0].envelope.message_id, first.message_id);
    assert.equal(pending.acknowledged_sequence, 0);
    assert.equal(pending.cursor, 0);

    bobSocket.send({ type: "ack", server_sequence: 1 });
    const acked = await bobSocket.next();
    assert.deepEqual(acked, { type: "acked", last_acked_server_sequence: 1 });

    bobSocket.send({ type: "pending" });
    const pendingAfterAck = await bobSocket.next();
    assert.equal(pendingAfterAck.messages.length, 0);
    assert.equal(pendingAfterAck.acknowledged_sequence, 1);
    assert.equal(pendingAfterAck.cursor, 1);

    bobSocket.send({ type: "pending", after: "x" });
    assert.equal((await bobSocket.next()).code, "invalid_after");
    bobSocket.send({ type: "pending", limit: 0 });
    assert.equal((await bobSocket.next()).code, "invalid_limit");
    bobSocket.send({ type: "ack", server_sequence: -1 });
    assert.equal((await bobSocket.next()).code, "invalid_server_sequence");
    bobSocket.send({ type: "bogus" });
    assert.equal((await bobSocket.next()).code, "unknown_type");
    aliceSocket.send({ type: "send", envelope: {} });
    assert.equal((await aliceSocket.next()).code, "unsupported_protocol_version");

    const viaHttp = await requestJson(app, "POST", "/api/v1/messages", {
      token: alice.token,
      body: envelope(aliceInfo),
    });
    assert.equal(viaHttp.status, 200);
    assert.equal(viaHttp.json.server_sequence, 2);
    const httpBroadcast = await bobSocket.next();
    assert.equal(httpBroadcast.type, "message");
    assert.equal(httpBroadcast.server_sequence, 2);

    bobSocket.send({
      type: "send",
      envelope: envelope(bobInfo, { recipient_device_id: alice.deviceId }),
    });
    const bobSent = await bobSocket.next();
    assert.equal(bobSent.type, "sent");
    assert.equal(bobSent.server_sequence, 3);
    const aliceReceived = await aliceSocket.next();
    assert.equal(aliceReceived.type, "message");
    assert.equal(aliceReceived.server_sequence, 3);
    assert.equal(aliceReceived.envelope.recipient_device_id, alice.deviceId);

    const revoke = await requestJson(app, "DELETE", `/api/v1/devices/${bob.deviceId}`, {
      token: alice.token,
    });
    assert.equal(revoke.status, 200);
    assert.equal(revoke.json.revoked, true);

    const revokedNotice = await bobSocket.next();
    assert.deepEqual(revokedNotice, { type: "error", code: "device_revoked" });
    assert.equal((await bobSocket.closed).code, 1008);
    assert.equal(hub.connectionCount(), 1);

    const revokedHttp = await requestJson(app, "GET", "/api/v1/devices", { token: bob.token });
    assert.equal(revokedHttp.status, 401);

    aliceSocket.send({ type: "ping" });
    assert.equal((await aliceSocket.next()).type, "pong");

    aliceSocket.close();
    await aliceSocket.closed;
    let remaining = hub.connectionCount();
    for (let attempt = 0; attempt < 50 && remaining !== 0; attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, 10));
      remaining = hub.connectionCount();
    }
    assert.equal(remaining, 0);
  } finally {
    for (const socket of sockets) {
      try {
        socket.close();
      } catch {
        // already closed
      }
    }
    hub.closeAll();
    await new Promise<void>((resolve) => server.close(() => resolve()));
    db.close();
  }
});

test("websocket suppresses duplicate broadcasts and paginates offline pending messages", async () => {
  const db = openDatabase(":memory:");
  const hub = new SyncHub(db);
  const app = createApp(db, hub);
  const injectWebSocket = registerSyncWebSocket(app, db, hub);
  const server = serve({ fetch: app.fetch, hostname: "127.0.0.1", port: 0 });
  injectWebSocket(server);
  await new Promise<void>((resolve) => {
    if (server.listening) {
      resolve();
    } else {
      server.once("listening", () => resolve());
    }
  });
  const port = (server.address() as AddressInfo).port;
  const url = `ws://127.0.0.1:${port}/ws`;

  const alice = await registerDevice(app, "dev_dup_alice_01");
  const bob = await pairDevice(app, alice, "dev_dup_bob_0001");
  const aliceInfo = { deviceId: alice.deviceId, groupId: alice.groupId };
  const sockets: TestSocket[] = [];

  try {
    const aliceSocket = await TestSocket.connect(url);
    sockets.push(aliceSocket);
    aliceSocket.send({ type: "hello", protocol_version: 1, token: alice.token });
    assert.equal((await aliceSocket.next()).type, "hello_ok");

    const bobSocket = await TestSocket.connect(url);
    sockets.push(bobSocket);
    bobSocket.send({ type: "hello", protocol_version: 1, token: bob.token });
    assert.equal((await bobSocket.next()).type, "hello_ok");

    const first = envelope(aliceInfo);
    aliceSocket.send({ type: "send", envelope: first });
    const firstSent = await aliceSocket.next();
    assert.equal(firstSent.type, "sent");
    assert.equal(firstSent.duplicate, false);
    assert.equal((await bobSocket.next()).envelope.message_id, first.message_id);

    aliceSocket.send({ type: "send", envelope: first });
    const dupSent = await aliceSocket.next();
    assert.equal(dupSent.type, "sent");
    assert.equal(dupSent.server_sequence, firstSent.server_sequence);
    assert.equal(dupSent.duplicate, true);

    const second = envelope(aliceInfo);
    aliceSocket.send({ type: "send", envelope: second });
    assert.equal((await aliceSocket.next()).type, "sent");
    const nextForBob = await bobSocket.next();
    assert.equal(nextForBob.envelope.message_id, second.message_id);

    bobSocket.close();
    await bobSocket.closed;

    for (let index = 0; index < 5; index += 1) {
      const res = await requestJson(app, "POST", "/api/v1/messages", {
        token: alice.token,
        body: envelope(aliceInfo),
      });
      assert.equal(res.status, 200);
    }

    const bobReconnect = await TestSocket.connect(url);
    sockets.push(bobReconnect);
    bobReconnect.send({ type: "hello", protocol_version: 1, token: bob.token });
    const helloOk = await bobReconnect.next();
    assert.equal(helloOk.type, "hello_ok");
    assert.equal(helloOk.latest_sequence, 7);

    bobReconnect.send({ type: "pending", after: 2, limit: 2 });
    const page1 = await bobReconnect.next();
    assert.equal(page1.type, "pending_result");
    assert.deepEqual(
      page1.messages.map((item: { server_sequence: number }) => item.server_sequence),
      [3, 4],
    );
    assert.equal(page1.latest_sequence, 7);

    bobReconnect.send({ type: "pending", after: 4, limit: 2 });
    const page2 = await bobReconnect.next();
    assert.deepEqual(
      page2.messages.map((item: { server_sequence: number }) => item.server_sequence),
      [5, 6],
    );

    bobReconnect.send({ type: "pending", after: 6, limit: 2 });
    const page3 = await bobReconnect.next();
    assert.deepEqual(
      page3.messages.map((item: { server_sequence: number }) => item.server_sequence),
      [7],
    );

    bobReconnect.send({ type: "ack", server_sequence: 7 });
    assert.deepEqual(await bobReconnect.next(), { type: "acked", last_acked_server_sequence: 7 });
  } finally {
    for (const socket of sockets) {
      try {
        socket.close();
      } catch {
        // already closed
      }
    }
    hub.closeAll();
    await new Promise<void>((resolve) => server.close(() => resolve()));
    db.close();
  }
});

test("websocket negotiates optional capabilities and accepts direct message kinds", async () => {
  const db = openDatabase(":memory:");
  const hub = new SyncHub(db);
  const app = createApp(db, hub);
  const injectWebSocket = registerSyncWebSocket(app, db, hub);
  const server = serve({ fetch: app.fetch, hostname: "127.0.0.1", port: 0 });
  injectWebSocket(server);
  await new Promise<void>((resolve) => {
    if (server.listening) {
      resolve();
    } else {
      server.once("listening", () => resolve());
    }
  });
  const port = (server.address() as AddressInfo).port;
  const url = `ws://127.0.0.1:${port}/ws`;

  const alice = await registerDevice(app, "dev_cap_alice_01");
  const bob = await pairDevice(app, alice, "dev_cap_bob_0001");
  const aliceInfo = { deviceId: alice.deviceId, groupId: alice.groupId };
  const sockets: TestSocket[] = [];

  try {
    const aliceSocket = await TestSocket.connect(url);
    sockets.push(aliceSocket);
    aliceSocket.send({
      type: "hello",
      protocol_version: 1,
      token: alice.token,
      capabilities: ["group_roster.v1", "direct.signal.v1", "group_roster.v1"],
    });
    const aliceHello = await aliceSocket.next();
    assert.equal(aliceHello.type, "hello_ok");
    assert.deepEqual(aliceHello.server_capabilities, [
      "direct.signal.v1",
      "direct.endpoint.v1",
      "group_roster.v1",
    ]);
    assert.deepEqual(aliceHello.peer_capabilities, {});

    const bobSocket = await TestSocket.connect(url);
    sockets.push(bobSocket);
    bobSocket.send({
      type: "hello",
      protocol_version: 1,
      token: bob.token,
      capabilities: ["direct.signal.v1", "legacy.v1"],
    });
    const bobHello = await bobSocket.next();
    assert.equal(bobHello.type, "hello_ok");
    assert.deepEqual(bobHello.peer_capabilities[alice.deviceId], [
      "direct.signal.v1",
      "group_roster.v1",
    ]);

    const rosterEnvelope = envelope(aliceInfo, {
      kind: "group_roster",
      recipient_device_id: bob.deviceId,
    });
    aliceSocket.send({ type: "send", envelope: rosterEnvelope });
    const sent = await aliceSocket.next();
    assert.equal(sent.type, "sent");
    assert.equal(sent.message_id, rosterEnvelope.message_id);
    const delivered = await bobSocket.next();
    assert.equal(delivered.type, "message");
    assert.equal(delivered.envelope.kind, "group_roster");

    const invalid = await TestSocket.connect(url);
    sockets.push(invalid);
    invalid.send({
      type: "hello",
      protocol_version: 1,
      token: alice.token,
      capabilities: "group_roster.v1",
    });
    assert.deepEqual(await invalid.next(), {
      type: "error",
      code: "invalid_capabilities",
      status: 400,
    });
    assert.equal((await invalid.closed).code, 1008);
  } finally {
    for (const socket of sockets) {
      try {
        socket.close();
      } catch {
        // already closed
      }
    }
    hub.closeAll();
    await new Promise<void>((resolve) => server.close(() => resolve()));
    db.close();
  }
});
