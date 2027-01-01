use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use rimeflow_protocol::{Envelope, MessageKind, Platform};
use serde_json::{json, Value};

use crate::client::{ClientError, ClientState, HttpResponse, JoinAttempt, SyncClient};
use crate::crypto::{self, CryptoError, IdentityKeys, PeerPublic, SealParams};
use crate::direct::{GroupRoster, RosterApply};
use crate::direct_node::{DirectRuntime, DEFAULT_DIRECT_TCP_PORT};

static CORE_VERSION: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

/// Opaque handle wrapping a stateful [`SyncClient`] behind a mutex for safe C/Swift/C++ use.
pub struct RimeFlowClient {
    inner: Arc<Mutex<SyncClient>>,
    direct: Mutex<Option<DirectRuntime>>,
}

#[no_mangle]
pub extern "C" fn rimeflow_core_abi_version() -> u32 {
    1
}

#[no_mangle]
pub extern "C" fn rimeflow_core_version() -> *const c_char {
    CORE_VERSION.as_ptr().cast::<c_char>()
}

#[no_mangle]
pub extern "C" fn rimeflow_core_echo_version(out: *mut c_char, out_len: usize) -> u32 {
    if out.is_null() || out_len == 0 {
        return 0;
    }

    let bytes = CStr::from_bytes_with_nul(CORE_VERSION)
        .expect("CORE_VERSION always has a trailing NUL")
        .to_bytes_with_nul();
    if bytes.len() > out_len {
        return 0;
    }

    // SAFETY: `out` is non-null and has room for `bytes.len()` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), out, bytes.len());
    }
    u32::try_from(bytes.len()).unwrap_or(0)
}

fn cstr<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: callers pass NUL-terminated strings owned for the call duration.
    unsafe { CStr::from_ptr(ptr) }.to_str().ok()
}

fn byte_slice<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        return Some(&[]);
    }
    if ptr.is_null() {
        return None;
    }
    // SAFETY: callers pass a pointer/len pair valid for the call duration.
    Some(unsafe { std::slice::from_raw_parts(ptr, len) })
}

fn respond(value: Value) -> *mut c_char {
    let text = value.to_string();
    match CString::new(text) {
        Ok(value) => value.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"nul_byte\"}")
            .expect("static JSON contains no NUL")
            .into_raw(),
    }
}

fn error_response(code: &str) -> *mut c_char {
    respond(json!({ "ok": false, "error": code }))
}

fn run_ffi<F>(f: F) -> *mut c_char
where
    F: FnOnce() -> Result<Value, CryptoError>,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(value)) => respond(value),
        Ok(Err(error)) => error_response(error.as_code()),
        Err(_) => error_response("internal_error"),
    }
}

fn with_client<F>(client: *const RimeFlowClient, f: F) -> *mut c_char
where
    F: FnOnce(&mut SyncClient) -> Result<Value, ClientError>,
{
    if client.is_null() {
        return error_response("null_client");
    }
    match catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: callers pass a live handle created by `rimeflow_client_new`.
        let handle = unsafe { &*client };
        let mut guard = handle
            .inner
            .lock()
            .map_err(|_| ClientError::InvalidState("client mutex poisoned"))?;
        f(&mut guard)
    })) {
        Ok(Ok(value)) => respond(value),
        Ok(Err(error)) => error_response(error.as_code()),
        Err(_) => error_response("internal_error"),
    }
}

fn optional_cstr<'a>(ptr: *const c_char) -> Option<&'a str> {
    cstr(ptr).filter(|value| !value.is_empty())
}

fn http_response(status: u16, body: *const c_char) -> Result<HttpResponse, ClientError> {
    let body = if body.is_null() {
        String::new()
    } else {
        cstr(body)
            .ok_or(ClientError::InvalidResponse(
                "response body is not valid UTF-8",
            ))?
            .to_owned()
    };
    Ok(HttpResponse { status, body })
}

fn parse_identity(json_text: &str) -> Result<IdentityKeys, CryptoError> {
    serde_json::from_str(json_text).map_err(|_| CryptoError::InvalidPayload)
}

fn parse_peer(json_text: &str) -> Result<PeerPublic, CryptoError> {
    serde_json::from_str(json_text).map_err(|_| CryptoError::InvalidPayload)
}

/// Frees any string returned by the high-level JSON FFI functions.
#[no_mangle]
pub extern "C" fn rimeflow_core_free_string(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: `ptr` must come from a `CString::into_raw` call in this module.
    unsafe {
        drop(CString::from_raw(ptr));
    }
}

/// Returns `{"ok":true,"identity":{...}}` or `{"ok":false,"error":"code"}`.
#[no_mangle]
pub extern "C" fn rimeflow_core_generate_identity(
    display_name: *const c_char,
    platform: *const c_char,
) -> *mut c_char {
    run_ffi(|| {
        let display_name = cstr(display_name).ok_or(CryptoError::InvalidInput)?;
        let platform_text = cstr(platform).ok_or(CryptoError::InvalidInput)?;
        let platform = Platform::parse(platform_text).ok_or(CryptoError::InvalidInput)?;
        let identity = crypto::generate_identity(display_name, platform)?;
        Ok(json!({ "ok": true, "identity": identity }))
    })
}

/// Returns `{"ok":true,"invite":{invite_id,invite_secret,invite_hash,invite_payload,expires_at_unix_ms}}`.
#[no_mangle]
pub extern "C" fn rimeflow_core_create_invite(
    identity_json: *const c_char,
    now_unix_ms: i64,
    ttl_ms: i64,
) -> *mut c_char {
    run_ffi(|| {
        let identity = parse_identity(cstr(identity_json).ok_or(CryptoError::InvalidInput)?)?;
        let bundle = crypto::create_invite(&identity, now_unix_ms, ttl_ms)?;
        Ok(json!({ "ok": true, "invite": bundle }))
    })
}

/// Returns `{"ok":true,"join_payload":"..."}`.
#[no_mangle]
pub extern "C" fn rimeflow_core_accept_invite(
    identity_json: *const c_char,
    invite_id: *const c_char,
    invite_payload: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    run_ffi(|| {
        let identity = parse_identity(cstr(identity_json).ok_or(CryptoError::InvalidInput)?)?;
        let invite_id = cstr(invite_id).ok_or(CryptoError::InvalidInput)?;
        let invite_payload = cstr(invite_payload).ok_or(CryptoError::InvalidInput)?;
        let join_payload =
            crypto::accept_invite(&identity, invite_id, invite_payload, now_unix_ms)?;
        Ok(json!({ "ok": true, "join_payload": join_payload }))
    })
}

