export const SERVER_CAPABILITIES = [
  "direct.signal.v1",
  "direct.endpoint.v1",
  "group_roster.v1",
] as const;

export const MAX_CLIENT_CAPABILITIES = 32;

const CAPABILITY_PATTERN = /^[a-z0-9][a-z0-9._-]{0,63}$/;

export function parseClientCapabilities(
  value: unknown,
): { ok: true; capabilities: string[] } | { ok: false } {
  if (value === undefined) {
    return { ok: true, capabilities: [] };
  }
  if (!Array.isArray(value) || value.length > MAX_CLIENT_CAPABILITIES) {
    return { ok: false };
  }
  const capabilities: string[] = [];
  for (const item of value) {
    if (typeof item !== "string" || !CAPABILITY_PATTERN.test(item)) {
      return { ok: false };
    }
    if (!capabilities.includes(item)) {
      capabilities.push(item);
    }
  }
  return { ok: true, capabilities };
}
