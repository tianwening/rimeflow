mod client;
mod crypto;
mod direct;
mod direct_node;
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
pub use direct::{
    decode_frame, encode_frame, issue_group_roster, read_frame, write_frame, DirectError,
    DirectFrame, DirectSession, GroupRoster, GroupRosterPayload, RosterApply, RosterStore,
    CAP_DIRECT_V1, CAP_GROUP_ROSTER_V1, DIRECT_ALPN, DIRECT_CAPABILITIES, DIRECT_PROTOCOL_VERSION,
    MAX_DIRECT_CAPABILITIES, MAX_DIRECT_FRAME_BYTES, MAX_DIRECT_ROSTER_BYTES,
    MAX_DIRECT_ROSTER_MEMBERS,
};
pub use direct_node::{DirectRuntime, DEFAULT_DIRECT_DISCOVERY_PORT, DEFAULT_DIRECT_TCP_PORT};
pub use rimeflow_protocol as protocol;
pub use state::{Core, CoreConfig, CoreError, DeviceIdentity, SyncPhase, SyncSnapshot};

pub const PROTOCOL_VERSION: u16 = rimeflow_protocol::PROTOCOL_VERSION;
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
