use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;

use crate::ffi::{
    rimeflow_core_accept_invite, rimeflow_core_confirm_invite, rimeflow_core_create_invite,
    rimeflow_core_free_string, rimeflow_core_generate_identity, rimeflow_core_open_envelope,
    rimeflow_core_seal_envelope, rimeflow_core_verify_confirm,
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
