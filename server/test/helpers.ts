import { randomUUID } from "node:crypto";

import type { Hono } from "hono";

import type { AppEnv } from "../src/auth.js";

export const PUBLIC_KEY_ED = "A".repeat(43);
export const PUBLIC_KEY_X = "B".repeat(43);

export interface RegisteredDevice {
  deviceId: string;
  token: string;
  groupId: string;
}

export async function requestJson(
  app: Hono<AppEnv>,
  method: string,
  path: string,
  options: { token?: string; body?: unknown; rawBody?: string } = {},
): Promise<{ status: number; json: any }> {
  const headers: Record<string, string> = {};
  if (options.token) {
    headers.authorization = `Bearer ${options.token}`;
  }
  if (options.body !== undefined || options.rawBody !== undefined) {
    headers["content-type"] = "application/json";
  }
  const response = await app.request(path, {
    method,
    headers,
    body: options.rawBody ?? (options.body === undefined ? undefined : JSON.stringify(options.body)),
  });
  let json: any = null;
  try {
    json = await response.json();
  } catch {
    json = null;
  }
  return { status: response.status, json };
}

export function devicePayload(
  deviceId: string,
  overrides: Record<string, unknown> = {},
): Record<string, unknown> {
  return {
    device_id: deviceId,
    display_name: `Device ${deviceId}`,
    platform: "macos",
    ed25519_public_key: PUBLIC_KEY_ED,
    x25519_public_key: PUBLIC_KEY_X,
    ...overrides,
  };
}

export async function registerDevice(
  app: Hono<AppEnv>,
  deviceId: string,
  overrides: Record<string, unknown> = {},
): Promise<RegisteredDevice> {
  const response = await requestJson(app, "POST", "/api/v1/devices/register", {
    body: devicePayload(deviceId, overrides),
  });
  if (response.status !== 201) {
    throw new Error(`registerDevice failed: ${response.status} ${JSON.stringify(response.json)}`);
  }
  return {
    deviceId,
    token: response.json.token as string,
    groupId: response.json.group_id as string,
  };
}

export async function createInvite(
  app: Hono<AppEnv>,
  inviterToken: string,
  inviteId: string,
  inviteSecret: string,
  expiresAt: number = Date.now() + 60_000,
): Promise<void> {
  const { createHash } = await import("node:crypto");
  const inviteHash = createHash("sha256")
    .update(`rimeflow-invite-v1:${inviteSecret}`)
    .digest("hex");
  const response = await requestJson(app, "POST", "/api/v1/pairing/invites", {
    token: inviterToken,
    body: {
      invite_id: inviteId,
      invite_hash: inviteHash,
      invite_payload: JSON.stringify({ invite_id: inviteId, version: 1 }),
      expires_at: expiresAt,
    },
  });
  if (response.status !== 201) {
    throw new Error(`createInvite failed: ${response.status} ${JSON.stringify(response.json)}`);
  }
}

export async function joinInvite(
  app: Hono<AppEnv>,
  inviteId: string,
  inviteSecret: string,
  deviceId: string,
  overrides: Record<string, unknown> = {},
): Promise<{ status: number; json: any }> {
  return requestJson(app, "POST", `/api/v1/pairing/invites/${inviteId}/join`, {
    body: {
      ...devicePayload(deviceId, overrides),
      invite_secret: inviteSecret,
      join_payload: JSON.stringify({ device_id: deviceId, version: 1 }),
    },
  });
}

export interface PairedDevice {
  deviceId: string;
  token: string;
  groupId: string;
  inviteId?: string;
  requestId?: string;
}

export async function pairDevice(
  app: Hono<AppEnv>,
  inviter: RegisteredDevice,
  newDeviceId: string,
  options: { inviteId?: string; inviteSecret?: string; expiresAt?: number; displayName?: string } = {},
): Promise<PairedDevice> {
  const inviteId = options.inviteId ?? `inv_${randomUUID().replaceAll("-", "")}`;
  const inviteSecret = options.inviteSecret ?? randomUUID();
  if (!options.inviteId) {
    await createInvite(app, inviter.token, inviteId, inviteSecret, options.expiresAt);
  }

  const join = await joinInvite(app, inviteId, inviteSecret, newDeviceId, {
    display_name: options.displayName ?? `Device ${newDeviceId}`,
  });
  if (join.status !== 201) {
    throw new Error(`joinInvite failed: ${join.status} ${JSON.stringify(join.json)}`);
  }
  const requestId = join.json.request_id as string;
  const requestSecret = join.json.request_secret as string;

  const confirm = await requestJson(
    app,
    "POST",
    `/api/v1/pairing/requests/${requestId}/confirm`,
    {
      token: inviter.token,
      body: { confirm_payload: JSON.stringify({ request_id: requestId, version: 1 }) },
    },
  );
  if (confirm.status !== 200) {
    throw new Error(`confirm failed: ${confirm.status} ${JSON.stringify(confirm.json)}`);
  }

  const poll = await requestJson(
    app,
    "GET",
    `/api/v1/pairing/requests/${requestId}?secret=${encodeURIComponent(requestSecret)}`,
  );
  if (poll.status !== 200 || poll.json.status !== "confirmed" || typeof poll.json.token !== "string") {
    throw new Error(`poll failed: ${poll.status} ${JSON.stringify(poll.json)}`);
  }

  return {
    deviceId: newDeviceId,
    token: poll.json.token as string,
    groupId: poll.json.group_id as string,
    inviteId,
    requestId,
  };
}

export function envelope(
  sender: { deviceId: string; groupId: string },
  overrides: Record<string, unknown> = {},
): Record<string, unknown> {
  const now = Date.now();
  return {
    protocol_version: 1,
    message_id: `msg_${randomUUID()}`,
    kind: "clipboard",
    sender_device_id: sender.deviceId,
    recipient_device_id: null,
    device_group_id: sender.groupId,
    sent_at_unix_ms: now,
    expires_at_unix_ms: now + 60_000,
    body: {
      cipher_suite: "xchacha20poly1305-x25519-sha256-v1",
      nonce: "A".repeat(32),
      ciphertext: "B".repeat(64),
      associated_data: null,
    },
    ...overrides,
  };
}
