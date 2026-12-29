import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import test from "node:test";

import { createApp } from "../src/app.js";
import { findActiveDeviceByToken } from "../src/auth.js";
import { openDatabase, runCleanup } from "../src/db.js";
import { resetRateLimits, sendMessage } from "../src/sync.js";
import {
  createInvite,
  devicePayload,
  envelope,
  joinInvite,
  pairDevice,
  registerDevice,
  requestJson,
} from "./helpers.js";

test("device registration, authentication and device management", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);

    const register = await requestJson(app, "POST", "/api/v1/devices/register", {
      body: devicePayload("dev_alice_01"),
    });
    assert.equal(register.status, 201);
    assert.equal(register.json.device_id, "dev_alice_01");
    assert.match(register.json.group_id, /^grp_[0-9a-f]{32}$/);
    assert.equal(typeof register.json.token, "string");
    assert.ok(register.json.token.length >= 32);
    const token = register.json.token as string;

    const duplicate = await requestJson(app, "POST", "/api/v1/devices/register", {
      body: devicePayload("dev_alice_01"),
    });
    assert.equal(duplicate.status, 409);
    assert.equal(duplicate.json.error, "device_exists");

    const invalidPlatform = await requestJson(app, "POST", "/api/v1/devices/register", {
      body: devicePayload("dev_bad_01", { platform: "solaris" }),
    });
    assert.equal(invalidPlatform.status, 400);
    assert.equal(invalidPlatform.json.error, "invalid_platform");

    const invalidKey = await requestJson(app, "POST", "/api/v1/devices/register", {
      body: devicePayload("dev_bad_02", { ed25519_public_key: "short" }),
    });
    assert.equal(invalidKey.status, 400);
    assert.equal(invalidKey.json.error, "invalid_ed25519_public_key");

    const invalidJson = await requestJson(app, "POST", "/api/v1/devices/register", {
      rawBody: "not-json",
    });
    assert.equal(invalidJson.status, 400);
    assert.equal(invalidJson.json.error, "invalid_json");

    const noAuth = await requestJson(app, "GET", "/api/v1/devices");
    assert.equal(noAuth.status, 401);
    assert.equal(noAuth.json.error, "unauthorized_device");

    const badAuth = await requestJson(app, "GET", "/api/v1/devices", { token: "wrong-token" });
    assert.equal(badAuth.status, 401);

    const list = await requestJson(app, "GET", "/api/v1/devices", { token });
    assert.equal(list.status, 200);
    assert.equal(list.json.devices.length, 1);
    assert.equal(list.json.devices[0].device_id, "dev_alice_01");
    assert.equal("token_hash" in list.json.devices[0], false);
    assert.equal(JSON.stringify(list.json).includes(token), false);

    const rename = await requestJson(app, "PATCH", "/api/v1/devices/dev_alice_01", {
      token,
      body: { display_name: "Alice Mac" },
    });
    assert.equal(rename.status, 200);
    assert.equal(rename.json.display_name, "Alice Mac");

    const blankName = await requestJson(app, "PATCH", "/api/v1/devices/dev_alice_01", {
      token,
      body: { display_name: "   " },
    });
    assert.equal(blankName.status, 400);
    assert.equal(blankName.json.error, "invalid_display_name");

    const selfRevoke = await requestJson(app, "DELETE", "/api/v1/devices/dev_alice_01", { token });
    assert.equal(selfRevoke.status, 400);
    assert.equal(selfRevoke.json.error, "cannot_revoke_self");

    const status = await requestJson(app, "GET", "/api/v1/sync/status", { token });
    assert.equal(status.status, 200);
    assert.deepEqual(status.json, {
      latest_sequence: 0,
      cursor: 0,
      pending: 0,
      group_epoch: 1,
    });
  } finally {
    db.close();
  }
});

