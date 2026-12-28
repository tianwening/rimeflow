mod crypto;
mod ffi;
#[cfg(target_os = "android")]
mod jni_bridge;
mod state;

pub use crypto::{
    accept_invite, confirm_invite, create_invite, envelope_associated_data, generate_identity,
    invite_hash, open_envelope, pairwise_key, seal_envelope, verify_confirm, CryptoError,
    CryptoProvider, IdentityKeys, InviteBundle, PeerPublic, SealParams, SealedPayload,
    VerifiedConfirm, CIPHER_SUITE,
};
pub use rimeflow_protocol as protocol;
pub use state::{Core, CoreConfig, CoreError, DeviceIdentity, SyncPhase, SyncSnapshot};

pub const PROTOCOL_VERSION: u16 = rimeflow_protocol::PROTOCOL_VERSION;
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
