mod client;
mod crypto;
mod ffi;
#[cfg(target_os = "android")]
mod jni_bridge;
mod state;

pub use client::{
    build_clipboard_payload, derive_ws_url, normalize_server_url, reconnect_delay_ms, ClientError,
    ClientState, ClientStatus, HttpMethod, HttpRequest, HttpResponse, HttpTransport,
    IncomingClipboard, JoinAttempt, JoinPollOutcome, OutboxAckOutcome, OutboxItem, OutboxRequest,
    PairingRequestSummary, PeerRecord, StdHttpTransport, SyncClient, SyncSession, WsAction,
    DEFAULT_DEDUP_CAPACITY, DEFAULT_HTTP_TIMEOUT_SECS, DEFAULT_LOCAL_DEBOUNCE_MS,
    DEFAULT_REMOTE_IGNORE_TTL_MS, MAX_CLIPBOARD_TEXT_BYTES, MAX_OUTBOX_CAPACITY,
    MAX_RECONNECT_DELAY_MS, PENDING_BATCH_LIMIT, PERSISTED_DEDUP_CAPACITY,
};
pub use crypto::{
    accept_invite, confirm_invite, create_invite, derive_device_id, envelope_associated_data,
    generate_identity, invite_hash, issue_member_cert, open_envelope, pairwise_key, seal_envelope,
    verify_confirm, verify_member_cert, CryptoError, CryptoProvider, IdentityKeys, InviteBundle,
    PeerPublic, SealParams, SealedPayload, VerifiedConfirm, CIPHER_SUITE,
};
pub use rimeflow_protocol as protocol;
pub use state::{Core, CoreConfig, CoreError, DeviceIdentity, SyncPhase, SyncSnapshot};

pub const PROTOCOL_VERSION: u16 = rimeflow_protocol::PROTOCOL_VERSION;
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