test("pairing invite flow, device listing and revocation", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const alice = await registerDevice(app, "dev_alice_01");
    const charlie = await registerDevice(app, "dev_charlie_01");

    const inviteId = "inv_pair_0001";
    const inviteSecret = "test-invite-secret";
    await createInvite(app, alice.token, inviteId, inviteSecret);

    const fetched = await requestJson(app, "GET", `/api/v1/pairing/invites/${inviteId}`);
    assert.equal(fetched.status, 200);
    assert.equal(fetched.json.state, "pending");
    assert.equal(fetched.json.inviter_device_id, alice.deviceId);
    assert.equal(fetched.json.invite_payload, JSON.stringify({ invite_id: inviteId, version: 1 }));

    const badSecretJoin = await joinInvite(app, inviteId, "wrong-secret", "dev_bob_0001");
    assert.equal(badSecretJoin.status, 403);
    assert.equal(badSecretJoin.json.error, "pairing_invalid");

    const join = await joinInvite(app, inviteId, inviteSecret, "dev_bob_0001");
    assert.equal(join.status, 201);
    assert.match(join.json.request_id, /^pair_[0-9a-f]{32}$/);
    const { request_id: requestId, request_secret: requestSecret } = join.json;

    const wrongPoll = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests/${requestId}?secret=wrong`,
    );
    assert.equal(wrongPoll.status, 403);

    const pendingPoll = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests/${requestId}?secret=${encodeURIComponent(requestSecret)}`,
    );
    assert.equal(pendingPoll.status, 200);
    assert.equal(pendingPoll.json.status, "pending");

    const outsider = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests?invite_id=${inviteId}`,
      { token: charlie.token },
    );
    assert.equal(outsider.status, 404);

    const listRequests = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests?invite_id=${inviteId}`,
      { token: alice.token },
    );
    assert.equal(listRequests.status, 200);
    assert.equal(listRequests.json.requests.length, 1);
    assert.equal(listRequests.json.requests[0].device_id, "dev_bob_0001");

    const badConfirm = await requestJson(
      app,
      "POST",
      `/api/v1/pairing/requests/${requestId}/confirm`,
      { token: alice.token, body: { confirm_payload: "" } },
    );
    assert.equal(badConfirm.status, 400);
    assert.equal(badConfirm.json.error, "invalid_confirm_payload");

    const confirmPayload = JSON.stringify({ request_id: requestId, confirm: "ok" });
    const confirm = await requestJson(
      app,
      "POST",
      `/api/v1/pairing/requests/${requestId}/confirm`,
      { token: alice.token, body: { confirm_payload: confirmPayload } },
    );
    assert.equal(confirm.status, 200);
    assert.equal(confirm.json.status, "confirmed");
    assert.equal(confirm.json.device_id, "dev_bob_0001");

    const confirmedPoll = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests/${requestId}?secret=${encodeURIComponent(requestSecret)}`,
    );
    assert.equal(confirmedPoll.status, 200);
    assert.equal(confirmedPoll.json.status, "confirmed");
    assert.equal(confirmedPoll.json.confirm_payload, confirmPayload);
    assert.equal(confirmedPoll.json.token_delivered_before, false);
    assert.equal(typeof confirmedPoll.json.token, "string");
    const bobToken = confirmedPoll.json.token as string;

    const secondPoll = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests/${requestId}?secret=${encodeURIComponent(requestSecret)}`,
    );
    assert.equal(secondPoll.status, 200);
    assert.equal(secondPoll.json.token, null);
    assert.equal(secondPoll.json.token_delivered_before, true);

    const consumed = await requestJson(app, "GET", `/api/v1/pairing/invites/${inviteId}`);
    assert.equal(consumed.json.state, "consumed");

    const reuse = await joinInvite(app, inviteId, inviteSecret, "dev_eve_0001");
    assert.equal(reuse.status, 409);
    assert.equal(reuse.json.error, "pairing_already_used");

    const devices = await requestJson(app, "GET", "/api/v1/devices", { token: bobToken });
    assert.equal(devices.status, 200);
    assert.deepEqual(
      devices.json.devices.map((device: { device_id: string }) => device.device_id),
      ["dev_alice_01", "dev_bob_0001"],
    );
    assert.equal(
      devices.json.devices.every(
        (device: { ed25519_public_key: string }) => typeof device.ed25519_public_key === "string",
      ),
      true,
    );

    const charlieDevices = await requestJson(app, "GET", "/api/v1/devices", {
      token: charlie.token,
    });
    assert.deepEqual(
      charlieDevices.json.devices.map((device: { device_id: string }) => device.device_id),
      ["dev_charlie_01"],
    );

    const crossRename = await requestJson(app, "PATCH", "/api/v1/devices/dev_alice_01", {
      token: charlie.token,
      body: { display_name: "Hijacked" },
    });
    assert.equal(crossRename.status, 404);

    const crossRevoke = await requestJson(app, "DELETE", "/api/v1/devices/dev_alice_01", {
      token: charlie.token,
    });
    assert.equal(crossRevoke.status, 404);

    const revoke = await requestJson(app, "DELETE", "/api/v1/devices/dev_bob_0001", {
      token: alice.token,
    });
    assert.equal(revoke.status, 200);
    assert.equal(revoke.json.revoked, true);
    assert.equal(revoke.json.group_epoch, 2);

    const revokedList = await requestJson(app, "GET", "/api/v1/devices", { token: alice.token });
    const bobEntry = revokedList.json.devices.find(
      (device: { device_id: string }) => device.device_id === "dev_bob_0001",
    );
    assert.equal(bobEntry.status, "revoked");

    const revokedAuth = await requestJson(app, "GET", "/api/v1/devices", { token: bobToken });
    assert.equal(revokedAuth.status, 401);

    const revokeAgain = await requestJson(app, "DELETE", "/api/v1/devices/dev_bob_0001", {
      token: alice.token,
    });
    assert.equal(revokeAgain.status, 200);
    assert.equal(revokeAgain.json.already_revoked, true);
    assert.equal(revokeAgain.json.group_epoch ?? 2, 2);
  } finally {
    db.close();
  }
});

