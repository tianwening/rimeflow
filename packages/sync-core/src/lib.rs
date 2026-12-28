mod crypto;
mod ffi;
mod state;

pub use crypto::{CryptoError, CryptoProvider, SealedPayload};
pub use rimeflow_protocol as protocol;
pub use state::{Core, CoreConfig, CoreError, DeviceIdentity, SyncPhase, SyncSnapshot};

pub const PROTOCOL_VERSION: u16 = rimeflow_protocol::PROTOCOL_VERSION;
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
