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
    DirectSignal,
    DirectEndpoint,
    GroupRoster,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

impl MessageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PairingInvite => "pairing_invite",
            Self::PairingAccept => "pairing_accept",
            Self::PairingConfirm => "pairing_confirm",
            Self::Clipboard => "clipboard",
            Self::DictionaryRevision => "dictionary_revision",
            Self::Ack => "ack",
            Self::Keepalive => "keepalive",
            Self::DirectSignal => "direct_signal",
            Self::DirectEndpoint => "direct_endpoint",
            Self::GroupRoster => "group_roster",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pairing_invite" => Some(Self::PairingInvite),
            "pairing_accept" => Some(Self::PairingAccept),
            "pairing_confirm" => Some(Self::PairingConfirm),
            "clipboard" => Some(Self::Clipboard),
            "dictionary_revision" => Some(Self::DictionaryRevision),
            "ack" => Some(Self::Ack),
            "keepalive" => Some(Self::Keepalive),
            "direct_signal" => Some(Self::DirectSignal),
            "direct_endpoint" => Some(Self::DirectEndpoint),
            "group_roster" => Some(Self::GroupRoster),
            _ => None,
        }
    }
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

impl Platform {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "windows" => Some(Self::Windows),
            "macos" => Some(Self::Macos),
            "android" => Some(Self::Android),
            "ios" => Some(Self::Ios),
            "other" => Some(Self::Other),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Macos => "macos",
            Self::Android => "android",
            Self::Ios => "ios",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingInvitePayload {
    pub version: u16,
    pub invite_id: String,
    pub inviter_device_id: String,
    pub inviter_display_name: String,
    pub inviter_platform: Platform,
    pub inviter_ed25519_public_key: String,
    pub inviter_x25519_public_key: String,
    pub created_at_unix_ms: i64,
    pub expires_at_unix_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingJoinPayload {
    pub version: u16,
    pub invite_id: String,
    pub joiner_device_id: String,
    pub joiner_display_name: String,
    pub joiner_platform: Platform,
    pub joiner_ed25519_public_key: String,
    pub joiner_x25519_public_key: String,
    pub nonce: String,
    pub sent_at_unix_ms: i64,
    pub signature: String,
}

impl PairingJoinPayload {
    pub fn transcript(&self) -> String {
        format!(
            "rimeflow-pair-join-v1\n{}\n{}\n{}\n{}\n{}\n{}",
            self.invite_id,
            self.joiner_device_id,
            self.joiner_ed25519_public_key,
            self.joiner_x25519_public_key,
            self.nonce,
            self.sent_at_unix_ms
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingConfirmPayload {
    pub version: u16,
    pub invite_id: String,
    pub group_id: String,
    pub inviter_device_id: String,
    pub joiner_device_id: String,
    pub inviter_ed25519_public_key: String,
    pub inviter_x25519_public_key: String,
    pub confirmed_at_unix_ms: i64,
    pub signature: String,
}

impl PairingConfirmPayload {
    pub fn transcript(&self) -> String {
        format!(
            "rimeflow-pair-confirm-v1\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.invite_id,
            self.group_id,
            self.inviter_device_id,
            self.joiner_device_id,
            self.inviter_ed25519_public_key,
            self.inviter_x25519_public_key,
            self.confirmed_at_unix_ms
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberCertificate {
    pub version: u16,
    pub group_id: String,
    pub owner_device_id: String,
    pub device_id: String,
    pub ed25519_public_key: String,
    pub x25519_public_key: String,
    pub issued_at_unix_ms: i64,
    pub signature: String,
}

impl MemberCertificate {
    pub fn transcript(&self) -> String {
        format!(
            "rimeflow-member-cert-v1\n{}\n{}\n{}\n{}\n{}\n{}",
            self.group_id,
            self.owner_device_id,
            self.device_id,
            self.ed25519_public_key,
            self.x25519_public_key,
            self.issued_at_unix_ms
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardPayload {
    pub version: u16,
    pub content_type: ClipboardContentType,
    pub text: String,
    pub digest_sha256: String,
    pub byte_len: u64,
    pub copied_at_unix_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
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