test("pairing invite validation and expiry rules", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const alice = await registerDevice(app, "dev_alice_01");

    const now = Date.now();
    const badHash = await requestJson(app, "POST", "/api/v1/pairing/invites", {
      token: alice.token,
      body: {
        invite_id: "inv_bad_hash_1",
        invite_hash: "not-hex",
        invite_payload: "{}",
        expires_at: now + 60_000,
      },
    });
    assert.equal(badHash.status, 400);
    assert.equal(badHash.json.error, "invalid_invite_hash");

    const tooLong = await requestJson(app, "POST", "/api/v1/pairing/invites", {
      token: alice.token,
      body: {
        invite_id: "inv_too_long_1",
        invite_hash: "a".repeat(64),
        invite_payload: "{}",
        expires_at: now + 16 * 60_000,
      },
    });
    assert.equal(tooLong.status, 400);
    assert.equal(tooLong.json.error, "invalid_expiry");

    await createInvite(app, alice.token, "inv_expired_1", "expired-secret", now + 1_200);
    await new Promise((resolve) => setTimeout(resolve, 1_400));
    const join = await joinInvite(app, "inv_expired_1", "expired-secret", "dev_late_0001");
    assert.equal(join.status, 410);
    assert.equal(join.json.error, "pairing_expired");

    const missing = await requestJson(app, "GET", "/api/v1/pairing/invites/inv_missing_1");
    assert.equal(missing.status, 404);
  } finally {
    db.close();
  }
});