/// Returns `{"ok":true,"confirm_payload":"..."}`.
#[no_mangle]
pub extern "C" fn rimeflow_core_confirm_invite(
    identity_json: *const c_char,
    invite_id: *const c_char,
    group_id: *const c_char,
    join_payload: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    run_ffi(|| {
        let identity = parse_identity(cstr(identity_json).ok_or(CryptoError::InvalidInput)?)?;
        let invite_id = cstr(invite_id).ok_or(CryptoError::InvalidInput)?;
        let group_id = cstr(group_id).ok_or(CryptoError::InvalidInput)?;
        let join_payload = cstr(join_payload).ok_or(CryptoError::InvalidInput)?;
        let confirm_payload =
            crypto::confirm_invite(&identity, invite_id, group_id, join_payload, now_unix_ms)?;
        Ok(json!({ "ok": true, "confirm_payload": confirm_payload }))
    })
}

/// Returns `{"ok":true,"verified":{group_id,inviter:{...},joiner_device_id}}`.
#[no_mangle]
pub extern "C" fn rimeflow_core_verify_confirm(
    invite_payload: *const c_char,
    joiner_device_id: *const c_char,
    confirm_payload: *const c_char,
) -> *mut c_char {
    run_ffi(|| {
        let invite_payload = cstr(invite_payload).ok_or(CryptoError::InvalidInput)?;
        let joiner_device_id = cstr(joiner_device_id).ok_or(CryptoError::InvalidInput)?;
        let confirm_payload = cstr(confirm_payload).ok_or(CryptoError::InvalidInput)?;
        let verified = crypto::verify_confirm(invite_payload, joiner_device_id, confirm_payload)?;
        Ok(json!({ "ok": true, "verified": verified }))
    })
}

/// Encrypts and signs an envelope. `kind` is the wire name (`clipboard`, ...).
/// Returns `{"ok":true,"envelope":{...}}`.
#[no_mangle]
pub extern "C" fn rimeflow_core_seal_envelope(
    identity_json: *const c_char,
    peer_json: *const c_char,
    group_id: *const c_char,
    kind: *const c_char,
    plaintext: *const u8,
    plaintext_len: usize,
    now_unix_ms: i64,
    ttl_ms: i64,
) -> *mut c_char {
    run_ffi(|| {
        let identity = parse_identity(cstr(identity_json).ok_or(CryptoError::InvalidInput)?)?;
        let peer = parse_peer(cstr(peer_json).ok_or(CryptoError::InvalidInput)?)?;
        let group_id = cstr(group_id).ok_or(CryptoError::InvalidInput)?;
        let kind_text = cstr(kind).ok_or(CryptoError::InvalidInput)?;
        let kind = MessageKind::parse(kind_text).ok_or(CryptoError::InvalidInput)?;
        let plaintext = byte_slice(plaintext, plaintext_len).ok_or(CryptoError::InvalidInput)?;
        let envelope = crypto::seal_envelope(
            &identity,
            &peer,
            &SealParams {
                kind,
                group_id,
                plaintext,
                now_unix_ms,
                ttl_ms,
            },
        )?;
        Ok(json!({ "ok": true, "envelope": envelope }))
    })
}

/// Verifies, authenticates and decrypts an envelope.
/// Returns `{"ok":true,"plaintext":"...","message":{...}}`.
#[no_mangle]
pub extern "C" fn rimeflow_core_open_envelope(
    identity_json: *const c_char,
    sender_json: *const c_char,
    envelope_json: *const c_char,
) -> *mut c_char {
    run_ffi(|| {
        let identity = parse_identity(cstr(identity_json).ok_or(CryptoError::InvalidInput)?)?;
        let sender = parse_peer(cstr(sender_json).ok_or(CryptoError::InvalidInput)?)?;
        let envelope_text = cstr(envelope_json).ok_or(CryptoError::InvalidInput)?;
        let envelope: Envelope =
            serde_json::from_str(envelope_text).map_err(|_| CryptoError::InvalidEnvelope)?;
        let plaintext = crypto::open_envelope(&identity, &sender, &envelope)?;
        let plaintext =
            String::from_utf8(plaintext).map_err(|_| CryptoError::InvalidPlaintextUtf8)?;
        Ok(json!({
            "ok": true,
            "plaintext": plaintext,
            "message": {
                "protocol_version": envelope.protocol_version,
                "message_id": envelope.message_id,
                "kind": envelope.kind.as_str(),
                "sender_device_id": envelope.sender_device_id,
                "recipient_device_id": envelope.recipient_device_id,
                "device_group_id": envelope.device_group_id,
                "sent_at_unix_ms": envelope.sent_at_unix_ms,
                "expires_at_unix_ms": envelope.expires_at_unix_ms,
            }
        }))
    })
}

/// Creates a new [`RimeFlowClient`] from a `ClientState` JSON string.
/// Passing an empty string or `"{}"` creates an unconfigured client.
/// Returns NULL if `state_json` is NULL, invalid JSON, or has an invalid `server_url`.
#[no_mangle]
pub extern "C" fn rimeflow_client_new(state_json: *const c_char) -> *mut RimeFlowClient {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let text = cstr(state_json)?;
        let state: ClientState = if text.trim().is_empty() {
            ClientState::default()
        } else {
            serde_json::from_str(text).ok()?
        };
        let client = SyncClient::new(state).ok()?;
        Some(Box::into_raw(Box::new(RimeFlowClient {
            inner: Arc::new(Mutex::new(client)),
            direct: Mutex::new(None),
        })))
    }));
    result.ok().flatten().unwrap_or(std::ptr::null_mut())
}

/// Destroys a [`RimeFlowClient`] created by `rimeflow_client_new`.
#[no_mangle]
pub extern "C" fn rimeflow_client_free(client: *mut RimeFlowClient) {
    if client.is_null() {
        return;
    }
    // SAFETY: `client` must come from `Box::into_raw` in `rimeflow_client_new`.
    unsafe {
        drop(Box::from_raw(client));
    }
}

