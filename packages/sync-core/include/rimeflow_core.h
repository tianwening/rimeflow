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

/*
 * Stateful sync transport client handle (additive to ABI v1).
 * Native hosts execute the returned HTTP requests and WebSocket frames using
 * URLSession (macOS) or WinHTTP (Windows). Do not log exported state JSON,
 * Authorization headers, or clipboard plaintext.
 */
typedef struct RimeFlowClient RimeFlowClient;

RimeFlowClient *rimeflow_client_new(const char *state_json);
void rimeflow_client_free(RimeFlowClient *client);

char *rimeflow_client_export_state(const RimeFlowClient *client);
char *rimeflow_client_status(const RimeFlowClient *client);
char *rimeflow_client_set_options(
    RimeFlowClient *client,
    int32_t sync_clipboard,
    int32_t auto_write);

char *rimeflow_client_start(RimeFlowClient *client);
char *rimeflow_client_stop(RimeFlowClient *client);
char *rimeflow_client_ws_disconnected(RimeFlowClient *client);
char *rimeflow_client_handle_ws_frame(
    RimeFlowClient *client,
    const char *frame_json,
    int64_t now_unix_ms);
char *rimeflow_client_ws_ack_frame(const RimeFlowClient *client, uint64_t server_sequence);
char *rimeflow_client_ws_pending_frame(
    const RimeFlowClient *client,
    uint64_t after,
    uint32_t limit);
char *rimeflow_client_ws_ping_frame(const RimeFlowClient *client);

char *rimeflow_client_handle_http_error(
    RimeFlowClient *client,
    uint16_t status,
    const char *error_code);
char *rimeflow_client_record_remote_write(
    RimeFlowClient *client,
    const char *text,
    int64_t now_unix_ms);
char *rimeflow_client_prepare_clipboard_send(
    RimeFlowClient *client,
    const char *text,
    int64_t now_unix_ms,
    const char *source_app);
char *rimeflow_client_queue_clipboard_send(
    RimeFlowClient *client,
    const char *text,
    int64_t now_unix_ms,
    const char *source_app);
char *rimeflow_client_prepare_outbox_flush(const RimeFlowClient *client);
char *rimeflow_client_apply_outbox_response(
    RimeFlowClient *client,
    const char *message_id,
    uint16_t status,
    const char *body);

char *rimeflow_client_prepare_register(
    RimeFlowClient *client,
    const char *server_url,
    const char *display_name,
    const char *platform);
char *rimeflow_client_apply_register(
    RimeFlowClient *client,
    const char *identity_json,
    uint16_t status,
    const char *body);

/* Serverless local pairing: owner creates a group locally, exchanges three
 * opaque rimeflow://lan-pair*. QR/text payloads out of band, and reuses the
 * existing invite/join/confirm signatures plus GroupRoster. */
char *rimeflow_client_init_local_owner(
    RimeFlowClient *client,
    const char *identity_json,
    int64_t now_unix_ms);
char *rimeflow_client_create_lan_invite(
    RimeFlowClient *client,
    int64_t now_unix_ms,
    int64_t ttl_ms);
char *rimeflow_client_accept_lan_invite(
    RimeFlowClient *client,
    const char *identity_json,
    const char *invite_uri,
    int64_t now_unix_ms);
char *rimeflow_client_inspect_lan_join(
    const RimeFlowClient *client,
    const char *join_uri);
char *rimeflow_client_confirm_lan_join(
    RimeFlowClient *client,
    const char *join_uri,
    int64_t now_unix_ms);
char *rimeflow_client_finish_lan_join(
    RimeFlowClient *client,
    const char *confirm_uri,
    int64_t now_unix_ms);

char *rimeflow_client_prepare_create_invite(
    const RimeFlowClient *client,
    int64_t now_unix_ms,
    int64_t ttl_ms);
char *rimeflow_client_prepare_get_invite(
    const RimeFlowClient *client,
    const char *invite_id);
