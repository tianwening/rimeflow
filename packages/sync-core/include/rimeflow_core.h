#ifndef RIMEFLOW_CORE_H_
#define RIMEFLOW_CORE_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint32_t rimeflow_core_abi_version(void);
const char *rimeflow_core_version(void);
uint32_t rimeflow_core_echo_version(char *out, size_t out_len);

/*
 * High-level JSON FFI (protocol v1). Every function below returns a
 * heap-allocated NUL-terminated UTF-8 JSON object of the form
 *   {"ok":true, ...} or {"ok":false,"error":"<code>"}.
 * The caller must release returned strings with rimeflow_core_free_string().
 * Secrets stay inside the returned identity JSON; do not log them.
 */
void rimeflow_core_free_string(char *ptr);

char *rimeflow_core_generate_identity(const char *display_name, const char *platform);
char *rimeflow_core_create_invite(const char *identity_json, int64_t now_unix_ms, int64_t ttl_ms);
char *rimeflow_core_accept_invite(
    const char *identity_json,
    const char *invite_id,
    const char *invite_payload,
    int64_t now_unix_ms);
char *rimeflow_core_confirm_invite(
    const char *identity_json,
    const char *invite_id,
    const char *group_id,
    const char *join_payload,
    int64_t now_unix_ms);
char *rimeflow_core_verify_confirm(
    const char *invite_payload,
    const char *joiner_device_id,
    const char *confirm_payload);
char *rimeflow_core_seal_envelope(
    const char *identity_json,
    const char *peer_json,
    const char *group_id,
    const char *kind,
    const uint8_t *plaintext,
    size_t plaintext_len,
    int64_t now_unix_ms,
    int64_t ttl_ms);
char *rimeflow_core_open_envelope(
    const char *identity_json,
    const char *sender_json,
    const char *envelope_json);

#ifdef __cplusplus
}
#endif

#endif