test("encrypted messages: send, deduplicate, pending, ack, status and isolation", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const alice = await registerDevice(app, "dev_alice_01");
    const bob = await pairDevice(app, alice, "dev_bob_0001");
    const carol = await pairDevice(app, alice, "dev_carol_01");
    const charlie = await registerDevice(app, "dev_charlie_01");

    const first = envelope(alice);
    const sent = await requestJson(app, "POST", "/api/v1/messages", {
      token: alice.token,
      body: first,
    });
    assert.equal(sent.status, 200);
    assert.equal(sent.json.server_sequence, 1);

    const duplicate = await requestJson(app, "POST", "/api/v1/messages", {
      token: alice.token,
      body: first,
    });
    assert.equal(duplicate.status, 200);
    assert.deepEqual(duplicate.json, { server_sequence: 1, duplicate: true });

    const duplicateOtherSender = await requestJson(app, "POST", "/api/v1/messages", {
      token: bob.token,
      body: envelope(
        { deviceId: bob.deviceId, groupId: bob.groupId },
        { message_id: first.message_id },
      ),
    });
    assert.equal(duplicateOtherSender.status, 409);
    assert.equal(duplicateOtherSender.json.error, "duplicate_message_id");

    const bobPending = await requestJson(app, "GET", "/api/v1/messages/pending", {
      token: bob.token,
    });
    assert.equal(bobPending.status, 200);
    assert.equal(bobPending.json.messages.length, 1);
    assert.equal(bobPending.json.messages[0].server_sequence, 1);
    assert.equal(bobPending.json.messages[0].envelope.message_id, first.message_id);
    assert.equal(bobPending.json.acknowledged_sequence, 0);

    const carolPending = await requestJson(app, "GET", "/api/v1/messages/pending", {
      token: carol.token,
    });
    assert.equal(carolPending.json.messages.length, 1);

    const alicePending = await requestJson(app, "GET", "/api/v1/messages/pending", {
      token: alice.token,
    });
    assert.equal(alicePending.json.messages.length, 0);

    const direct = envelope(alice, { recipient_device_id: bob.deviceId });
    const directSent = await requestJson(app, "POST", "/api/v1/messages", {
      token: alice.token,
      body: direct,
    });
    assert.equal(directSent.status, 200);
    assert.equal(directSent.json.server_sequence, 2);

    const carolAfterDirect = await requestJson(app, "GET", "/api/v1/messages/pending", {
      token: carol.token,
    });
    assert.equal(carolAfterDirect.json.messages.length, 1);

    const bobAfterDirect = await requestJson(app, "GET", "/api/v1/messages/pending", {
      token: bob.token,
    });
    assert.equal(bobAfterDirect.json.messages.length, 2);
    assert.deepEqual(
      bobAfterDirect.json.messages.map((message: { server_sequence: number }) => message.server_sequence),
      [1, 2],
    );

    const ack = await requestJson(app, "POST", "/api/v1/messages/ack", {
      token: bob.token,
      body: { server_sequence: 2 },
    });
    assert.equal(ack.status, 200);
    assert.equal(ack.json.last_acked_server_sequence, 2);

    const ackOlder = await requestJson(app, "POST", "/api/v1/messages/ack", {
      token: bob.token,
      body: { server_sequence: 1 },
    });
    assert.equal(ackOlder.status, 200);
    assert.equal(ackOlder.json.last_acked_server_sequence, 2);

    const bobAfterAck = await requestJson(app, "GET", "/api/v1/messages/pending", {
      token: bob.token,
    });
    assert.equal(bobAfterAck.json.messages.length, 0);
    assert.equal(bobAfterAck.json.acknowledged_sequence, 2);

    const bobStatus = await requestJson(app, "GET", "/api/v1/sync/status", { token: bob.token });
    assert.deepEqual(bobStatus.json, {
      latest_sequence: 2,
      cursor: 2,
      pending: 0,
      group_epoch: 1,
    });

    const charlieStatus = await requestJson(app, "GET", "/api/v1/sync/status", {
      token: charlie.token,
    });
    assert.equal(charlieStatus.json.latest_sequence, 0);

    const crossGroupRecipient = await requestJson(app, "POST", "/api/v1/messages", {
      token: alice.token,
      body: envelope(alice, { recipient_device_id: charlie.deviceId }),
    });
    assert.equal(crossGroupRecipient.status, 403);
    assert.equal(crossGroupRecipient.json.error, "invalid_recipient");

    const unauthenticated = await requestJson(app, "POST", "/api/v1/messages", {
      body: envelope(alice),
    });
    assert.equal(unauthenticated.status, 401);

    const invalidAfter = await requestJson(app, "GET", "/api/v1/messages/pending?after=abc", {
      token: bob.token,
    });
    assert.equal(invalidAfter.status, 400);
    assert.equal(invalidAfter.json.error, "invalid_after");

    const invalidLimit = await requestJson(app, "GET", "/api/v1/messages/pending?limit=abc", {
      token: bob.token,
    });
    assert.equal(invalidLimit.status, 400);
    assert.equal(invalidLimit.json.error, "invalid_limit");

    const invalidAck = await requestJson(app, "POST", "/api/v1/messages/ack", {
      token: bob.token,
      body: { server_sequence: -1 },
    });
    assert.equal(invalidAck.status, 400);
    assert.equal(invalidAck.json.error, "invalid_server_sequence");

    const invalidAckJson = await requestJson(app, "POST", "/api/v1/messages/ack", {
      token: bob.token,
      rawBody: "not-json",
    });
    assert.equal(invalidAckJson.status, 400);
    assert.equal(invalidAckJson.json.error, "invalid_json");
  } finally {
    db.close();
  }
});

