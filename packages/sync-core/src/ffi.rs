use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use rimeflow_protocol::{Envelope, MessageKind, Platform};
use serde_json::{json, Value};

use crate::crypto::{self, CryptoError, IdentityKeys, PeerPublic, SealParams};

static CORE_VERSION: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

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
}
