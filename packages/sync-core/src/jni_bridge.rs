use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jint, jlong, jstring};
use jni::JNIEnv;

use crate::ffi::{
    rimeflow_client_apply_ack, rimeflow_client_apply_devices, rimeflow_client_apply_join,
    rimeflow_client_apply_join_status, rimeflow_client_apply_outbox_response,
    rimeflow_client_apply_register, rimeflow_client_apply_revoke,
    rimeflow_client_apply_sync_status, rimeflow_client_export_state, rimeflow_client_free,
    rimeflow_client_handle_http_error, rimeflow_client_handle_ws_frame, rimeflow_client_new,
    rimeflow_client_parse_pairing_requests, rimeflow_client_prepare_ack,
    rimeflow_client_prepare_clipboard_send, rimeflow_client_prepare_confirm_request,
    rimeflow_client_prepare_create_invite, rimeflow_client_prepare_get_invite,
    rimeflow_client_prepare_join_invite, rimeflow_client_prepare_list_devices,
    rimeflow_client_prepare_list_pairing_requests, rimeflow_client_prepare_outbox_flush,
    rimeflow_client_prepare_pending, rimeflow_client_prepare_poll_join_status,
    rimeflow_client_prepare_register, rimeflow_client_prepare_revoke_device,
    rimeflow_client_prepare_sync_status, rimeflow_client_process_pending,
    rimeflow_client_queue_clipboard_send, rimeflow_client_record_remote_write,
    rimeflow_client_set_options, rimeflow_client_start, rimeflow_client_status,
    rimeflow_client_stop, rimeflow_client_ws_ack_frame, rimeflow_client_ws_disconnected,
    rimeflow_client_ws_pending_frame, rimeflow_client_ws_ping_frame, rimeflow_core_accept_invite,
    rimeflow_core_confirm_invite, rimeflow_core_create_invite, rimeflow_core_free_string,
    rimeflow_core_generate_identity, rimeflow_core_open_envelope, rimeflow_core_seal_envelope,
    rimeflow_core_verify_confirm, RimeFlowClient,
};

fn jstring_to_rust(env: &mut JNIEnv<'_>, value: &JString<'_>) -> Option<String> {
    env.get_string(value).ok().map(|text| text.into())
}