char *rimeflow_client_prepare_join_invite(
    RimeFlowClient *client,
    const char *server_url,
    const char *identity_json,
    const char *invite_id,
    const char *invite_secret,
    const char *invite_payload,
    int64_t now_unix_ms);
char *rimeflow_client_apply_join(
    const RimeFlowClient *client,
    const char *invite_id,
    const char *invite_payload,
    uint16_t status,
    const char *body);
char *rimeflow_client_prepare_poll_join_status(
    const RimeFlowClient *client,
    const char *attempt_json);
char *rimeflow_client_apply_join_status(
    RimeFlowClient *client,
    const char *attempt_json,
    uint16_t status,
    const char *body);
char *rimeflow_client_prepare_list_pairing_requests(
    const RimeFlowClient *client,
    const char *invite_id);
char *rimeflow_client_parse_pairing_requests(
    RimeFlowClient *client,
    uint16_t status,
    const char *body);
char *rimeflow_client_prepare_confirm_request(
    const RimeFlowClient *client,
    const char *invite_id,
    const char *request_id,
    const char *join_payload,
    int64_t now_unix_ms);

char *rimeflow_client_prepare_list_devices(const RimeFlowClient *client);
char *rimeflow_client_apply_devices(
    RimeFlowClient *client,
    uint16_t status,
    const char *body);
char *rimeflow_client_prepare_revoke_device(
    const RimeFlowClient *client,
    const char *target_device_id);
char *rimeflow_client_apply_revoke(
    RimeFlowClient *client,
    const char *target_device_id,
    uint16_t status,
    const char *body);

char *rimeflow_client_prepare_pending(const RimeFlowClient *client, uint32_t limit);
char *rimeflow_client_process_pending(
    RimeFlowClient *client,
    uint16_t status,
    const char *body,
    int64_t now_unix_ms);
char *rimeflow_client_prepare_ack(const RimeFlowClient *client, uint64_t server_sequence);
char *rimeflow_client_apply_ack(
    RimeFlowClient *client,
    uint16_t status,
    const char *body);
char *rimeflow_client_prepare_sync_status(const RimeFlowClient *client);
char *rimeflow_client_apply_sync_status(
    RimeFlowClient *client,
    uint16_t status,
    const char *body);

/*
 * Direct LAN synchronization (additive to ABI v1).
 * The Rust core owns the listening socket, pinned TLS 1.3 sessions, UDP LAN
 * discovery and per-session read/write threads. Hosts must run FFI calls on a
 * background worker and never on the input/TSI/IME thread. Events returned by
 * rimeflow_client_direct_poll_events are JSON objects:
 *   {"type":"clipboard","item":{...incoming clipboard...}}
 *   {"type":"peer_connected"|"peer_disconnected","device_id":"..."}
 *   {"type":"receipt","device_id":"...","message_ids":[...]}
 *   {"type":"roster_updated"}
 *   {"type":"direct_error","code":"..."}
 * Clipboard plaintext appears only inside the clipboard event and must not be
 * logged. The caller owns persistence of exported client state after events.
 */
char *rimeflow_client_issue_group_roster(
    RimeFlowClient *client,
    int64_t now_unix_ms);
char *rimeflow_client_apply_group_roster(
    RimeFlowClient *client,
    const char *roster_json);
char *rimeflow_client_prepare_group_roster_send(
    RimeFlowClient *client,
    const char *roster_json,
    int64_t now_unix_ms);
char *rimeflow_client_direct_start(
    RimeFlowClient *client,
    int32_t tcp_port,
    int32_t discovery_port);
char *rimeflow_client_direct_stop(RimeFlowClient *client);
char *rimeflow_client_direct_status(const RimeFlowClient *client);
char *rimeflow_client_direct_poll_events(
    const RimeFlowClient *client,
    uint32_t max_events);
char *rimeflow_client_direct_connect(
    const RimeFlowClient *client,
    const char *device_id,
    const char *host,
    int32_t port);
char *rimeflow_client_direct_dispatch_clipboard(
    RimeFlowClient *client,
    const char *text,
    int64_t now_unix_ms,
    const char *source_app);

#ifdef __cplusplus
}
#endif

#endif