/// Returns `{"ok":true,"state":{...}}` for secure persistence (Keychain / DPAPI).
#[no_mangle]
pub extern "C" fn rimeflow_client_export_state(client: *const RimeFlowClient) -> *mut c_char {
    with_client(client, |inner| {
        Ok(json!({ "ok": true, "state": inner.state() }))
    })
}

/// Returns `{"ok":true,"status":{...}}` without any tokens or private keys.
#[no_mangle]
pub extern "C" fn rimeflow_client_status(client: *const RimeFlowClient) -> *mut c_char {
    with_client(client, |inner| {
        Ok(json!({ "ok": true, "status": inner.status() }))
    })
}

/// Updates sync toggles. Pass `-1` to leave a flag unchanged, `0` for false, `1` for true.
#[no_mangle]
pub extern "C" fn rimeflow_client_set_options(
    client: *mut RimeFlowClient,
    sync_clipboard: i32,
    auto_write: i32,
) -> *mut c_char {
    let response = with_client(client, |inner| {
        if sync_clipboard >= 0 {
            inner.set_sync_clipboard(sync_clipboard != 0);
        }
        if auto_write >= 0 {
            inner.set_auto_write(auto_write != 0);
        }
        Ok(json!({ "ok": true, "status": inner.status() }))
    });
    if sync_clipboard == 0 {
        stop_direct_runtime(client);
    }
    response
}

/// Transitions the client to `connecting` and returns `{"ok":true,"ws_url":"...","hello_frame":"..."}`.
#[no_mangle]
pub extern "C" fn rimeflow_client_start(client: *mut RimeFlowClient) -> *mut c_char {
    with_client(client, |inner| {
        let ws_url = inner.start()?;
        let hello_frame = inner.ws_hello_frame()?;
        Ok(json!({ "ok": true, "ws_url": ws_url, "hello_frame": hello_frame }))
    })
}

/// Stops the client and clears active connecting/ready phase.
#[no_mangle]
pub extern "C" fn rimeflow_client_stop(client: *mut RimeFlowClient) -> *mut c_char {
    let response = with_client(client, |inner| {
        inner.stop();
        Ok(json!({ "ok": true }))
    });
    stop_direct_runtime(client);
    response
}

/// Computes the next reconnect delay in ms, or `null` when stopped/revoked.
#[no_mangle]
pub extern "C" fn rimeflow_client_ws_disconnected(client: *mut RimeFlowClient) -> *mut c_char {
    with_client(client, |inner| {
        Ok(json!({ "ok": true, "delay_ms": inner.on_ws_disconnected() }))
    })
}

/// Processes an inbound WebSocket text frame and returns `{"ok":true,"actions":[...]}`.
#[no_mangle]
pub extern "C" fn rimeflow_client_handle_ws_frame(
    client: *mut RimeFlowClient,
    frame_json: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let raw =
            cstr(frame_json).ok_or(ClientError::InvalidResponse("frame is not valid UTF-8"))?;
        let actions = inner.handle_ws_frame(raw, now_unix_ms);
        Ok(json!({ "ok": true, "actions": actions }))
    })
}

/// Returns `{"ok":true,"frame":"..."}` for a WebSocket `ack` frame.
#[no_mangle]
pub extern "C" fn rimeflow_client_ws_ack_frame(
    client: *const RimeFlowClient,
    server_sequence: u64,
) -> *mut c_char {
    with_client(client, |inner| {
        Ok(json!({ "ok": true, "frame": inner.ws_ack_frame(server_sequence) }))
    })
}

/// Returns `{"ok":true,"frame":"..."}` for a WebSocket `pending` frame.
#[no_mangle]
pub extern "C" fn rimeflow_client_ws_pending_frame(
    client: *const RimeFlowClient,
    after: u64,
    limit: u32,
) -> *mut c_char {
    with_client(client, |inner| {
        Ok(json!({ "ok": true, "frame": inner.ws_pending_frame(after, limit) }))
    })
}

/// Returns `{"ok":true,"frame":"..."}` for a WebSocket `ping` frame.
#[no_mangle]
pub extern "C" fn rimeflow_client_ws_ping_frame(client: *const RimeFlowClient) -> *mut c_char {
    with_client(client, |inner| {
        Ok(json!({ "ok": true, "frame": inner.ws_ping_frame() }))
    })
}

/// Records an HTTP error so 401/revoked responses halt sync permanently until re-paired.
#[no_mangle]
pub extern "C" fn rimeflow_client_handle_http_error(
    client: *mut RimeFlowClient,
    status: u16,
    error_code: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let code = optional_cstr(error_code).unwrap_or("request_failed");
        inner.handle_http_error(status, code);
        Ok(json!({ "ok": true, "fatal_auth_error": inner.status().fatal_auth_error }))
    })
}

/// Records clipboard text written from a remote device to suppress echo loops.
#[no_mangle]
pub extern "C" fn rimeflow_client_record_remote_write(
    client: *mut RimeFlowClient,
    text: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let text = cstr(text).ok_or(ClientError::InvalidState("clipboard text is invalid"))?;
        inner.record_remote_write(text, now_unix_ms);
        Ok(json!({ "ok": true }))
    })
}

/// Builds encrypted per-peer POST requests for a local clipboard change.
#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_clipboard_send(
    client: *mut RimeFlowClient,
    text: *const c_char,
    now_unix_ms: i64,
    source_app: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let text = cstr(text).ok_or(ClientError::InvalidState("clipboard text is invalid"))?;
        let source_app = optional_cstr(source_app).map(str::to_owned);
        let requests = inner.prepare_clipboard_send(text, now_unix_ms, source_app)?;
        Ok(json!({ "ok": true, "requests": requests }))
    })
}

/// Queues an encrypted clipboard send in the persisted outbox and returns
/// `{"ok":true,"items":[{"message_id":"...","request":{...}},...]}`.
#[no_mangle]
pub extern "C" fn rimeflow_client_queue_clipboard_send(
    client: *mut RimeFlowClient,
    text: *const c_char,
    now_unix_ms: i64,
    source_app: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let text = cstr(text).ok_or(ClientError::InvalidState("clipboard text is invalid"))?;
        let source_app = optional_cstr(source_app).map(str::to_owned);
        let items = inner.queue_clipboard_send(text, now_unix_ms, source_app)?;
        Ok(json!({ "ok": true, "items": items }))
    })
}

