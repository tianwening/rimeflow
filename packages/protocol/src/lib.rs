use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    PairingInvite,
    PairingAccept,
    PairingConfirm,
    Clipboard,
    DictionaryRevision,
    Ack,
    Keepalive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedBody {
    pub cipher_suite: String,
    pub nonce: String,
    pub ciphertext: String,
    pub associated_data: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    pub protocol_version: u16,
    pub message_id: String,
    pub kind: MessageKind,
    pub sender_device_id: String,
    pub recipient_device_id: Option<String>,
    pub device_group_id: Option<String>,
    pub sent_at_unix_ms: i64,
    pub expires_at_unix_ms: Option<i64>,
    pub body: EncryptedBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardContentType {
    TextPlain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardMetadata {
    pub content_type: ClipboardContentType,
    pub digest_sha256: String,
    pub byte_len: u64,
    pub source_app: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RimeDatasetKind {
    UserDb,
    Config,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RimeSyncMetadata {
    pub dataset_kind: RimeDatasetKind,
    pub dataset_name: String,
    pub device_installation_id: String,
    pub revision: String,
    pub tick: Option<u64>,
    pub byte_len: u64,
    pub digest_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Windows,
    Macos,
    Android,
    Ios,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientHello {
    pub protocol_version: u16,
    pub client_name: String,
    pub client_version: String,
    pub platform: Platform,
    pub capabilities: Vec<String>,
}

impl ClientHello {
    pub fn phase0(
        client_name: impl Into<String>,
        client_version: impl Into<String>,
        platform: Platform,
    ) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            client_name: client_name.into(),
            client_version: client_version.into(),
            platform,
            capabilities: Vec::new(),
        }
    }
}