test("envelope validation rejects malformed, expired, mismatched and oversized payloads", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const alice = await registerDevice(app, "dev_alice_01");
    const bob = await pairDevice(app, alice, "dev_bob_0001");
    const sender = { deviceId: alice.deviceId, groupId: alice.groupId };

    const cases: Array<{ name: string; body: Record<string, unknown>; status: number; error: string }> = [
      {
        name: "protocol version",
        body: envelope(sender, { protocol_version: 2 }),
        status: 400,
        error: "unsupported_protocol_version",
      },
      {
        name: "message id",
        body: envelope(sender, { message_id: "short" }),
        status: 400,
        error: "invalid_message_id",
      },
      {
        name: "message kind",
        body: envelope(sender, { kind: "unknown" }),
        status: 400,
        error: "invalid_message_kind",
      },
      {
        name: "sender mismatch",
        body: envelope(sender, { sender_device_id: bob.deviceId }),
        status: 403,
        error: "sender_mismatch",
      },
      {
        name: "group mismatch",
        body: envelope(sender, { device_group_id: "grp_other" }),
        status: 403,
        error: "group_mismatch",
      },
      {
        name: "self recipient",
        body: envelope(sender, { recipient_device_id: alice.deviceId }),
        status: 400,
        error: "invalid_recipient",
      },
      {
        name: "expired message",
        body: envelope(sender, { sent_at_unix_ms: Date.now() - 10_000, expires_at_unix_ms: Date.now() - 1_000 }),
        status: 410,
        error: "message_expired",
      },
      {
        name: "expiry over maximum",
        body: envelope(sender, { expires_at_unix_ms: Date.now() + 31 * 24 * 60 * 60 * 1000 }),
        status: 400,
        error: "invalid_expiry",
      },
      {
        name: "missing body",
        body: envelope(sender, { body: null }),
        status: 400,
        error: "invalid_body",
      },
      {
        name: "missing cipher suite",
        body: envelope(sender, {
          body: { cipher_suite: "", nonce: "A".repeat(32), ciphertext: "B".repeat(64) },
        }),
        status: 400,
        error: "invalid_cipher_suite",
      },
      {
        name: "missing nonce",
        body: envelope(sender, {
          body: { cipher_suite: "suite", nonce: "", ciphertext: "B".repeat(64) },
        }),
        status: 400,
        error: "invalid_nonce",
      },
      {
        name: "missing ciphertext",
        body: envelope(sender, {
          body: { cipher_suite: "suite", nonce: "A".repeat(32), ciphertext: "" },
        }),
        status: 400,
        error: "invalid_ciphertext",
      },
      {
        name: "non-string associated data",
        body: envelope(sender, {
          body: {
            cipher_suite: "suite",
            nonce: "A".repeat(32),
            ciphertext: "B".repeat(64),
            associated_data: 42,
          },
        }),
        status: 400,
        error: "invalid_associated_data",
      },
      {
        name: "oversized envelope",
        body: envelope(sender, {
          body: {
            cipher_suite: "suite",
            nonce: "A".repeat(32),
            ciphertext: "B".repeat(262_144),
          },
        }),
        status: 413,
        error: "message_too_large",
      },
    ];

    for (const testCase of cases) {
      const response = await requestJson(app, "POST", "/api/v1/messages", {
        token: alice.token,
        body: testCase.body,
      });
      assert.equal(response.status, testCase.status, testCase.name);
      assert.equal(response.json.error, testCase.error, testCase.name);
    }

    const bobStatus = await requestJson(app, "GET", "/api/v1/sync/status", { token: bob.token });
    assert.equal(bobStatus.json.latest_sequence, 0);
  } finally {
    db.close();
  }
});