/// Rebuilds HTTP POST requests for all queued outbox items using current auth/server state.
#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_outbox_flush(
    client: *const RimeFlowClient,
) -> *mut c_char {
    with_client(client, |inner| {
        let items = inner.prepare_outbox_flush()?;
        Ok(json!({ "ok": true, "items": items }))
    })
}

/// Applies an HTTP send result for a queued outbox item.
#[no_mangle]
pub extern "C" fn rimeflow_client_apply_outbox_response(
    client: *mut RimeFlowClient,
    message_id: *const c_char,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let message_id = cstr(message_id).ok_or(ClientError::InvalidState("missing message_id"))?;
        let response = http_response(status, body)?;
        let outcome = inner.apply_outbox_response(message_id, &response)?;
        Ok(json!({ "ok": true, "outcome": outcome, "status": inner.status() }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_register(
    client: *mut RimeFlowClient,
    server_url: *const c_char,
    display_name: *const c_char,
    platform: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let server_url = cstr(server_url).ok_or(ClientError::InvalidUrl("missing server_url"))?;
        let display_name =
            cstr(display_name).ok_or(ClientError::InvalidState("missing display_name"))?;
        let platform_text = cstr(platform).ok_or(ClientError::InvalidState("missing platform"))?;
        let platform = Platform::parse(platform_text)
            .ok_or(ClientError::InvalidState("unsupported platform"))?;
        let (identity, request) = inner.prepare_register(server_url, display_name, platform)?;
        Ok(json!({ "ok": true, "identity": identity, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_register(
    client: *mut RimeFlowClient,
    identity_json: *const c_char,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let identity = parse_identity(
            cstr(identity_json).ok_or(ClientError::InvalidState("missing identity"))?,
        )?;
        let response = http_response(status, body)?;
        inner.apply_register_response(identity, &response)?;
        Ok(json!({ "ok": true, "status": inner.status() }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_init_local_owner(
    client: *mut RimeFlowClient,
    identity_json: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let identity = parse_identity(
            cstr(identity_json).ok_or(ClientError::InvalidState("missing identity"))?,
        )?;
        inner.init_local_owner(identity, now_unix_ms)?;
        Ok(json!({ "ok": true, "status": inner.status() }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_create_lan_invite(
    client: *mut RimeFlowClient,
    now_unix_ms: i64,
    ttl_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let (invite, uri) = inner.create_lan_invite(now_unix_ms, ttl_ms)?;
        Ok(json!({
            "ok": true,
            "invite": invite,
            "uri": uri,
            "status": inner.status(),
        }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_accept_lan_invite(
    client: *mut RimeFlowClient,
    identity_json: *const c_char,
    invite_uri: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let identity = parse_identity(
            cstr(identity_json).ok_or(ClientError::InvalidState("missing identity"))?,
        )?;
        let public_key = identity.ed25519_public_key.clone();
        let uri = cstr(invite_uri).ok_or(ClientError::InvalidState("missing invite_uri"))?;
        let (join_payload, join_uri) = inner.accept_lan_invite(identity, uri, now_unix_ms)?;
        Ok(json!({
            "ok": true,
            "join_payload": join_payload,
            "uri": join_uri,
            "public_key": public_key,
            "status": inner.status(),
        }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_inspect_lan_join(
    client: *const RimeFlowClient,
    join_uri: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let uri = cstr(join_uri).ok_or(ClientError::InvalidState("missing join_uri"))?;
        let info = inner.inspect_lan_join(uri)?;
        Ok(json!({ "ok": true, "info": info }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_confirm_lan_join(
    client: *mut RimeFlowClient,
    join_uri: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let uri = cstr(join_uri).ok_or(ClientError::InvalidState("missing join_uri"))?;
        let (confirm_uri, peers) = inner.confirm_lan_join(uri, now_unix_ms)?;
        Ok(json!({
            "ok": true,
            "uri": confirm_uri,
            "peers": peers,
            "status": inner.status(),
        }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_finish_lan_join(
    client: *mut RimeFlowClient,
    confirm_uri: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let uri = cstr(confirm_uri).ok_or(ClientError::InvalidState("missing confirm_uri"))?;
        let peers = inner.finish_lan_join(uri, now_unix_ms)?;
        Ok(json!({
            "ok": true,
            "peers": peers,
            "status": inner.status(),
        }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_create_invite(
    client: *const RimeFlowClient,
    now_unix_ms: i64,
    ttl_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let (invite, request) = inner.prepare_create_invite(now_unix_ms, ttl_ms)?;
        Ok(json!({ "ok": true, "invite": invite, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_get_invite(
    client: *const RimeFlowClient,
    invite_id: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let invite_id = cstr(invite_id).ok_or(ClientError::InvalidState("missing invite_id"))?;
        let request = inner.prepare_get_invite(invite_id)?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_join_invite(
    client: *mut RimeFlowClient,
    server_url: *const c_char,
    identity_json: *const c_char,
    invite_id: *const c_char,
    invite_secret: *const c_char,
    invite_payload: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let server_url = cstr(server_url).ok_or(ClientError::InvalidUrl("missing server_url"))?;
        let identity = parse_identity(
            cstr(identity_json).ok_or(ClientError::InvalidState("missing identity"))?,
        )?;
        let invite_id = cstr(invite_id).ok_or(ClientError::InvalidState("missing invite_id"))?;
        let invite_secret =
            cstr(invite_secret).ok_or(ClientError::InvalidState("missing invite_secret"))?;
        let invite_payload =
            cstr(invite_payload).ok_or(ClientError::InvalidState("missing invite_payload"))?;
        let request = inner.prepare_join_invite(
            server_url,
            identity,
            invite_id,
            invite_secret,
            invite_payload,
            now_unix_ms,
        )?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_join(
    client: *const RimeFlowClient,
    invite_id: *const c_char,
    invite_payload: *const c_char,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let invite_id = cstr(invite_id).ok_or(ClientError::InvalidState("missing invite_id"))?;
        let invite_payload =
            cstr(invite_payload).ok_or(ClientError::InvalidState("missing invite_payload"))?;
        let response = http_response(status, body)?;
        let attempt = inner.apply_join_response(invite_id, invite_payload, &response)?;
        Ok(json!({ "ok": true, "attempt": attempt }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_poll_join_status(
    client: *const RimeFlowClient,
    attempt_json: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let attempt: JoinAttempt = serde_json::from_str(
            cstr(attempt_json).ok_or(ClientError::InvalidState("missing attempt_json"))?,
        )
        .map_err(|_| ClientError::InvalidState("invalid attempt_json"))?;
        let request = inner.prepare_poll_join_status(&attempt)?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_join_status(
    client: *mut RimeFlowClient,
    attempt_json: *const c_char,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let attempt: JoinAttempt = serde_json::from_str(
            cstr(attempt_json).ok_or(ClientError::InvalidState("missing attempt_json"))?,
        )
        .map_err(|_| ClientError::InvalidState("invalid attempt_json"))?;
        let response = http_response(status, body)?;
        let outcome = inner.apply_join_status_response(&attempt, &response)?;
        Ok(json!({ "ok": true, "outcome": outcome, "status": inner.status() }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_list_pairing_requests(
    client: *const RimeFlowClient,
    invite_id: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let invite_id = cstr(invite_id).ok_or(ClientError::InvalidState("missing invite_id"))?;
        let request = inner.prepare_list_pairing_requests(invite_id)?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_parse_pairing_requests(
    client: *mut RimeFlowClient,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let response = http_response(status, body)?;
        let requests = inner.parse_pairing_requests_response(&response)?;
        Ok(json!({ "ok": true, "requests": requests }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_confirm_request(
    client: *const RimeFlowClient,
    invite_id: *const c_char,
    request_id: *const c_char,
    join_payload: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let invite_id = cstr(invite_id).ok_or(ClientError::InvalidState("missing invite_id"))?;
        let request_id = cstr(request_id).ok_or(ClientError::InvalidState("missing request_id"))?;
        let join_payload =
            cstr(join_payload).ok_or(ClientError::InvalidState("missing join_payload"))?;
        let request =
            inner.prepare_confirm_request(invite_id, request_id, join_payload, now_unix_ms)?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_list_devices(
    client: *const RimeFlowClient,
) -> *mut c_char {
    with_client(client, |inner| {
        let request = inner.prepare_list_devices()?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_devices(
    client: *mut RimeFlowClient,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let response = http_response(status, body)?;
        let devices = inner.apply_devices_response(&response)?;
        Ok(json!({ "ok": true, "devices": devices }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_revoke_device(
    client: *const RimeFlowClient,
    target_device_id: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let target_device_id =
            cstr(target_device_id).ok_or(ClientError::InvalidState("missing target_device_id"))?;
        let request = inner.prepare_revoke_device(target_device_id)?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_revoke(
    client: *mut RimeFlowClient,
    target_device_id: *const c_char,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let target_device_id =
            cstr(target_device_id).ok_or(ClientError::InvalidState("missing target_device_id"))?;
        let response = http_response(status, body)?;
        let group_epoch = inner.apply_revoke_response(target_device_id, &response)?;
        Ok(json!({ "ok": true, "group_epoch": group_epoch }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_pending(
    client: *const RimeFlowClient,
    limit: u32,
) -> *mut c_char {
    with_client(client, |inner| {
        let request = inner.prepare_pending(limit)?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_process_pending(
    client: *mut RimeFlowClient,
    status: u16,
    body: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let response = http_response(status, body)?;
        let (clipboards, ack_sequence, needs_peer_refresh) =
            inner.process_pending_response(&response, now_unix_ms)?;
        Ok(json!({
            "ok": true,
            "clipboards": clipboards,
            "ack_sequence": ack_sequence,
            "needs_peer_refresh": needs_peer_refresh,
        }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_ack(
    client: *const RimeFlowClient,
    server_sequence: u64,
) -> *mut c_char {
    with_client(client, |inner| {
        let request = inner.prepare_ack(server_sequence)?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_ack(
    client: *mut RimeFlowClient,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let response = http_response(status, body)?;
        let cursor = inner.apply_ack_response(&response)?;
        Ok(json!({ "ok": true, "cursor": cursor }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_sync_status(
    client: *const RimeFlowClient,
) -> *mut c_char {
    with_client(client, |inner| {
        let request = inner.prepare_sync_status()?;
        Ok(json!({ "ok": true, "request": request }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_sync_status(
    client: *mut RimeFlowClient,
    status: u16,
    body: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let response = http_response(status, body)?;
        let sync_status = inner.apply_sync_status_response(&response)?;
        Ok(json!({ "ok": true, "sync_status": sync_status, "status": inner.status() }))
    })
}

fn stop_direct_runtime(client: *const RimeFlowClient) {
    if client.is_null() {
        return;
    }
    // SAFETY: callers pass a live handle created by `rimeflow_client_new`.
    let handle = unsafe { &*client };
    let mut guard = handle
        .direct
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(mut runtime) = guard.take() {
        runtime.stop();
    }
}

fn with_direct<F>(client: *const RimeFlowClient, f: F) -> *mut c_char
where
    F: FnOnce(&mut Option<DirectRuntime>) -> Result<Value, String>,
{
    if client.is_null() {
        return error_response("null_client");
    }
    match catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: callers pass a live handle created by `rimeflow_client_new`.
        let handle = unsafe { &*client };
        let mut guard = handle
            .direct
            .lock()
            .map_err(|_| "direct_state_poisoned".to_owned())?;
        f(&mut guard)
    })) {
        Ok(Ok(value)) => respond(value),
        Ok(Err(code)) => error_response(&code),
        Err(_) => error_response("internal_error"),
    }
}

#[no_mangle]
pub extern "C" fn rimeflow_client_issue_group_roster(
    client: *mut RimeFlowClient,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let roster = inner.issue_group_roster(now_unix_ms)?;
        Ok(json!({ "ok": true, "roster": roster, "status": inner.status() }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_apply_group_roster(
    client: *mut RimeFlowClient,
    roster_json: *const c_char,
) -> *mut c_char {
    with_client(client, |inner| {
        let raw = cstr(roster_json).ok_or(ClientError::InvalidState("invalid_roster_json"))?;
        let roster: GroupRoster = serde_json::from_str(raw)
            .map_err(|_| ClientError::InvalidState("invalid_roster_json"))?;
        let applied = inner.import_group_roster(&roster)?;
        let label = match applied {
            RosterApply::Applied(payload) => {
                return Ok(json!({
                    "ok": true,
                    "applied": "applied",
                    "roster_version": payload.roster_version,
                    "status": inner.status(),
                }));
            }
            RosterApply::Unchanged => "unchanged",
            RosterApply::Stale => "stale",
        };
        Ok(json!({ "ok": true, "applied": label, "status": inner.status() }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_prepare_group_roster_send(
    client: *mut RimeFlowClient,
    roster_json: *const c_char,
    now_unix_ms: i64,
) -> *mut c_char {
    with_client(client, |inner| {
        let raw = cstr(roster_json).ok_or(ClientError::InvalidState("invalid_roster_json"))?;
        let roster: GroupRoster = serde_json::from_str(raw)
            .map_err(|_| ClientError::InvalidState("invalid_roster_json"))?;
        let requests = inner.prepare_group_roster_send(&roster, now_unix_ms)?;
        Ok(json!({ "ok": true, "requests": requests }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_direct_start(
    client: *mut RimeFlowClient,
    tcp_port: i32,
    discovery_port: i32,
) -> *mut c_char {
    if client.is_null() {
        return error_response("null_client");
    }
    // SAFETY: callers pass a live handle created by `rimeflow_client_new`.
    let shared = unsafe { Arc::clone(&(*client).inner) };
    let port = if tcp_port <= 0 {
        DEFAULT_DIRECT_TCP_PORT
    } else {
        tcp_port as u16
    };
    with_direct(client, |slot| {
        if let Some(runtime) = slot.as_ref() {
            return Ok(json!({
                "ok": true,
                "running": true,
                "tcp_port": runtime.tcp_port,
                "discovery_port": runtime.discovery_port,
                "connected": runtime.connected_peers(),
                "active_connections": runtime.active_connections(),
            }));
        }
        let runtime = DirectRuntime::start(shared, port, discovery_port)?;
        let snapshot = json!({
            "ok": true,
            "running": true,
            "tcp_port": runtime.tcp_port,
            "discovery_port": runtime.discovery_port,
            "connected": runtime.connected_peers(),
            "active_connections": runtime.active_connections(),
        });
        *slot = Some(runtime);
        Ok(snapshot)
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_direct_stop(client: *mut RimeFlowClient) -> *mut c_char {
    with_direct(client, |slot| {
        if let Some(mut runtime) = slot.take() {
            runtime.stop();
        }
        Ok(json!({ "ok": true, "running": false }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_direct_status(client: *const RimeFlowClient) -> *mut c_char {
    if client.is_null() {
        return error_response("null_client");
    }
    match catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: callers pass a live handle created by `rimeflow_client_new`.
        let handle = unsafe { &*client };
        let guard = handle
            .direct
            .lock()
            .map_err(|_| "direct_state_poisoned".to_owned())?;
        let value = match guard.as_ref() {
            Some(runtime) => json!({
                "ok": true,
                "running": true,
                "tcp_port": runtime.tcp_port,
                "discovery_port": runtime.discovery_port,
                "connected": runtime.connected_peers(),
                "active_connections": runtime.active_connections(),
            }),
            None => json!({
                "ok": true,
                "running": false,
                "tcp_port": 0,
                "discovery_port": 0,
                "connected": [],
                "active_connections": 0,
            }),
        };
        Ok::<Value, String>(value)
    })) {
        Ok(Ok(value)) => respond(value),
        Ok(Err(code)) => error_response(&code),
        Err(_) => error_response("internal_error"),
    }
}

#[no_mangle]
pub extern "C" fn rimeflow_client_direct_poll_events(
    client: *const RimeFlowClient,
    max_events: u32,
) -> *mut c_char {
    with_direct(client as *mut RimeFlowClient, |slot| {
        let limit = if max_events == 0 {
            32
        } else {
            max_events as usize
        };
        let events = match slot.as_ref() {
            Some(runtime) => runtime.drain_events(limit),
            None => Vec::new(),
        };
        Ok(json!({ "ok": true, "events": events }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_direct_connect(
    client: *const RimeFlowClient,
    device_id: *const c_char,
    host: *const c_char,
    port: i32,
) -> *mut c_char {
    with_direct(client as *mut RimeFlowClient, |slot| {
        let runtime = slot
            .as_ref()
            .ok_or_else(|| "direct_not_running".to_owned())?;
        let device_id = cstr(device_id).ok_or_else(|| "missing_device_id".to_owned())?;
        let host = cstr(host).ok_or_else(|| "missing_host".to_owned())?;
        if !(1..=65535).contains(&port) {
            return Err("invalid_port".to_owned());
        }
        let address = runtime.connect_manual(device_id, host, port as u16)?;
        Ok(json!({ "ok": true, "address": address.to_string() }))
    })
}

#[no_mangle]
pub extern "C" fn rimeflow_client_direct_dispatch_clipboard(
    client: *mut RimeFlowClient,
    text: *const c_char,
    now_unix_ms: i64,
    source_app: *const c_char,
) -> *mut c_char {
    with_direct(client, |slot| {
        let Some(runtime) = slot.as_ref() else {
            return Ok(json!({
                "ok": true,
                "handled": false,
                "delivered": [],
                "requests": [],
            }));
        };
        let text = cstr(text).ok_or_else(|| "invalid_clipboard_text".to_owned())?;
        let source_app = optional_cstr(source_app).map(str::to_owned);
        let (delivered, requests) = runtime
            .dispatch_clipboard(text, now_unix_ms, source_app)
            .map_err(|error| error.as_code().to_owned())?;
        Ok(json!({
            "ok": true,
            "handled": true,
            "delivered": delivered,
            "requests": requests,
        }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn version_pointer_is_valid() {
        // SAFETY: the returned pointer references a static NUL-terminated byte string.
        let version = unsafe { CStr::from_ptr(rimeflow_core_version()) };
        assert_eq!(
            version.to_str().expect("UTF-8 version"),
            crate::CRATE_VERSION
        );
        assert_eq!(rimeflow_core_abi_version(), 1);
    }

    #[test]
    fn echo_version_writes_into_caller_buffer() {
        let mut buffer = [0_i8; 32];
        let written = rimeflow_core_echo_version(buffer.as_mut_ptr(), buffer.len());
        assert!(written > 0);

        // SAFETY: the function wrote a NUL-terminated string into the buffer.
        let version = unsafe { CStr::from_ptr(buffer.as_ptr()) };
        assert_eq!(
            version.to_str().expect("UTF-8 version"),
            crate::CRATE_VERSION
        );
    }

    #[test]
    fn high_level_ffi_round_trips_identity_and_envelope() {
        let name = CString::new("Alice").expect("name");
        let platform = CString::new("macos").expect("platform");
        let alice_json = rimeflow_core_generate_identity(name.as_ptr(), platform.as_ptr());
        assert!(!alice_json.is_null());
        let alice_value: Value = serde_json::from_str(
            unsafe { CStr::from_ptr(alice_json) }
                .to_str()
                .expect("utf8"),
        )
        .expect("json");
        assert_eq!(alice_value["ok"], true);

        let bob_name = CString::new("Bob").expect("name");
        let bob_json = rimeflow_core_generate_identity(bob_name.as_ptr(), platform.as_ptr());
        let bob_value: Value =
            serde_json::from_str(unsafe { CStr::from_ptr(bob_json) }.to_str().expect("utf8"))
                .expect("json");
        let bob_identity = &bob_value["identity"];
        let bob_peer = json!({
            "device_id": bob_identity["device_id"],
            "ed25519_public_key": bob_identity["ed25519_public_key"],
            "x25519_public_key": bob_identity["x25519_public_key"],
        });

        let alice_identity_text = CString::new(alice_value["identity"].to_string()).expect("json");
        let bob_peer_text = CString::new(bob_peer.to_string()).expect("json");
        let group = CString::new("grp_ffi").expect("group");
        let kind = CString::new("clipboard").expect("kind");
        let plaintext = br#"{"text":"hello"}"#;

        let sealed = rimeflow_core_seal_envelope(
            alice_identity_text.as_ptr(),
            bob_peer_text.as_ptr(),
            group.as_ptr(),
            kind.as_ptr(),
            plaintext.as_ptr(),
            plaintext.len(),
            1_700_000_000_000,
            60_000,
        );
        let sealed_value: Value =
            serde_json::from_str(unsafe { CStr::from_ptr(sealed) }.to_str().expect("utf8"))
                .expect("json");
        assert_eq!(sealed_value["ok"], true);
        let envelope_text = CString::new(sealed_value["envelope"].to_string()).expect("json");

        let bob_identity_text = CString::new(bob_value["identity"].to_string()).expect("json");
        let alice_identity = &alice_value["identity"];
        let alice_peer = json!({
            "device_id": alice_identity["device_id"],
            "ed25519_public_key": alice_identity["ed25519_public_key"],
            "x25519_public_key": alice_identity["x25519_public_key"],
        });
        let alice_peer_text = CString::new(alice_peer.to_string()).expect("json");
        let opened = rimeflow_core_open_envelope(
            bob_identity_text.as_ptr(),
            alice_peer_text.as_ptr(),
            envelope_text.as_ptr(),
        );
        let opened_value: Value =
            serde_json::from_str(unsafe { CStr::from_ptr(opened) }.to_str().expect("utf8"))
                .expect("json");
        assert_eq!(opened_value["ok"], true);
        assert_eq!(opened_value["plaintext"], r#"{"text":"hello"}"#);
        assert_eq!(opened_value["message"]["kind"], "clipboard");

        let wrong_opened = rimeflow_core_open_envelope(
            alice_identity_text.as_ptr(),
            alice_peer_text.as_ptr(),
            envelope_text.as_ptr(),
        );
        let wrong_value: Value = serde_json::from_str(
            unsafe { CStr::from_ptr(wrong_opened) }
                .to_str()
                .expect("utf8"),
        )
        .expect("json");
        assert_eq!(wrong_value["ok"], false);
        assert_eq!(wrong_value["error"], "recipient_mismatch");

        for pointer in [alice_json, bob_json, sealed, opened, wrong_opened] {
            rimeflow_core_free_string(pointer);
        }
    }

    fn take_json(ptr: *mut c_char) -> Value {
        assert!(!ptr.is_null());
        let text = unsafe { CStr::from_ptr(ptr) }
            .to_str()
            .expect("utf8")
            .to_owned();
        rimeflow_core_free_string(ptr);
        serde_json::from_str(&text).expect("json")
    }

    #[test]
    fn client_ffi_round_trips_ws_clipboard_dedup_and_revoke() {
        let alice_keys = crypto::generate_identity("Alice", Platform::Windows).expect("alice");
        let bob_keys = crypto::generate_identity("Bob", Platform::Macos).expect("bob");
        let bob_cert =
            crypto::issue_member_cert(&alice_keys, "grp_ffi_sync", &bob_keys.to_peer(), 100)
                .expect("bob cert");
        let alice_peer = json!({
            "device_id": alice_keys.device_id,
            "display_name": "Alice",
            "platform": "windows",
            "ed25519_public_key": alice_keys.ed25519_public_key,
            "x25519_public_key": alice_keys.x25519_public_key,
            "status": "active"
        });
        let bob_peer = json!({
            "device_id": bob_keys.device_id,
            "display_name": "Bob",
            "platform": "macos",
            "ed25519_public_key": bob_keys.ed25519_public_key,
            "x25519_public_key": bob_keys.x25519_public_key,
            "status": "active",
            "member_cert": bob_cert
        });
        let alice_state = CString::new(
            json!({
                "server_url": "https://sync.example.com",
                "identity": alice_keys,
                "token": "tok_alice_ffi",
                "group_id": "grp_ffi_sync",
                "group_owner": alice_keys.to_peer(),
                "peers": [alice_peer, bob_peer],
                "sync_clipboard": true,
                "auto_write": false
            })
            .to_string(),
        )
        .expect("alice state");
        let bob_state = CString::new(
            json!({
                "server_url": "https://sync.example.com",
                "identity": bob_keys,
                "token": "tok_bob_ffi",
                "group_id": "grp_ffi_sync",
                "group_owner": alice_keys.to_peer(),
                "peers": [alice_peer, bob_peer],
                "sync_clipboard": true,
                "auto_write": true
            })
            .to_string(),
        )
        .expect("bob state");

        let alice = rimeflow_client_new(alice_state.as_ptr());
        let bob = rimeflow_client_new(bob_state.as_ptr());
        assert!(!alice.is_null() && !bob.is_null());

        let started = take_json(rimeflow_client_start(bob));
        assert_eq!(started["ok"], true);
        assert_eq!(started["ws_url"], "wss://sync.example.com/ws");
        assert!(started["hello_frame"]
            .as_str()
            .expect("hello frame")
            .contains("tok_bob_ffi"));

        let hello_ok = CString::new(
            json!({
                "type": "hello_ok",
                "protocol_version": 1,
                "cursor": 2,
                "group_epoch": 1
            })
            .to_string(),
        )
        .expect("hello ok");
        let hello_actions = take_json(rimeflow_client_handle_ws_frame(bob, hello_ok.as_ptr(), 100));
        assert_eq!(hello_actions["ok"], true);
        assert_eq!(hello_actions["actions"].as_array().expect("arr").len(), 1);
        assert_eq!(hello_actions["actions"][0]["action"], "send_frame");

        let clip_text = CString::new("ffi-sync-text").expect("clip");
        let send_reqs = take_json(rimeflow_client_prepare_clipboard_send(
            alice,
            clip_text.as_ptr(),
            1_000,
            std::ptr::null(),
        ));
        assert_eq!(send_reqs["ok"], true);
        let body_str = send_reqs["requests"][0]["body"].as_str().expect("body");
        let env: Value = serde_json::from_str(body_str).expect("envelope");
        let msg_frame = CString::new(
            json!({
                "type": "message",
                "server_sequence": 7,
                "envelope": env
            })
            .to_string(),
        )
        .expect("frame");

        let first = take_json(rimeflow_client_handle_ws_frame(
            bob,
            msg_frame.as_ptr(),
            1_100,
        ));
        assert_eq!(first["ok"], true);
        let status_before_ack = take_json(rimeflow_client_status(bob));
        assert_eq!(status_before_ack["status"]["cursor"], 2);
        let emitted = first["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .find(|item| item["action"] == "emit_clipboard")
            .expect("emit");
        assert_eq!(emitted["payload"]["text"], "ffi-sync-text");
        assert_eq!(emitted["should_auto_write"], true);

        let acked =
            CString::new(json!({ "type": "acked", "last_acked_server_sequence": 7 }).to_string())
                .expect("acked");
        let _ = take_json(rimeflow_client_handle_ws_frame(bob, acked.as_ptr(), 1_150));
        let status_after_ack = take_json(rimeflow_client_status(bob));
        assert_eq!(status_after_ack["status"]["cursor"], 7);

        let revoked =
            CString::new(json!({ "type": "error", "code": "device_revoked" }).to_string())
                .expect("revoked");
        let _ = take_json(rimeflow_client_handle_ws_frame(
            bob,
            revoked.as_ptr(),
            2_000,
        ));
        let after_revoke = take_json(rimeflow_client_start(bob));
        assert_eq!(after_revoke["ok"], false);
        assert_eq!(after_revoke["error"], "auth_revoked");

        let exported = take_json(rimeflow_client_export_state(bob));
        assert_eq!(exported["ok"], true);
        assert_eq!(exported["state"]["cursor"], 7);

        rimeflow_client_free(alice);
        rimeflow_client_free(bob);
    }

    #[test]
    fn client_ffi_rejects_invalid_url_and_null_handle() {
        let bad = CString::new(r#"{"server_url":"ftp://bad"}"#).expect("bad");
        assert!(rimeflow_client_new(bad.as_ptr()).is_null());

        let status = take_json(rimeflow_client_status(std::ptr::null()));
        assert_eq!(status["ok"], false);
        assert_eq!(status["error"], "null_client");

        let empty = CString::new("").expect("empty");
        let client = rimeflow_client_new(empty.as_ptr());
        assert!(!client.is_null());
        let status = take_json(rimeflow_client_status(client));
        assert_eq!(status["ok"], true);
        assert_eq!(status["status"]["phase"], "stopped");
        rimeflow_client_free(client);
    }

    #[test]
    fn client_ffi_persists_and_flushes_outbox_across_reload() {
        let alice_keys = crypto::generate_identity("Alice", Platform::Macos).expect("alice");
        let bob_keys = crypto::generate_identity("Bob", Platform::Android).expect("bob");
        let bob_cert = crypto::issue_member_cert(&alice_keys, "grp_outbox", &bob_keys.to_peer(), 1)
            .expect("cert");
        let alice_state = CString::new(
            json!({
                "server_url": "http://127.0.0.1:8787",
                "identity": alice_keys,
                "token": "tok_alice_outbox",
                "group_id": "grp_outbox",
                "group_owner": alice_keys.to_peer(),
                "peers": [
                    {
                        "device_id": bob_keys.device_id,
                        "display_name": "Bob",
                        "platform": "android",
                        "ed25519_public_key": bob_keys.ed25519_public_key,
                        "x25519_public_key": bob_keys.x25519_public_key,
                        "status": "active",
                        "member_cert": bob_cert
                    }
                ],
                "sync_clipboard": true,
                "auto_write": false
            })
            .to_string(),
        )
        .expect("state");

        let alice = rimeflow_client_new(alice_state.as_ptr());
        assert!(!alice.is_null());
        let text = CString::new("ffi-outbox-text").expect("text");
        let queued = take_json(rimeflow_client_queue_clipboard_send(
            alice,
            text.as_ptr(),
            1_000,
            std::ptr::null(),
        ));
        assert_eq!(queued["ok"], true);
        let msg_id = queued["items"][0]["message_id"]
            .as_str()
            .expect("message_id")
            .to_owned();

        let exported = take_json(rimeflow_client_export_state(alice));
        rimeflow_client_free(alice);

        let reloaded_json = CString::new(exported["state"].to_string()).expect("reloaded");
        let reloaded = rimeflow_client_new(reloaded_json.as_ptr());
        assert!(!reloaded.is_null());
        let flushed = take_json(rimeflow_client_prepare_outbox_flush(reloaded));
        assert_eq!(flushed["ok"], true);
        assert_eq!(flushed["items"].as_array().expect("items").len(), 1);
        assert_eq!(flushed["items"][0]["message_id"], msg_id);

        let msg_id_c = CString::new(msg_id).expect("id");
        let ok_body = CString::new(r#"{"server_sequence":1}"#).expect("body");
        let acked = take_json(rimeflow_client_apply_outbox_response(
            reloaded,
            msg_id_c.as_ptr(),
            200,
            ok_body.as_ptr(),
        ));
        assert_eq!(acked["ok"], true);
        assert_eq!(acked["outcome"]["removed"], true);
        assert_eq!(acked["status"]["pending_outbox_count"], 0);
        rimeflow_client_free(reloaded);
    }
}