fn rust_to_jstring(env: &mut JNIEnv<'_>, value: &str) -> jstring {
    match env.new_string(value) {
        Ok(output) => output.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn cstring(value: &str) -> Option<CString> {
    CString::new(value).ok()
}

fn take_json(pointer: *mut c_char) -> String {
    if pointer.is_null() {
        return "{\"ok\":false,\"error\":\"ffi_null\"}".to_owned();
    }
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned();
    rimeflow_core_free_string(pointer);
    text
}

fn error_json(code: &str) -> String {
    format!("{{\"ok\":false,\"error\":\"{code}\"}}")
}

fn run_jni<F>(env: &mut JNIEnv<'_>, operation: F) -> jstring
where
    F: FnOnce(&mut JNIEnv<'_>) -> Option<String>,
{
    let result = catch_unwind(AssertUnwindSafe(|| operation(env)));
    let text = match result {
        Ok(Some(value)) => value,
        Ok(None) => error_json("invalid_argument"),
        Err(_) => error_json("internal_error"),
    };
    rust_to_jstring(env, &text)
}

fn client_ptr(handle: jlong) -> *mut RimeFlowClient {
    handle as usize as *mut RimeFlowClient
}

fn const_client_ptr(handle: jlong) -> *const RimeFlowClient {
    handle as usize as *const RimeFlowClient
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_generateIdentity(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    display_name: JString<'_>,
    platform: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let display_name = jstring_to_rust(env, &display_name)?;
        let platform = jstring_to_rust(env, &platform)?;
        let display_c = cstring(&display_name)?;
        let platform_c = cstring(&platform)?;
        Some(take_json(rimeflow_core_generate_identity(
            display_c.as_ptr(),
            platform_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_createInvite(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    identity_json: JString<'_>,
    now_unix_ms: jni::sys::jlong,
    ttl_ms: jni::sys::jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let identity = jstring_to_rust(env, &identity_json)?;
        let identity_c = cstring(&identity)?;
        Some(take_json(rimeflow_core_create_invite(
            identity_c.as_ptr(),
            now_unix_ms,
            ttl_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_acceptInvite(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    identity_json: JString<'_>,
    invite_id: JString<'_>,
    invite_payload: JString<'_>,
    now_unix_ms: jni::sys::jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let identity = jstring_to_rust(env, &identity_json)?;
        let invite_id = jstring_to_rust(env, &invite_id)?;
        let invite_payload = jstring_to_rust(env, &invite_payload)?;
        let identity_c = cstring(&identity)?;
        let invite_c = cstring(&invite_id)?;
        let payload_c = cstring(&invite_payload)?;
        Some(take_json(rimeflow_core_accept_invite(
            identity_c.as_ptr(),
            invite_c.as_ptr(),
            payload_c.as_ptr(),
            now_unix_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_confirmInvite(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    identity_json: JString<'_>,
    invite_id: JString<'_>,
    group_id: JString<'_>,
    join_payload: JString<'_>,
    now_unix_ms: jni::sys::jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let identity = jstring_to_rust(env, &identity_json)?;
        let invite_id = jstring_to_rust(env, &invite_id)?;
        let group_id = jstring_to_rust(env, &group_id)?;
        let join_payload = jstring_to_rust(env, &join_payload)?;
        let identity_c = cstring(&identity)?;
        let invite_c = cstring(&invite_id)?;
        let group_c = cstring(&group_id)?;
        let join_c = cstring(&join_payload)?;
        Some(take_json(rimeflow_core_confirm_invite(
            identity_c.as_ptr(),
            invite_c.as_ptr(),
            group_c.as_ptr(),
            join_c.as_ptr(),
            now_unix_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_verifyConfirm(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    invite_payload: JString<'_>,
    joiner_device_id: JString<'_>,
    confirm_payload: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let invite_payload = jstring_to_rust(env, &invite_payload)?;
        let joiner_device_id = jstring_to_rust(env, &joiner_device_id)?;
        let confirm_payload = jstring_to_rust(env, &confirm_payload)?;
        let payload_c = cstring(&invite_payload)?;
        let joiner_c = cstring(&joiner_device_id)?;
        let confirm_c = cstring(&confirm_payload)?;
        Some(take_json(rimeflow_core_verify_confirm(
            payload_c.as_ptr(),
            joiner_c.as_ptr(),
            confirm_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_sealEnvelope(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    identity_json: JString<'_>,
    peer_json: JString<'_>,
    group_id: JString<'_>,
    kind: JString<'_>,
    plaintext: JByteArray<'_>,
    now_unix_ms: jni::sys::jlong,
    ttl_ms: jni::sys::jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let identity = jstring_to_rust(env, &identity_json)?;
        let peer = jstring_to_rust(env, &peer_json)?;
        let group = jstring_to_rust(env, &group_id)?;
        let kind = jstring_to_rust(env, &kind)?;
        let plaintext = env.convert_byte_array(&plaintext).ok()?;
        let identity_c = cstring(&identity)?;
        let peer_c = cstring(&peer)?;
        let group_c = cstring(&group)?;
        let kind_c = cstring(&kind)?;
        Some(take_json(rimeflow_core_seal_envelope(
            identity_c.as_ptr(),
            peer_c.as_ptr(),
            group_c.as_ptr(),
            kind_c.as_ptr(),
            plaintext.as_ptr(),
            plaintext.len(),
            now_unix_ms,
            ttl_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_openEnvelope(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    identity_json: JString<'_>,
    sender_json: JString<'_>,
    envelope_json: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let identity = jstring_to_rust(env, &identity_json)?;
        let sender = jstring_to_rust(env, &sender_json)?;
        let envelope = jstring_to_rust(env, &envelope_json)?;
        let identity_c = cstring(&identity)?;
        let sender_c = cstring(&sender)?;
        let envelope_c = cstring(&envelope)?;
        Some(take_json(rimeflow_core_open_envelope(
            identity_c.as_ptr(),
            sender_c.as_ptr(),
            envelope_c.as_ptr(),
        )))
    })
}

// ---------------------------------------------------------------------------
// Stateful client handle (mirrors rimeflow_client_* in the C ABI).
// Every method returns the same JSON envelope as the C function.
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientNew(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    state_json: JString<'_>,
) -> jlong {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let state = jstring_to_rust(&mut env, &state_json)?;
        let state_c = cstring(&state)?;
        let pointer = rimeflow_client_new(state_c.as_ptr());
        if pointer.is_null() {
            Some(0i64)
        } else {
            Some(pointer as usize as i64)
        }
    }));
    result.ok().flatten().unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientFree(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        rimeflow_client_free(client_ptr(handle));
    }));
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientExportState(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_export_state(const_client_ptr(
            handle,
        ))))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientStatus(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_status(const_client_ptr(handle))))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientSetOptions(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    sync_clipboard: jint,
    auto_write: jint,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_set_options(
            client_ptr(handle),
            sync_clipboard,
            auto_write,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientStart(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_start(client_ptr(handle))))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientStop(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_stop(client_ptr(handle))))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientWsDisconnected(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_ws_disconnected(client_ptr(
            handle,
        ))))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientHandleWsFrame(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    frame_json: JString<'_>,
    now_unix_ms: jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let frame = jstring_to_rust(env, &frame_json)?;
        let frame_c = cstring(&frame)?;
        Some(take_json(rimeflow_client_handle_ws_frame(
            client_ptr(handle),
            frame_c.as_ptr(),
            now_unix_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientWsAckFrame(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    server_sequence: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_ws_ack_frame(
            const_client_ptr(handle),
            server_sequence as u64,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientWsPendingFrame(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    after: jlong,
    limit: jint,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_ws_pending_frame(
            const_client_ptr(handle),
            after as u64,
            limit as u32,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientWsPingFrame(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_ws_ping_frame(const_client_ptr(
            handle,
        ))))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientHandleHttpError(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    status: jint,
    error_code: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let code = jstring_to_rust(env, &error_code)?;
        let code_c = cstring(&code)?;
        Some(take_json(rimeflow_client_handle_http_error(
            client_ptr(handle),
            status as u16,
            code_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientRecordRemoteWrite(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    text: JString<'_>,
    now_unix_ms: jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let text = jstring_to_rust(env, &text)?;
        let text_c = cstring(&text)?;
        Some(take_json(rimeflow_client_record_remote_write(
            client_ptr(handle),
            text_c.as_ptr(),
            now_unix_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareClipboardSend(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    text: JString<'_>,
    now_unix_ms: jlong,
    source_app: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let text = jstring_to_rust(env, &text)?;
        let source_app = jstring_to_rust(env, &source_app)?;
        let text_c = cstring(&text)?;
        let source_c = cstring(&source_app)?;
        Some(take_json(rimeflow_client_prepare_clipboard_send(
            client_ptr(handle),
            text_c.as_ptr(),
            now_unix_ms,
            source_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareRegister(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    server_url: JString<'_>,
    display_name: JString<'_>,
    platform: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let server_url = jstring_to_rust(env, &server_url)?;
        let display_name = jstring_to_rust(env, &display_name)?;
        let platform = jstring_to_rust(env, &platform)?;
        let server_c = cstring(&server_url)?;
        let name_c = cstring(&display_name)?;
        let platform_c = cstring(&platform)?;
        Some(take_json(rimeflow_client_prepare_register(
            client_ptr(handle),
            server_c.as_ptr(),
            name_c.as_ptr(),
            platform_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplyRegister(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    identity_json: JString<'_>,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let identity = jstring_to_rust(env, &identity_json)?;
        let body = jstring_to_rust(env, &body)?;
        let identity_c = cstring(&identity)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_register(
            client_ptr(handle),
            identity_c.as_ptr(),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareCreateInvite(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    now_unix_ms: jlong,
    ttl_ms: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_prepare_create_invite(
            const_client_ptr(handle),
            now_unix_ms,
            ttl_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareGetInvite(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    invite_id: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let invite_id = jstring_to_rust(env, &invite_id)?;
        let invite_c = cstring(&invite_id)?;
        Some(take_json(rimeflow_client_prepare_get_invite(
            const_client_ptr(handle),
            invite_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareJoinInvite(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    server_url: JString<'_>,
    identity_json: JString<'_>,
    invite_id: JString<'_>,
    invite_secret: JString<'_>,
    invite_payload: JString<'_>,
    now_unix_ms: jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let server_url = jstring_to_rust(env, &server_url)?;
        let identity = jstring_to_rust(env, &identity_json)?;
        let invite_id = jstring_to_rust(env, &invite_id)?;
        let invite_secret = jstring_to_rust(env, &invite_secret)?;
        let invite_payload = jstring_to_rust(env, &invite_payload)?;
        let server_c = cstring(&server_url)?;
        let identity_c = cstring(&identity)?;
        let invite_c = cstring(&invite_id)?;
        let secret_c = cstring(&invite_secret)?;
        let payload_c = cstring(&invite_payload)?;
        Some(take_json(rimeflow_client_prepare_join_invite(
            client_ptr(handle),
            server_c.as_ptr(),
            identity_c.as_ptr(),
            invite_c.as_ptr(),
            secret_c.as_ptr(),
            payload_c.as_ptr(),
            now_unix_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplyJoin(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    invite_id: JString<'_>,
    invite_payload: JString<'_>,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let invite_id = jstring_to_rust(env, &invite_id)?;
        let invite_payload = jstring_to_rust(env, &invite_payload)?;
        let body = jstring_to_rust(env, &body)?;
        let invite_c = cstring(&invite_id)?;
        let payload_c = cstring(&invite_payload)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_join(
            const_client_ptr(handle),
            invite_c.as_ptr(),
            payload_c.as_ptr(),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPreparePollJoinStatus(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    attempt_json: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let attempt = jstring_to_rust(env, &attempt_json)?;
        let attempt_c = cstring(&attempt)?;
        Some(take_json(rimeflow_client_prepare_poll_join_status(
            const_client_ptr(handle),
            attempt_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplyJoinStatus(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    attempt_json: JString<'_>,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let attempt = jstring_to_rust(env, &attempt_json)?;
        let body = jstring_to_rust(env, &body)?;
        let attempt_c = cstring(&attempt)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_join_status(
            client_ptr(handle),
            attempt_c.as_ptr(),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareListPairingRequests(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    invite_id: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let invite_id = jstring_to_rust(env, &invite_id)?;
        let invite_c = cstring(&invite_id)?;
        Some(take_json(rimeflow_client_prepare_list_pairing_requests(
            const_client_ptr(handle),
            invite_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientParsePairingRequests(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let body = jstring_to_rust(env, &body)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_parse_pairing_requests(
            client_ptr(handle),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareConfirmRequest(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    invite_id: JString<'_>,
    request_id: JString<'_>,
    join_payload: JString<'_>,
    now_unix_ms: jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let invite_id = jstring_to_rust(env, &invite_id)?;
        let request_id = jstring_to_rust(env, &request_id)?;
        let join_payload = jstring_to_rust(env, &join_payload)?;
        let invite_c = cstring(&invite_id)?;
        let request_c = cstring(&request_id)?;
        let payload_c = cstring(&join_payload)?;
        Some(take_json(rimeflow_client_prepare_confirm_request(
            const_client_ptr(handle),
            invite_c.as_ptr(),
            request_c.as_ptr(),
            payload_c.as_ptr(),
            now_unix_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareListDevices(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_prepare_list_devices(
            const_client_ptr(handle),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplyDevices(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let body = jstring_to_rust(env, &body)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_devices(
            client_ptr(handle),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareRevokeDevice(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    target_device_id: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let target = jstring_to_rust(env, &target_device_id)?;
        let target_c = cstring(&target)?;
        Some(take_json(rimeflow_client_prepare_revoke_device(
            const_client_ptr(handle),
            target_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplyRevoke(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    target_device_id: JString<'_>,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let target = jstring_to_rust(env, &target_device_id)?;
        let body = jstring_to_rust(env, &body)?;
        let target_c = cstring(&target)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_revoke(
            client_ptr(handle),
            target_c.as_ptr(),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPreparePending(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    limit: jint,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_prepare_pending(
            const_client_ptr(handle),
            limit as u32,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientProcessPending(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    status: jint,
    body: JString<'_>,
    now_unix_ms: jlong,
) -> jstring {
    run_jni(&mut env, |env| {
        let body = jstring_to_rust(env, &body)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_process_pending(
            client_ptr(handle),
            status as u16,
            body_c.as_ptr(),
            now_unix_ms,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareAck(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    server_sequence: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_prepare_ack(
            const_client_ptr(handle),
            server_sequence as u64,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplyAck(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let body = jstring_to_rust(env, &body)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_ack(
            client_ptr(handle),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareSyncStatus(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_prepare_sync_status(
            const_client_ptr(handle),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplySyncStatus(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let body = jstring_to_rust(env, &body)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_sync_status(
            client_ptr(handle),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientQueueClipboardSend(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    text: JString<'_>,
    now_unix_ms: jlong,
    source_app: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let text = jstring_to_rust(env, &text)?;
        let source_app = jstring_to_rust(env, &source_app)?;
        let text_c = cstring(&text)?;
        let source_c = cstring(&source_app)?;
        Some(take_json(rimeflow_client_queue_clipboard_send(
            client_ptr(handle),
            text_c.as_ptr(),
            now_unix_ms,
            source_c.as_ptr(),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientPrepareOutboxFlush(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jstring {
    run_jni(&mut env, |_env| {
        Some(take_json(rimeflow_client_prepare_outbox_flush(
            const_client_ptr(handle),
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_osfans_trime_rimeflow_RimeFlowNative_clientApplyOutboxResponse(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    message_id: JString<'_>,
    status: jint,
    body: JString<'_>,
) -> jstring {
    run_jni(&mut env, |env| {
        let message_id = jstring_to_rust(env, &message_id)?;
        let body = jstring_to_rust(env, &body)?;
        let message_id_c = cstring(&message_id)?;
        let body_c = cstring(&body)?;
        Some(take_json(rimeflow_client_apply_outbox_response(
            client_ptr(handle),
            message_id_c.as_ptr(),
            status as u16,
            body_c.as_ptr(),
        )))
    })
}