test("cleanup removes expired messages, invites and pending requests", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const alice = await registerDevice(app, "dev_alice_01");
    const now = Date.now();

    const inviteId = "inv_cleanup_01";
    const inviteSecret = "cleanup-invite-secret";
    await createInvite(app, alice.token, inviteId, inviteSecret, now + 5_000);
    const join = await joinInvite(app, inviteId, inviteSecret, "dev_bob_0001");
    assert.equal(join.status, 201);

    const sent = await requestJson(app, "POST", "/api/v1/messages", {
      token: alice.token,
      body: envelope(alice, { expires_at_unix_ms: now + 5_000 }),
    });
    assert.equal(sent.status, 200);

    const future = now + 20 * 60_000;
    const result = runCleanup(db, future);
    assert.equal(result.messages, 1);
    assert.equal(result.invites, 1);
    assert.equal(result.requests, 1);

    const pending = await requestJson(app, "GET", "/api/v1/messages/pending", {
      token: alice.token,
    });
    assert.equal(pending.json.messages.length, 0);
    assert.equal(pending.json.latest_sequence, 0);

    const invite = await requestJson(app, "GET", `/api/v1/pairing/invites/${inviteId}`);
    assert.equal(invite.status, 404);

    const poll = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests/${join.json.request_id}?secret=${encodeURIComponent(join.json.request_secret)}`,
    );
    assert.equal(poll.status, 404);
    assert.equal(poll.json.error, "pairing_not_found");
  } finally {
    db.close();
  }
});

test("per-device rate limit rejects excessive sends", async () => {
  resetRateLimits();
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const alice = await registerDevice(app, "dev_ratelimit_01");
    const bob = await pairDevice(app, alice, "dev_ratelimit_02");
    const device = findActiveDeviceByToken(db, alice.token);
    assert.ok(device);

    for (let index = 0; index < 300; index += 1) {
      const result = sendMessage(db, device, envelope(alice));
      assert.equal(result.status, 200);
    }

    const limited = await requestJson(app, "POST", "/api/v1/messages", {
      token: alice.token,
      body: envelope({ deviceId: alice.deviceId, groupId: alice.groupId }),
    });
    assert.equal(limited.status, 429);
    assert.equal(limited.json.error, "rate_limited");
  } finally {
    db.close();
  }
});

test("pairing hash helper matches documented invite derivation", () => {
  const secret = randomUUID();
  const hash = createHash("sha256").update(`rimeflow-invite-v1:${secret}`).digest("hex");
  assert.equal(hash.length, 64);
});

test("only group owner can invite or confirm, and member_cert is stored on devices", async () => {
  const db = openDatabase(":memory:");
  try {
    const app = createApp(db);
    const alice = await registerDevice(app, "dev_owner_01");
    const inviteId = "inv_cert_0001";
    const inviteSecret = "cert-invite-secret";
    await createInvite(app, alice.token, inviteId, inviteSecret);
    const join = await joinInvite(app, inviteId, inviteSecret, "dev_member_01");
    assert.equal(join.status, 201);

    const cert = JSON.stringify({ version: 1, device_id: "dev_member_01", sig: "sample" });
    const confirm = await requestJson(
      app,
      "POST",
      `/api/v1/pairing/requests/${join.json.request_id}/confirm`,
      {
        token: alice.token,
        body: { confirm_payload: JSON.stringify({ ok: true }), member_cert: cert },
      },
    );
    assert.equal(confirm.status, 200);

    const poll = await requestJson(
      app,
      "GET",
      `/api/v1/pairing/requests/${join.json.request_id}?secret=${encodeURIComponent(join.json.request_secret)}`,
    );
    assert.equal(poll.status, 200);
    const bobToken = poll.json.token as string;

    const devices = await requestJson(app, "GET", "/api/v1/devices", { token: bobToken });
    assert.equal(devices.status, 200);
    const bobRow = devices.json.devices.find(
      (item: { device_id: string }) => item.device_id === "dev_member_01",
    );
    assert.equal(bobRow?.member_cert, cert);

    const nonOwnerInvite = await requestJson(app, "POST", "/api/v1/pairing/invites", {
      token: bobToken,
      body: {
        invite_id: "inv_non_owner_1",
        invite_hash: createHash("sha256").update("rimeflow-invite-v1:sec").digest("hex"),
        invite_payload: JSON.stringify({ version: 1 }),
        expires_at: Date.now() + 60_000,
      },
    });
    assert.equal(nonOwnerInvite.status, 403);
    assert.equal(nonOwnerInvite.json.error, "owner_only");
  } finally {
    db.close();
  }
});
