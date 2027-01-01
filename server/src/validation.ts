import type { DeviceRow } from "./db.js";

export const MAX_ENVELOPE_BYTES = 256 * 1024;
export const MAX_CLIPBOARD_TEXT_BYTES = 64 * 1024;
export const DEFAULT_MESSAGE_TTL_MS = 7 * 24 * 60 * 60 * 1000;
export const MAX_MESSAGE_TTL_MS = 30 * 24 * 60 * 60 * 1000;
export const MAX_INVITE_TTL_MS = 15 * 60 * 1000;
export const MAX_PAIRING_REQUEST_TTL_MS = 10 * 60 * 1000;

export const ALLOWED_MESSAGE_KINDS = new Set([
  "pairing_invite",
  "pairing_accept",
  "pairing_confirm",
  "clipboard",
  "dictionary_revision",
  "ack",
  "keepalive",
  "direct_signal",
  "direct_endpoint",
  "group_roster",
]);

const ID_PATTERN = /^[A-Za-z0-9_:-]{8,128}$/;

export interface EncryptedBodyWire {
  cipher_suite: string;
  nonce: string;
  ciphertext: string;
  associated_data?: string | null;
}

export interface EnvelopeWire {
  protocol_version: number;
  message_id: string;
  kind: string;
  sender_device_id: string;
  recipient_device_id?: string | null;
  device_group_id?: string | null;
  sent_at_unix_ms: number;
  expires_at_unix_ms?: number | null;
  body: EncryptedBodyWire;
}

export type EnvelopeValidation =
  | { ok: true; envelope: EnvelopeWire; expiresAt: number }
  | { ok: false; status: 400 | 403 | 410 | 413; code: string };

export function isSafeId(value: unknown): value is string {
  return typeof value === "string" && ID_PATTERN.test(value);
}

export function isNonEmptyString(value: unknown, maxLength: number): value is string {
  return typeof value === "string" && value.length > 0 && value.length <= maxLength;
}

export function validateEnvelope(
  raw: unknown,
  device: DeviceRow,
  now: number,
): EnvelopeValidation {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    return { ok: false, status: 400, code: "invalid_envelope" };
  }
  const envelope = raw as Partial<EnvelopeWire>;

  if (envelope.protocol_version !== 1) {
    return { ok: false, status: 400, code: "unsupported_protocol_version" };
  }
  if (!isSafeId(envelope.message_id)) {
    return { ok: false, status: 400, code: "invalid_message_id" };
  }
  if (typeof envelope.kind !== "string" || !ALLOWED_MESSAGE_KINDS.has(envelope.kind)) {
    return { ok: false, status: 400, code: "invalid_message_kind" };
  }
  if (envelope.sender_device_id !== device.device_id) {
    return { ok: false, status: 403, code: "sender_mismatch" };
  }
  if (envelope.device_group_id !== device.group_id) {
    return { ok: false, status: 403, code: "group_mismatch" };
  }
  const recipient = envelope.recipient_device_id ?? null;
  if (recipient !== null && !isSafeId(recipient)) {
    return { ok: false, status: 400, code: "invalid_recipient" };
  }
  if (recipient === device.device_id) {
    return { ok: false, status: 400, code: "invalid_recipient" };
  }
  if (typeof envelope.sent_at_unix_ms !== "number" || !Number.isFinite(envelope.sent_at_unix_ms)) {
    return { ok: false, status: 400, code: "invalid_sent_at" };
  }

  const expiresAt = envelope.expires_at_unix_ms ?? now + DEFAULT_MESSAGE_TTL_MS;
  if (typeof expiresAt !== "number" || !Number.isFinite(expiresAt)) {
    return { ok: false, status: 400, code: "invalid_expiry" };
  }
  if (expiresAt <= now) {
    return { ok: false, status: 410, code: "message_expired" };
  }
  if (expiresAt > now + MAX_MESSAGE_TTL_MS) {
    return { ok: false, status: 400, code: "invalid_expiry" };
  }

  const body = envelope.body;
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    return { ok: false, status: 400, code: "invalid_body" };
  }
  if (!isNonEmptyString(body.cipher_suite, 64)) {
    return { ok: false, status: 400, code: "invalid_cipher_suite" };
  }
  if (!isNonEmptyString(body.nonce, 512)) {
    return { ok: false, status: 400, code: "invalid_nonce" };
  }
  if (!isNonEmptyString(body.ciphertext, MAX_ENVELOPE_BYTES)) {
    return { ok: false, status: 400, code: "invalid_ciphertext" };
  }
  if (
    body.associated_data !== undefined &&
    body.associated_data !== null &&
    typeof body.associated_data !== "string"
  ) {
    return { ok: false, status: 400, code: "invalid_associated_data" };
  }

  const serialized = JSON.stringify(raw);
  if (Buffer.byteLength(serialized, "utf8") > MAX_ENVELOPE_BYTES) {
    return { ok: false, status: 413, code: "message_too_large" };
  }

  return { ok: true, envelope: envelope as EnvelopeWire, expiresAt };
}
