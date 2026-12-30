use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use rimeflow_protocol::{
    ClipboardContentType, ClipboardPayload, Envelope, MessageKind, Platform, PROTOCOL_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::crypto::{
    self, CryptoError, IdentityKeys, InviteBundle, PeerPublic, SealParams, VerifiedConfirm,
};
use crate::state::SyncPhase;

pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 64 * 1024;
pub const DEFAULT_DEDUP_CAPACITY: usize = 512;
pub const PERSISTED_DEDUP_CAPACITY: usize = 128;
pub const MAX_OUTBOX_CAPACITY: usize = 64;
pub const PENDING_BATCH_LIMIT: u32 = 100;
pub const DEFAULT_LOCAL_DEBOUNCE_MS: i64 = 1_500;
pub const DEFAULT_REMOTE_IGNORE_TTL_MS: i64 = 10_000;
pub const MAX_RECONNECT_DELAY_MS: u64 = 60_000;
pub const DEFAULT_HTTP_TIMEOUT_SECS: u64 = 15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientError {
    NotConfigured(&'static str),
    InvalidState(&'static str),
    InvalidUrl(&'static str),
    InvalidResponse(&'static str),
    AuthRevoked(String),
    MessageTooLarge,
    NoActivePeers,
    Transport(String),
    Http { status: u16, code: String },
    Crypto(CryptoError),
}

impl ClientError {
    pub fn as_code(&self) -> &str {
        match self {
            Self::NotConfigured(_) => "not_configured",
            Self::InvalidState(_) => "invalid_state",
            Self::InvalidUrl(_) => "invalid_url",
            Self::InvalidResponse(_) => "invalid_response",
            Self::AuthRevoked(_) => "auth_revoked",
            Self::MessageTooLarge => "message_too_large",
            Self::NoActivePeers => "no_active_peers",
            Self::Transport(_) => "transport_error",
            Self::Http { code, .. } => code.as_str(),
            Self::Crypto(error) => error.as_code(),
        }
    }
}

impl fmt::Display for ClientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConfigured(message) => write!(formatter, "not_configured: {message}"),
            Self::InvalidState(message) => write!(formatter, "invalid_state: {message}"),
            Self::InvalidUrl(message) => write!(formatter, "invalid_url: {message}"),
            Self::InvalidResponse(message) => write!(formatter, "invalid_response: {message}"),
            Self::AuthRevoked(code) => write!(formatter, "auth_revoked: {code}"),
            Self::MessageTooLarge => formatter.write_str("message_too_large"),
            Self::NoActivePeers => formatter.write_str("no_active_peers"),
            Self::Transport(message) => write!(formatter, "transport_error: {message}"),
            Self::Http { status, code } => write!(formatter, "HTTP {status}: {code}"),
            Self::Crypto(error) => write!(formatter, "crypto_error: {}", error.as_code()),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<CryptoError> for ClientError {
    fn from(value: CryptoError) -> Self {
        Self::Crypto(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
    Patch,
    Delete,
}

impl HttpMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub path: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("header_count", &self.headers.len())
            .field("has_body", &self.body.is_some())
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

impl HttpResponse {
    pub fn parse_json(&self) -> Value {
        if self.body.trim().is_empty() {
            return json!({});
        }
        serde_json::from_str(&self.body).unwrap_or_else(|_| json!({ "error": "invalid_response" }))
    }

    pub fn error_code(&self) -> String {
        self.parse_json()
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("request_failed")
            .to_owned()
    }
}

pub trait HttpTransport {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, ClientError>;
}

#[derive(Debug, Clone)]
pub struct StdHttpTransport {
    timeout: Duration,
}

impl Default for StdHttpTransport {
    fn default() -> Self {
        Self::new(Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECS))
    }
}

impl StdHttpTransport {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl HttpTransport for StdHttpTransport {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, ClientError> {
        let authority_and_path = request
            .url
            .strip_prefix("http://")
            .ok_or(ClientError::InvalidUrl(
            "StdHttpTransport supports http:// only; use native URLSession/WinHTTP for https://",
        ))?;
        let (host_port, target) = match authority_and_path.find('/') {
            Some(index) => (&authority_and_path[..index], &authority_and_path[index..]),
            None => (authority_and_path, "/"),
        };
        if host_port.is_empty() || host_port.contains(['\r', '\n', ' ']) {
            return Err(ClientError::InvalidUrl("invalid host"));
        }
        let address = if host_port.starts_with('[') {
            if host_port.contains("]:") {
                host_port.to_owned()
            } else {
                format!("{host_port}:80")
            }
        } else if host_port.contains(':') {
            host_port.to_owned()
        } else {
            format!("{host_port}:80")
        };
        let socket_addr = address
            .to_socket_addrs()
            .map_err(|error| ClientError::Transport(error.to_string()))?
            .next()
            .ok_or_else(|| ClientError::Transport("cannot resolve server address".to_owned()))?;
        let mut stream = TcpStream::connect_timeout(&socket_addr, self.timeout)
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        stream
            .set_read_timeout(Some(self.timeout))
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        stream
            .set_write_timeout(Some(self.timeout))
            .map_err(|error| ClientError::Transport(error.to_string()))?;

        let body_bytes = request.body.as_deref().unwrap_or("").as_bytes();
        let mut head = format!(
            "{} {} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\n",
            request.method.as_str(),
            target
        );
        let mut has_accept = false;
        let mut has_content_type = false;
        for (name, value) in &request.headers {
            if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
                return Err(ClientError::InvalidState("invalid HTTP header"));
            }
            if name.eq_ignore_ascii_case("accept") {
                has_accept = true;
            }
            if name.eq_ignore_ascii_case("content-type") {
                has_content_type = true;
            }
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if !has_accept {
            head.push_str("Accept: application/json\r\n");
        }
        if request.body.is_some() {
            if !has_content_type {
                head.push_str("Content-Type: application/json; charset=utf-8\r\n");
            }
            head.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
        }
        head.push_str("\r\n");

        stream
            .write_all(head.as_bytes())
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        if !body_bytes.is_empty() {
            stream
                .write_all(body_bytes)
                .map_err(|error| ClientError::Transport(error.to_string()))?;
        }
        let mut raw = Vec::new();
        stream
            .read_to_end(&mut raw)
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        parse_http_response(&raw)
    }
}

fn parse_http_response(raw: &[u8]) -> Result<HttpResponse, ClientError> {
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or(ClientError::InvalidResponse(
            "missing HTTP header terminator",
        ))?;
    let header_text = String::from_utf8_lossy(&raw[..split]);
    let status = header_text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or(ClientError::InvalidResponse("malformed HTTP status line"))?;
    let is_chunked = header_text.lines().skip(1).any(|line| {
        line.split_once(':').is_some_and(|(name, value)| {
            name.trim().eq_ignore_ascii_case("transfer-encoding")
                && value.to_ascii_lowercase().contains("chunked")
        })
    });
    let raw_body = &raw[split + 4..];
    let body_bytes = if is_chunked {
        decode_chunked_body(raw_body)?
    } else {
        raw_body.to_vec()
    };
    let body = String::from_utf8(body_bytes)
        .map_err(|_| ClientError::InvalidResponse("HTTP body is not valid UTF-8"))?;
    Ok(HttpResponse { status, body })
}

fn decode_chunked_body(mut input: &[u8]) -> Result<Vec<u8>, ClientError> {
    let mut output = Vec::new();
    loop {
        let line_end = input
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or(ClientError::InvalidResponse("truncated chunk header"))?;
        let size_text = std::str::from_utf8(&input[..line_end])
            .map_err(|_| ClientError::InvalidResponse("invalid chunk size encoding"))?;
        let size_hex = size_text.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16)
            .map_err(|_| ClientError::InvalidResponse("invalid chunk size"))?;
        input = &input[line_end + 2..];
        if size == 0 {
            break;
        }
        if input.len() < size + 2 {
            return Err(ClientError::InvalidResponse("truncated chunk payload"));
        }
        output.extend_from_slice(&input[..size]);
        if &input[size..size + 2] != b"\r\n" {
            return Err(ClientError::InvalidResponse("missing chunk terminator"));
        }
        input = &input[size + 2..];
    }
    Ok(output)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerRecord {
    pub device_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub platform: String,
    pub ed25519_public_key: String,
    pub x25519_public_key: String,
    #[serde(default = "default_active_status")]
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_cert: Option<String>,
}

fn default_active_status() -> String {
    "active".to_owned()
}

impl PeerRecord {
    pub fn to_peer_public(&self) -> PeerPublic {
        PeerPublic {
            device_id: self.device_id.clone(),
            ed25519_public_key: self.ed25519_public_key.clone(),
            x25519_public_key: self.x25519_public_key.clone(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == "active"
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ClientState {
    #[serde(default)]
    pub server_url: String,
    #[serde(default)]
    pub identity: Option<IdentityKeys>,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub group_id: String,
    #[serde(default)]
    pub peers: Vec<PeerRecord>,
    /// Group owner public keys pinned via registration or out-of-band pairing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_owner: Option<PeerPublic>,
    #[serde(default)]
    pub cursor: u64,
    #[serde(default = "default_group_epoch")]
    pub group_epoch: u64,
    #[serde(default = "default_true")]
    pub sync_clipboard: bool,
    #[serde(default)]
    pub auto_write: bool,
    #[serde(default)]
    pub last_clipboard_at_unix_ms: i64,
    #[serde(default)]
    pub recent_message_ids: Vec<String>,
    #[serde(default)]
    pub pending_outbox: Vec<OutboxItem>,
}

fn default_group_epoch() -> u64 {
    1
}

fn default_true() -> bool {
    true
}

impl Default for ClientState {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            identity: None,
            token: String::new(),
            group_id: String::new(),
            peers: Vec::new(),
            group_owner: None,
            cursor: 0,
            group_epoch: 1,
            sync_clipboard: true,
            auto_write: false,
            last_clipboard_at_unix_ms: 0,
            recent_message_ids: Vec::new(),
            pending_outbox: Vec::new(),
        }
    }
}

impl fmt::Debug for ClientState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClientState")
            .field("server_url", &self.server_url)
            .field(
                "device_id",
                &self.identity.as_ref().map(|identity| &identity.device_id),
            )
            .field("has_token", &!self.token.is_empty())
            .field("group_id", &self.group_id)
            .field("peer_count", &self.peers.len())
            .field("cursor", &self.cursor)
            .field("group_epoch", &self.group_epoch)
            .field("sync_clipboard", &self.sync_clipboard)
            .field("auto_write", &self.auto_write)
            .field("last_clipboard_at_unix_ms", &self.last_clipboard_at_unix_ms)
            .field("recent_message_id_count", &self.recent_message_ids.len())
            .field("pending_outbox_count", &self.pending_outbox.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxItem {
    pub message_id: String,
    pub queued_at_unix_ms: i64,
    pub envelope: Envelope,
}

impl fmt::Debug for OutboxItem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OutboxItem")
            .field("message_id", &self.message_id)
            .field("queued_at_unix_ms", &self.queued_at_unix_ms)
            .field("recipient_device_id", &self.envelope.recipient_device_id)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxRequest {
    pub message_id: String,
    pub request: HttpRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxAckOutcome {
    pub removed: bool,
    pub retryable: bool,
    pub status: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomingClipboard {
    pub server_sequence: u64,
    pub message_id: String,
    pub sender_device_id: String,
    pub sender_display_name: String,
    pub payload: ClipboardPayload,
    pub should_auto_write: bool,
}

impl fmt::Debug for IncomingClipboard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("IncomingClipboard")
            .field("server_sequence", &self.server_sequence)
            .field("message_id", &self.message_id)
            .field("sender_device_id", &self.sender_device_id)
            .field("byte_len", &self.payload.byte_len)
            .field("should_auto_write", &self.should_auto_write)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum WsAction {
    SendFrame { json: String },
    FetchPending { after: u64, limit: u32 },
    RefreshPeers,
    EmitClipboard(IncomingClipboard),
    Ack { server_sequence: u64 },
    FatalAuth { code: String },
    Close { code: u16, reason: String },
    ScheduleReconnect { delay_ms: u64 },
    ServerError { code: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientStatus {
    pub phase: &'static str,
    pub server_url: String,
    pub device_id: Option<String>,
    pub group_id: String,
    pub peer_count: usize,
    pub cursor: u64,
    pub group_epoch: u64,
    pub fatal_auth_error: bool,
    pub reconnect_attempt: u32,
    pub sync_clipboard: bool,
    pub auto_write: bool,
    pub ws_url: Option<String>,
    pub pending_outbox_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingRequestSummary {
    pub request_id: String,
    pub device_id: String,
    pub display_name: String,
    pub platform: String,
    pub join_payload: String,
    pub expires_at: i64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct JoinAttempt {
    pub invite_id: String,
    pub invite_payload: String,
    pub request_id: String,
    pub request_secret: String,
    pub expires_at: i64,
}

impl fmt::Debug for JoinAttempt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("JoinAttempt")
            .field("invite_id", &self.invite_id)
            .field("request_id", &self.request_id)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum JoinPollOutcome {
    Pending {
        expires_at: Option<i64>,
    },
    Rejected,
    Expired,
    Confirmed {
        device_id: String,
        group_id: String,
        verified: VerifiedConfirm,
    },
}

struct MessageDedup {
    capacity: usize,
    order: VecDeque<String>,
    seen: HashSet<String>,
}

impl MessageDedup {
    fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            order: VecDeque::new(),
            seen: HashSet::new(),
        }
    }

    fn contains(&self, message_id: &str) -> bool {
        self.seen.contains(message_id)
    }

    fn record(&mut self, message_id: String) -> bool {
        if self.seen.contains(&message_id) {
            return false;
        }
        if self.order.len() >= self.capacity {
            if let Some(evicted) = self.order.pop_front() {
                self.seen.remove(&evicted);
            }
        }
        self.seen.insert(message_id.clone());
        self.order.push_back(message_id);
        true
    }
}

pub fn normalize_server_url(raw: &str) -> Result<String, ClientError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.contains(['\r', '\n', ' ']) {
        return Err(ClientError::InvalidUrl("server URL is empty or invalid"));
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or(ClientError::InvalidUrl(
            "server URL must start with http:// or https://",
        ))?;
    if rest.is_empty() || rest.starts_with('/') {
        return Err(ClientError::InvalidUrl("server URL is missing host"));
    }
    Ok(trimmed.to_owned())
}

pub fn derive_ws_url(server_url: &str) -> Result<String, ClientError> {
    let normalized = normalize_server_url(server_url)?;
    if let Some(rest) = normalized.strip_prefix("https://") {
        Ok(format!("wss://{rest}/ws"))
    } else if let Some(rest) = normalized.strip_prefix("http://") {
        Ok(format!("ws://{rest}/ws"))
    } else {
        Err(ClientError::InvalidUrl("unsupported URL scheme"))
    }
}

pub fn reconnect_delay_ms(attempt: u32) -> u64 {
    let exponent = attempt.min(6);
    let delay = 1_000_u64.saturating_mul(1_u64 << exponent);
    delay.min(MAX_RECONNECT_DELAY_MS)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn phase_name(phase: SyncPhase) -> &'static str {
    match phase {
        SyncPhase::Stopped => "stopped",
        SyncPhase::Disconnected => "disconnected",
        SyncPhase::Connecting => "connecting",
        SyncPhase::Ready => "ready",
        SyncPhase::Backoff => "backoff",
        SyncPhase::Error => "error",
    }
}

fn is_auth_error(status: u16, code: &str) -> bool {
    status == 401 || matches!(code, "unauthorized_device" | "device_revoked")
}

pub fn build_clipboard_payload(
    text: &str,
    copied_at_unix_ms: i64,
    source_app: Option<String>,
) -> Result<ClipboardPayload, ClientError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(ClientError::InvalidState("clipboard text is empty"));
    }
    if bytes.len() > MAX_CLIPBOARD_TEXT_BYTES {
        return Err(ClientError::MessageTooLarge);
    }
    Ok(ClipboardPayload {
        version: PROTOCOL_VERSION,
        content_type: ClipboardContentType::TextPlain,
        text: text.to_owned(),
        digest_sha256: sha256_hex(bytes),
        byte_len: bytes.len() as u64,
        copied_at_unix_ms,
        source_app,
    })
}

pub struct SyncClient {
    state: ClientState,
    phase: SyncPhase,
    fatal_auth_error: bool,
    reconnect_attempt: u32,
    dedup: MessageDedup,
    ignore_remote: Option<(String, i64)>,
    last_local: Option<(String, i64)>,
    pending_catchup_in_flight: bool,
    deferred_ack_sequence: Option<u64>,
    last_pending_page_after: Option<u64>,
}

impl SyncClient {
    pub fn new(state: ClientState) -> Result<Self, ClientError> {
        let mut normalized = state;
        if !normalized.server_url.is_empty() {
            normalized.server_url = normalize_server_url(&normalized.server_url)?;
        }
        let mut dedup = MessageDedup::new(DEFAULT_DEDUP_CAPACITY);
        if normalized.recent_message_ids.len() > PERSISTED_DEDUP_CAPACITY {
            let drain_count = normalized.recent_message_ids.len() - PERSISTED_DEDUP_CAPACITY;
            normalized.recent_message_ids.drain(0..drain_count);
        }
        if normalized.pending_outbox.len() > MAX_OUTBOX_CAPACITY {
            let drain_count = normalized.pending_outbox.len() - MAX_OUTBOX_CAPACITY;
            normalized.pending_outbox.drain(0..drain_count);
        }
        for message_id in &normalized.recent_message_ids {
            dedup.record(message_id.clone());
        }
        Ok(Self {
            state: normalized,
            phase: SyncPhase::Stopped,
            fatal_auth_error: false,
            reconnect_attempt: 0,
            dedup,
            ignore_remote: None,
            last_local: None,
            pending_catchup_in_flight: false,
            deferred_ack_sequence: None,
            last_pending_page_after: None,
        })
    }

    fn record_dedup(&mut self, message_id: String) -> bool {
        if !self.dedup.record(message_id.clone()) {
            return false;
        }
        self.state.recent_message_ids.push(message_id);
        if self.state.recent_message_ids.len() > PERSISTED_DEDUP_CAPACITY {
            let drain_count = self.state.recent_message_ids.len() - PERSISTED_DEDUP_CAPACITY;
            self.state.recent_message_ids.drain(0..drain_count);
        }
        true
    }

    pub fn state(&self) -> &ClientState {
        &self.state
    }

    pub fn export_state_json(&self) -> Result<String, ClientError> {
        serde_json::to_string(&self.state)
            .map_err(|_| ClientError::InvalidState("failed to serialize client state"))
    }

    pub fn status(&self) -> ClientStatus {
        let ws_url = if self.state.server_url.is_empty() {
            None
        } else {
            derive_ws_url(&self.state.server_url).ok()
        };
        ClientStatus {
            phase: phase_name(self.phase),
            server_url: self.state.server_url.clone(),
            device_id: self
                .state
                .identity
                .as_ref()
                .map(|identity| identity.device_id.clone()),
            group_id: self.state.group_id.clone(),
            peer_count: self.state.peers.len(),
            cursor: self.state.cursor,
            group_epoch: self.state.group_epoch,
            fatal_auth_error: self.fatal_auth_error,
            reconnect_attempt: self.reconnect_attempt,
            sync_clipboard: self.state.sync_clipboard,
            auto_write: self.state.auto_write,
            ws_url,
            pending_outbox_count: self.state.pending_outbox.len(),
        }
    }

    pub fn set_sync_clipboard(&mut self, enabled: bool) {
        self.state.sync_clipboard = enabled;
    }

    pub fn set_auto_write(&mut self, enabled: bool) {
        self.state.auto_write = enabled;
    }

    pub fn start(&mut self) -> Result<String, ClientError> {
        if self.fatal_auth_error {
            return Err(ClientError::AuthRevoked("device_revoked".to_owned()));
        }
        if self.state.token.is_empty() || self.state.identity.is_none() {
            return Err(ClientError::NotConfigured("device is not registered"));
        }
        let ws_url = derive_ws_url(&self.state.server_url)?;
        self.phase = SyncPhase::Connecting;
        Ok(ws_url)
    }

    pub fn stop(&mut self) {
        self.phase = SyncPhase::Stopped;
        self.pending_catchup_in_flight = false;
        self.deferred_ack_sequence = None;
        self.last_pending_page_after = None;
    }

    pub fn clear_auth_failure(&mut self) {
        self.fatal_auth_error = false;
        self.reconnect_attempt = 0;
    }

    fn require_server_url(&self) -> Result<&str, ClientError> {
        if self.state.server_url.is_empty() {
            return Err(ClientError::NotConfigured("server_url is empty"));
        }
        Ok(self.state.server_url.as_str())
    }

    fn require_token(&self) -> Result<&str, ClientError> {
        if self.fatal_auth_error {
            return Err(ClientError::AuthRevoked("device_revoked".to_owned()));
        }
        if self.state.token.is_empty() {
            return Err(ClientError::NotConfigured("missing device token"));
        }
        Ok(self.state.token.as_str())
    }

    fn require_identity(&self) -> Result<&IdentityKeys, ClientError> {
        self.state
            .identity
            .as_ref()
            .ok_or(ClientError::NotConfigured("missing device identity"))
    }

    fn build_request(
        &self,
        method: HttpMethod,
        path: String,
        authenticated: bool,
        body: Option<&Value>,
    ) -> Result<HttpRequest, ClientError> {
        let base = self.require_server_url()?;
        let mut headers = Vec::new();
        if authenticated {
            let token = self.require_token()?;
            headers.push(("Authorization".to_owned(), format!("Bearer {token}")));
        }
        let serialized = match body {
            Some(value) => Some(
                serde_json::to_string(value)
                    .map_err(|_| ClientError::InvalidState("failed to serialize request body"))?,
            ),
            None => None,
        };
        Ok(HttpRequest {
            method,
            url: format!("{base}{path}"),
            path,
            headers,
            body: serialized,
        })
    }

    fn require_ok(&mut self, response: &HttpResponse) -> Result<Value, ClientError> {
        if (200..300).contains(&response.status) {
            return Ok(response.parse_json());
        }
        let code = response.error_code();
        self.handle_http_error(response.status, &code);
        if is_auth_error(response.status, &code) {
            Err(ClientError::AuthRevoked(code))
        } else {
            Err(ClientError::Http {
                status: response.status,
                code,
            })
        }
    }

    pub fn handle_http_error(&mut self, status: u16, code: &str) {
        if is_auth_error(status, code) {
            self.fatal_auth_error = true;
            self.phase = SyncPhase::Stopped;
        }
    }

    pub fn prepare_register(
        &mut self,
        server_url: &str,
        display_name: &str,
        platform: Platform,
    ) -> Result<(IdentityKeys, HttpRequest), ClientError> {
        let normalized = normalize_server_url(server_url)?;
        let identity = crypto::generate_identity(display_name, platform)?;
        self.state.server_url = normalized;
        let body = json!({
            "device_id": identity.device_id,
            "display_name": identity.display_name,
            "platform": identity.platform,
            "ed25519_public_key": identity.ed25519_public_key,
            "x25519_public_key": identity.x25519_public_key,
        });
        let request = self.build_request(
            HttpMethod::Post,
            "/api/v1/devices/register".to_owned(),
            false,
            Some(&body),
        )?;
        Ok((identity, request))
    }

    pub fn apply_register_response(
        &mut self,
        identity: IdentityKeys,
        response: &HttpResponse,
    ) -> Result<(), ClientError> {
        let value = self.require_ok(response)?;
        let token = value
            .get("token")
            .and_then(Value::as_str)
            .ok_or(ClientError::InvalidResponse("missing token"))?
            .to_owned();
        let group_id = value
            .get("group_id")
            .and_then(Value::as_str)
            .ok_or(ClientError::InvalidResponse("missing group_id"))?
            .to_owned();
        self.state.group_owner = Some(identity.to_peer());
        self.state.peers.clear();
        self.state.identity = Some(identity);
        self.state.token = token;
        self.state.group_id = group_id;
        self.state.cursor = 0;
        self.state.group_epoch = 1;
        self.state.last_clipboard_at_unix_ms = 0;
        self.state.recent_message_ids.clear();
        self.state.pending_outbox.clear();
        self.dedup = MessageDedup::new(DEFAULT_DEDUP_CAPACITY);
        self.fatal_auth_error = false;
        self.reconnect_attempt = 0;
        self.phase = SyncPhase::Disconnected;
        Ok(())
    }

    pub fn prepare_create_invite(
        &self,
        now_unix_ms: i64,
        ttl_ms: i64,
    ) -> Result<(InviteBundle, HttpRequest), ClientError> {
        let identity = self.require_identity()?;
        if !self.is_group_owner() {
            return Err(ClientError::InvalidState("owner_only"));
        }
        let bundle = crypto::create_invite(identity, now_unix_ms, ttl_ms)?;
        let body = json!({
            "invite_id": bundle.invite_id,
            "invite_hash": bundle.invite_hash,
            "invite_payload": bundle.invite_payload,
            "expires_at": bundle.expires_at_unix_ms,
        });
        let request = self.build_request(
            HttpMethod::Post,
            "/api/v1/pairing/invites".to_owned(),
            true,
            Some(&body),
        )?;
        Ok((bundle, request))
    }

    pub fn prepare_get_invite(&self, invite_id: &str) -> Result<HttpRequest, ClientError> {
        let path = format!(
            "/api/v1/pairing/invites/{}",
            encode_query_component(invite_id)
        );
        self.build_request(HttpMethod::Get, path, false, None)
    }

    pub fn prepare_join_invite(
        &mut self,
        server_url: &str,
        identity: IdentityKeys,
        invite_id: &str,
        invite_secret: &str,
        invite_payload: &str,
        now_unix_ms: i64,
    ) -> Result<HttpRequest, ClientError> {
        let server = normalize_server_url(server_url)?;
        if !self.state.token.is_empty() && self.state.server_url != server {
            return Err(ClientError::InvalidState(
                "server differs from registered server",
            ));
        }
        let join_payload =
            crypto::accept_invite(&identity, invite_id, invite_payload, now_unix_ms)?;
        self.state.server_url = server;
        self.state.identity = Some(identity.clone());
        let body = json!({
            "device_id": identity.device_id,
            "display_name": identity.display_name,
            "platform": identity.platform,
            "ed25519_public_key": identity.ed25519_public_key,
            "x25519_public_key": identity.x25519_public_key,
            "invite_secret": invite_secret,
            "join_payload": join_payload,
        });
        let path = format!(
            "/api/v1/pairing/invites/{}/join",
            encode_query_component(invite_id)
        );
        self.build_request(HttpMethod::Post, path, false, Some(&body))
    }

    pub fn apply_join_response(
        &self,
        invite_id: &str,
        invite_payload: &str,
        response: &HttpResponse,
    ) -> Result<JoinAttempt, ClientError> {
        if !(200..300).contains(&response.status) {
            return Err(ClientError::Http {
                status: response.status,
                code: response.error_code(),
            });
        }
        let value = response.parse_json();
        Ok(JoinAttempt {
            invite_id: invite_id.to_owned(),
            invite_payload: invite_payload.to_owned(),
            request_id: value
                .get("request_id")
                .and_then(Value::as_str)
                .ok_or(ClientError::InvalidResponse("missing request_id"))?
                .to_owned(),
            request_secret: value
                .get("request_secret")
                .and_then(Value::as_str)
                .ok_or(ClientError::InvalidResponse("missing request_secret"))?
                .to_owned(),
            expires_at: value.get("expires_at").and_then(Value::as_i64).unwrap_or(0),
        })
    }

    pub fn prepare_poll_join_status(
        &self,
        attempt: &JoinAttempt,
    ) -> Result<HttpRequest, ClientError> {
        let path = format!(
            "/api/v1/pairing/requests/{}?secret={}",
            encode_query_component(&attempt.request_id),
            encode_query_component(&attempt.request_secret)
        );
        self.build_request(HttpMethod::Get, path, false, None)
    }

    pub fn apply_join_status_response(
        &mut self,
        attempt: &JoinAttempt,
        response: &HttpResponse,
    ) -> Result<JoinPollOutcome, ClientError> {
        let value = self.require_ok(response)?;
        match value.get("status").and_then(Value::as_str).unwrap_or("") {
            "pending" => Ok(JoinPollOutcome::Pending {
                expires_at: value.get("expires_at").and_then(Value::as_i64),
            }),
            "rejected" => Ok(JoinPollOutcome::Rejected),
            "expired" => Ok(JoinPollOutcome::Expired),
            "confirmed" => {
                let device_id = value
                    .get("device_id")
                    .and_then(Value::as_str)
                    .ok_or(ClientError::InvalidResponse("missing device_id"))?
                    .to_owned();
                let group_id = value
                    .get("group_id")
                    .and_then(Value::as_str)
                    .ok_or(ClientError::InvalidResponse("missing group_id"))?
                    .to_owned();
                let confirm_payload = value
                    .get("confirm_payload")
                    .and_then(Value::as_str)
                    .ok_or(ClientError::InvalidResponse("missing confirm_payload"))?;
                let verified =
                    crypto::verify_confirm(&attempt.invite_payload, &device_id, confirm_payload)?;
                if device_id != self.require_identity()?.device_id {
                    return Err(ClientError::InvalidResponse("device_id mismatch"));
                }
                if verified.group_id != group_id {
                    return Err(ClientError::InvalidResponse("group_id mismatch"));
                }
                if let Some(token) = value.get("token").and_then(Value::as_str) {
                    if !token.is_empty() {
                        self.state.token = token.to_owned();
                    }
                }
                if self.state.group_id != group_id {
                    self.state.peers.clear();
                    self.state.last_clipboard_at_unix_ms = 0;
                    self.state.recent_message_ids.clear();
                    self.state.pending_outbox.clear();
                    self.dedup = MessageDedup::new(DEFAULT_DEDUP_CAPACITY);
                }
                self.state.group_owner = Some(verified.inviter.clone());
                self.state.group_id = group_id.clone();
                self.state.cursor = 0;
                self.fatal_auth_error = false;
                self.reconnect_attempt = 0;
                self.phase = SyncPhase::Disconnected;
                Ok(JoinPollOutcome::Confirmed {
                    device_id,
                    group_id,
                    verified,
                })
            }
            _ => Err(ClientError::InvalidResponse("unknown pairing status")),
        }
    }

    pub fn prepare_list_pairing_requests(
        &self,
        invite_id: &str,
    ) -> Result<HttpRequest, ClientError> {
        let path = format!(
            "/api/v1/pairing/requests?invite_id={}",
            encode_query_component(invite_id)
        );
        self.build_request(HttpMethod::Get, path, true, None)
    }

    pub fn parse_pairing_requests_response(
        &mut self,
        response: &HttpResponse,
    ) -> Result<Vec<PairingRequestSummary>, ClientError> {
        let value = self.require_ok(response)?;
        let requests = value
            .get("requests")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(requests
            .into_iter()
            .filter_map(|item| {
                Some(PairingRequestSummary {
                    request_id: item.get("request_id")?.as_str()?.to_owned(),
                    device_id: item.get("device_id")?.as_str()?.to_owned(),
                    display_name: item
                        .get("display_name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    platform: item
                        .get("platform")
                        .and_then(Value::as_str)
                        .unwrap_or("other")
                        .to_owned(),
                    join_payload: item.get("join_payload")?.as_str()?.to_owned(),
                    expires_at: item.get("expires_at").and_then(Value::as_i64).unwrap_or(0),
                })
            })
            .collect())
    }

    pub fn is_group_owner(&self) -> bool {
        match (
            self.state.identity.as_ref(),
            self.state.group_owner.as_ref(),
        ) {
            (Some(identity), Some(owner)) => identity.to_peer() == *owner,
            _ => false,
        }
    }

    fn is_peer_trusted(&self, peer: &PeerRecord) -> bool {
        let Some(owner) = self.state.group_owner.as_ref() else {
            return false;
        };
        if self.state.group_id.is_empty() {
            return false;
        }
        let candidate = peer.to_peer_public();
        if peer.device_id == owner.device_id {
            return candidate == *owner;
        }
        peer.member_cert.as_deref().is_some_and(|cert| {
            crypto::verify_member_cert(owner, &self.state.group_id, &candidate, cert).is_ok()
        })
    }

    pub fn prepare_confirm_request(
        &self,
        invite_id: &str,
        request_id: &str,
        join_payload: &str,
        now_unix_ms: i64,
    ) -> Result<HttpRequest, ClientError> {
        let identity = self.require_identity()?;
        if !self.is_group_owner() {
            return Err(ClientError::InvalidState("owner_only"));
        }
        if self.state.group_id.is_empty() {
            return Err(ClientError::NotConfigured("missing group_id"));
        }
        let confirm_payload = crypto::confirm_invite(
            identity,
            invite_id,
            &self.state.group_id,
            join_payload,
            now_unix_ms,
        )?;
        let join: rimeflow_protocol::PairingJoinPayload = serde_json::from_str(join_payload)
            .map_err(|_| ClientError::InvalidResponse("invalid join payload"))?;
        let member_cert = crypto::issue_member_cert(
            identity,
            &self.state.group_id,
            &PeerPublic {
                device_id: join.joiner_device_id,
                ed25519_public_key: join.joiner_ed25519_public_key,
                x25519_public_key: join.joiner_x25519_public_key,
            },
            now_unix_ms,
        )?;
        let body = json!({
            "confirm_payload": confirm_payload,
            "member_cert": member_cert,
        });
        let path = format!(
            "/api/v1/pairing/requests/{}/confirm",
            encode_query_component(request_id)
        );
        self.build_request(HttpMethod::Post, path, true, Some(&body))
    }

    pub fn prepare_list_devices(&self) -> Result<HttpRequest, ClientError> {
        self.build_request(HttpMethod::Get, "/api/v1/devices".to_owned(), true, None)
    }

    pub fn apply_devices_response(
        &mut self,
        response: &HttpResponse,
    ) -> Result<Vec<PeerRecord>, ClientError> {
        let value = self.require_ok(response)?;
        let devices = value
            .get("devices")
            .and_then(Value::as_array)
            .ok_or(ClientError::InvalidResponse("missing devices array"))?;
        let mut parsed = Vec::with_capacity(devices.len());
        for device in devices {
            let (Some(device_id), Some(ed), Some(x)) = (
                device.get("device_id").and_then(Value::as_str),
                device.get("ed25519_public_key").and_then(Value::as_str),
                device.get("x25519_public_key").and_then(Value::as_str),
            ) else {
                continue;
            };
            parsed.push(PeerRecord {
                device_id: device_id.to_owned(),
                display_name: device
                    .get("display_name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                platform: device
                    .get("platform")
                    .and_then(Value::as_str)
                    .unwrap_or("other")
                    .to_owned(),
                ed25519_public_key: ed.to_owned(),
                x25519_public_key: x.to_owned(),
                status: device
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("active")
                    .to_owned(),
                member_cert: device
                    .get("member_cert")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            });
        }
        self.state.peers = parsed.clone();
        Ok(parsed)
    }

    pub fn prepare_revoke_device(
        &self,
        target_device_id: &str,
    ) -> Result<HttpRequest, ClientError> {
        let path = format!(
            "/api/v1/devices/{}",
            encode_query_component(target_device_id)
        );
        self.build_request(HttpMethod::Delete, path, true, None)
    }

    pub fn apply_revoke_response(
        &mut self,
        target_device_id: &str,
        response: &HttpResponse,
    ) -> Result<Option<u64>, ClientError> {
        let value = self.require_ok(response)?;
        for peer in &mut self.state.peers {
            if peer.device_id == target_device_id {
                peer.status = "revoked".to_owned();
            }
        }
        let epoch = value.get("group_epoch").and_then(Value::as_u64);
        if let Some(new_epoch) = epoch {
            self.state.group_epoch = self.state.group_epoch.max(new_epoch);
        }
        Ok(epoch)
    }

    pub fn record_remote_write(&mut self, text: &str, now_unix_ms: i64) {
        self.ignore_remote = Some((text.to_owned(), now_unix_ms + DEFAULT_REMOTE_IGNORE_TTL_MS));
    }

    pub fn should_suppress_local_clipboard(&mut self, text: &str, now_unix_ms: i64) -> bool {
        if let Some((ignored_text, expires_at)) = &self.ignore_remote {
            if now_unix_ms > *expires_at {
                self.ignore_remote = None;
            } else if ignored_text == text {
                self.ignore_remote = None;
                self.last_local = Some((text.to_owned(), now_unix_ms));
                return true;
            }
        }
        if let Some((last_text, last_at)) = &self.last_local {
            if last_text == text && now_unix_ms.saturating_sub(*last_at) < DEFAULT_LOCAL_DEBOUNCE_MS
            {
                return true;
            }
        }
        self.last_local = Some((text.to_owned(), now_unix_ms));
        if now_unix_ms > 0 {
            self.state.last_clipboard_at_unix_ms =
                self.state.last_clipboard_at_unix_ms.max(now_unix_ms);
        }
        false
    }

    pub fn active_recipient_peers(&self) -> Result<Vec<&PeerRecord>, ClientError> {
        let self_id = self.require_identity()?.device_id.as_str();
        Ok(self
            .state
            .peers
            .iter()
            .filter(|peer| {
                peer.device_id != self_id && peer.is_active() && self.is_peer_trusted(peer)
            })
            .collect())
    }

    pub fn prepare_clipboard_send(
        &mut self,
        text: &str,
        now_unix_ms: i64,
        source_app: Option<String>,
    ) -> Result<Vec<HttpRequest>, ClientError> {
        if self.fatal_auth_error {
            return Err(ClientError::AuthRevoked("device_revoked".to_owned()));
        }
        if !self.state.sync_clipboard {
            return Ok(Vec::new());
        }
        let _ = self.require_identity()?;
        let _ = self.require_token()?;
        if self.state.group_id.is_empty() {
            return Err(ClientError::NotConfigured("missing group_id"));
        }
        if self.active_recipient_peers()?.is_empty() {
            return Err(ClientError::NoActivePeers);
        }
        let payload = build_clipboard_payload(text, now_unix_ms, source_app)?;
        if self.should_suppress_local_clipboard(text, now_unix_ms) {
            return Ok(Vec::new());
        }
        let plaintext = serde_json::to_vec(&payload)
            .map_err(|_| ClientError::InvalidState("failed to serialize clipboard payload"))?;
        self.prepare_envelope_requests(MessageKind::Clipboard, &plaintext, now_unix_ms, 0)
    }

    pub fn queue_clipboard_send(
        &mut self,
        text: &str,
        now_unix_ms: i64,
        source_app: Option<String>,
    ) -> Result<Vec<OutboxRequest>, ClientError> {
        let envelopes = self.prepare_clipboard_envelopes(text, now_unix_ms, source_app)?;
        let mut out = Vec::with_capacity(envelopes.len());
        for envelope in envelopes {
            let message_id = envelope.message_id.clone();
            if !self
                .state
                .pending_outbox
                .iter()
                .any(|item| item.message_id == message_id)
            {
                self.state.pending_outbox.push(OutboxItem {
                    message_id: message_id.clone(),
                    queued_at_unix_ms: now_unix_ms,
                    envelope: envelope.clone(),
                });
            }
            let body = serde_json::to_value(&envelope)
                .map_err(|_| ClientError::InvalidState("failed to serialize envelope"))?;
            let request = self.build_request(
                HttpMethod::Post,
                "/api/v1/messages".to_owned(),
                true,
                Some(&body),
            )?;
            out.push(OutboxRequest {
                message_id,
                request,
            });
        }
        if self.state.pending_outbox.len() > MAX_OUTBOX_CAPACITY {
            let drain_count = self.state.pending_outbox.len() - MAX_OUTBOX_CAPACITY;
            self.state.pending_outbox.drain(0..drain_count);
        }
        Ok(out)
    }

    pub fn prepare_outbox_flush(&self) -> Result<Vec<OutboxRequest>, ClientError> {
        if self.fatal_auth_error {
            return Err(ClientError::AuthRevoked("device_revoked".to_owned()));
        }
        if self.state.pending_outbox.is_empty() {
            return Ok(Vec::new());
        }
        let _ = self.require_token()?;
        let _ = self.require_server_url()?;
        let mut out = Vec::with_capacity(self.state.pending_outbox.len());
        for item in &self.state.pending_outbox {
            let body = serde_json::to_value(&item.envelope)
                .map_err(|_| ClientError::InvalidState("failed to serialize envelope"))?;
            let request = self.build_request(
                HttpMethod::Post,
                "/api/v1/messages".to_owned(),
                true,
                Some(&body),
            )?;
            out.push(OutboxRequest {
                message_id: item.message_id.clone(),
                request,
            });
        }
        Ok(out)
    }

    pub fn apply_outbox_response(
        &mut self,
        message_id: &str,
        response: &HttpResponse,
    ) -> Result<OutboxAckOutcome, ClientError> {
        if (200..300).contains(&response.status) {
            let before = self.state.pending_outbox.len();
            self.state
                .pending_outbox
                .retain(|item| item.message_id != message_id);
            return Ok(OutboxAckOutcome {
                removed: self.state.pending_outbox.len() < before,
                retryable: false,
                status: response.status,
                error: None,
            });
        }
        let code = response.error_code();
        self.handle_http_error(response.status, &code);
        if is_auth_error(response.status, &code) {
            return Err(ClientError::AuthRevoked(code));
        }
        if response.status == 429 || response.status >= 500 {
            return Ok(OutboxAckOutcome {
                removed: false,
                retryable: true,
                status: response.status,
                error: Some(code),
            });
        }
        let before = self.state.pending_outbox.len();
        self.state
            .pending_outbox
            .retain(|item| item.message_id != message_id);
        Ok(OutboxAckOutcome {
            removed: self.state.pending_outbox.len() < before,
            retryable: false,
            status: response.status,
            error: Some(code),
        })
    }

    fn prepare_clipboard_envelopes(
        &mut self,
        text: &str,
        now_unix_ms: i64,
        source_app: Option<String>,
    ) -> Result<Vec<Envelope>, ClientError> {
        if self.fatal_auth_error {
            return Err(ClientError::AuthRevoked("device_revoked".to_owned()));
        }
        if !self.state.sync_clipboard {
            return Ok(Vec::new());
        }
        let _ = self.require_identity()?;
        let _ = self.require_token()?;
        if self.state.group_id.is_empty() {
            return Err(ClientError::NotConfigured("missing group_id"));
        }
        if self.active_recipient_peers()?.is_empty() {
            return Err(ClientError::NoActivePeers);
        }
        let payload = build_clipboard_payload(text, now_unix_ms, source_app)?;
        if self.should_suppress_local_clipboard(text, now_unix_ms) {
            return Ok(Vec::new());
        }
        let plaintext = serde_json::to_vec(&payload)
            .map_err(|_| ClientError::InvalidState("failed to serialize clipboard payload"))?;
        let identity = self.require_identity()?;
        let recipients = self.active_recipient_peers()?;
        let mut envelopes = Vec::with_capacity(recipients.len());
        for peer in recipients {
            let envelope = crypto::seal_envelope(
                identity,
                &peer.to_peer_public(),
                &SealParams {
                    kind: MessageKind::Clipboard,
                    group_id: &self.state.group_id,
                    plaintext: &plaintext,
                    now_unix_ms,
                    ttl_ms: 0,
                },
            )?;
            envelopes.push(envelope);
        }
        Ok(envelopes)
    }

    fn prepare_envelope_requests(
        &self,
        kind: MessageKind,
        plaintext: &[u8],
        now_unix_ms: i64,
        ttl_ms: i64,
    ) -> Result<Vec<HttpRequest>, ClientError> {
        let identity = self.require_identity()?;
        let _ = self.require_token()?;
        if self.state.group_id.is_empty() {
            return Err(ClientError::NotConfigured("missing group_id"));
        }
        let recipients = self.active_recipient_peers()?;
        if recipients.is_empty() {
            return Err(ClientError::NoActivePeers);
        }
        let mut requests = Vec::with_capacity(recipients.len());
        for peer in recipients {
            let envelope = crypto::seal_envelope(
                identity,
                &peer.to_peer_public(),
                &SealParams {
                    kind,
                    group_id: &self.state.group_id,
                    plaintext,
                    now_unix_ms,
                    ttl_ms,
                },
            )?;
            let body = serde_json::to_value(&envelope)
                .map_err(|_| ClientError::InvalidState("failed to serialize envelope"))?;
            requests.push(self.build_request(
                HttpMethod::Post,
                "/api/v1/messages".to_owned(),
                true,
                Some(&body),
            )?);
        }
        Ok(requests)
    }

    pub fn prepare_pending(&self, limit: u32) -> Result<HttpRequest, ClientError> {
        let clamped = limit.clamp(1, 500);
        let path = format!(
            "/api/v1/messages/pending?after={}&limit={clamped}",
            self.state.cursor
        );
        self.build_request(HttpMethod::Get, path, true, None)
    }

    pub fn prepare_ack(&self, server_sequence: u64) -> Result<HttpRequest, ClientError> {
        let body = json!({ "server_sequence": server_sequence });
        self.build_request(
            HttpMethod::Post,
            "/api/v1/messages/ack".to_owned(),
            true,
            Some(&body),
        )
    }

    pub fn apply_ack_response(&mut self, response: &HttpResponse) -> Result<u64, ClientError> {
        let value = self.require_ok(response)?;
        if let Some(acked) = value
            .get("last_acked_server_sequence")
            .and_then(Value::as_u64)
        {
            self.state.cursor = self.state.cursor.max(acked);
        }
        Ok(self.state.cursor)
    }

    pub fn prepare_sync_status(&self) -> Result<HttpRequest, ClientError> {
        self.build_request(
            HttpMethod::Get,
            "/api/v1/sync/status".to_owned(),
            true,
            None,
        )
    }

    pub fn apply_sync_status_response(
        &mut self,
        response: &HttpResponse,
    ) -> Result<Value, ClientError> {
        let value = self.require_ok(response)?;
        if let Some(cursor) = value.get("cursor").and_then(Value::as_u64) {
            self.state.cursor = self.state.cursor.max(cursor);
        }
        if let Some(epoch) = value.get("group_epoch").and_then(Value::as_u64) {
            self.state.group_epoch = self.state.group_epoch.max(epoch);
        }
        Ok(value)
    }

    pub fn ws_hello_frame(&self) -> Result<String, ClientError> {
        let token = self.require_token()?;
        Ok(json!({
            "type": "hello",
            "protocol_version": PROTOCOL_VERSION,
            "token": token,
        })
        .to_string())
    }

    pub fn ws_pending_frame(&self, after: u64, limit: u32) -> String {
        json!({
            "type": "pending",
            "after": after,
            "limit": limit.clamp(1, 500),
        })
        .to_string()
    }

    pub fn ws_ack_frame(&self, server_sequence: u64) -> String {
        json!({
            "type": "ack",
            "server_sequence": server_sequence,
        })
        .to_string()
    }

    pub fn ws_ping_frame(&self) -> String {
        json!({ "type": "ping" }).to_string()
    }

    pub fn on_ws_disconnected(&mut self) -> Option<u64> {
        self.pending_catchup_in_flight = false;
        self.deferred_ack_sequence = None;
        self.last_pending_page_after = None;
        if self.fatal_auth_error || self.phase == SyncPhase::Stopped {
            return None;
        }
        let delay = reconnect_delay_ms(self.reconnect_attempt);
        self.reconnect_attempt = self.reconnect_attempt.saturating_add(1);
        self.phase = SyncPhase::Backoff;
        Some(delay)
    }

    pub fn handle_ws_frame(&mut self, raw_json: &str, now_unix_ms: i64) -> Vec<WsAction> {
        let Ok(frame) = serde_json::from_str::<Value>(raw_json) else {
            return vec![WsAction::ServerError {
                code: "invalid_frame".to_owned(),
            }];
        };
        match frame.get("type").and_then(Value::as_str).unwrap_or("") {
            "hello_ok" => {
                self.reconnect_attempt = 0;
                self.phase = SyncPhase::Ready;
                if let Some(cursor) = frame.get("cursor").and_then(Value::as_u64) {
                    self.state.cursor = self.state.cursor.max(cursor);
                }
                if let Some(epoch) = frame.get("group_epoch").and_then(Value::as_u64) {
                    self.state.group_epoch = self.state.group_epoch.max(epoch);
                }
                self.deferred_ack_sequence = None;
                self.last_pending_page_after = None;
                self.pending_catchup_in_flight = frame
                    .get("latest_sequence")
                    .and_then(Value::as_u64)
                    .is_some_and(|latest| latest > self.state.cursor);
                vec![WsAction::SendFrame {
                    json: self.ws_pending_frame(self.state.cursor, PENDING_BATCH_LIMIT),
                }]
            }
            "message" => {
                let sequence = frame
                    .get("server_sequence")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let Some(envelope_value) = frame.get("envelope") else {
                    return Vec::new();
                };
                let mut actions =
                    self.process_incoming_envelope(sequence, envelope_value, now_unix_ms);
                let needs_refresh = actions
                    .iter()
                    .any(|action| matches!(action, WsAction::RefreshPeers));
                if self.pending_catchup_in_flight && sequence > self.state.cursor && !needs_refresh
                {
                    actions.retain(|action| !matches!(action, WsAction::Ack { .. }));
                    self.deferred_ack_sequence = Some(
                        self.deferred_ack_sequence
                            .map_or(sequence, |prev| prev.max(sequence)),
                    );
                    return actions;
                }
                let already_acked = actions
                    .iter()
                    .any(|action| matches!(action, WsAction::Ack { .. }));
                if sequence > self.state.cursor && !needs_refresh && !already_acked {
                    actions.push(WsAction::Ack {
                        server_sequence: sequence,
                    });
                }
                actions
            }
            "pending_result" => {
                let Some(messages) = frame.get("messages").and_then(Value::as_array) else {
                    return Vec::new();
                };
                let latest_sequence = frame.get("latest_sequence").and_then(Value::as_u64);
                let mut items: Vec<(u64, &Value)> = messages
                    .iter()
                    .filter_map(|item| {
                        let sequence = item.get("server_sequence").and_then(Value::as_u64)?;
                        let envelope = item.get("envelope")?;
                        Some((sequence, envelope))
                    })
                    .collect();
                items.sort_by_key(|(sequence, _)| *sequence);
                let item_count = items.len();

                let mut actions = Vec::new();
                let mut max_sequence = self.state.cursor;
                let mut batch_max_sequence = 0_u64;
                let mut missing_peer = false;
                for (sequence, envelope_value) in items {
                    let item_actions =
                        self.process_incoming_envelope(sequence, envelope_value, now_unix_ms);
                    if item_actions
                        .iter()
                        .any(|action| matches!(action, WsAction::RefreshPeers))
                    {
                        missing_peer = true;
                        actions.push(WsAction::RefreshPeers);
                        break;
                    }
                    actions.extend(
                        item_actions
                            .into_iter()
                            .filter(|action| !matches!(action, WsAction::Ack { .. })),
                    );
                    max_sequence = max_sequence.max(sequence);
                    batch_max_sequence = batch_max_sequence.max(sequence);
                }
                if !missing_peer {
                    let has_more = item_count >= PENDING_BATCH_LIMIT as usize
                        && latest_sequence.map_or(true, |latest| latest > batch_max_sequence);
                    let made_progress = batch_max_sequence > 0
                        && self
                            .last_pending_page_after
                            .map_or(true, |prev| batch_max_sequence > prev);
                    if has_more && made_progress {
                        self.pending_catchup_in_flight = true;
                        self.last_pending_page_after = Some(batch_max_sequence);
                        if batch_max_sequence > self.state.cursor {
                            actions.push(WsAction::Ack {
                                server_sequence: batch_max_sequence,
                            });
                        }
                        actions.push(WsAction::SendFrame {
                            json: self.ws_pending_frame(batch_max_sequence, PENDING_BATCH_LIMIT),
                        });
                    } else {
                        self.pending_catchup_in_flight = false;
                        self.last_pending_page_after = None;
                        let ack_target = match self.deferred_ack_sequence.take() {
                            Some(deferred) => max_sequence.max(deferred),
                            None => max_sequence,
                        };
                        if ack_target > self.state.cursor {
                            actions.push(WsAction::Ack {
                                server_sequence: ack_target,
                            });
                        }
                    }
                }
                actions
            }
            "acked" => {
                if let Some(acked) = frame
                    .get("last_acked_server_sequence")
                    .and_then(Value::as_u64)
                {
                    self.state.cursor = self.state.cursor.max(acked);
                }
                Vec::new()
            }
            "sent" | "pong" => Vec::new(),
            "error" => {
                let code = frame
                    .get("code")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown_error")
                    .to_owned();
                if matches!(code.as_str(), "unauthorized_device" | "device_revoked") {
                    self.fatal_auth_error = true;
                    self.phase = SyncPhase::Stopped;
                    vec![
                        WsAction::FatalAuth { code: code.clone() },
                        WsAction::Close {
                            code: 1008,
                            reason: code,
                        },
                    ]
                } else {
                    vec![WsAction::ServerError { code }]
                }
            }
            _ => Vec::new(),
        }
    }

    pub fn process_pending_response(
        &mut self,
        response: &HttpResponse,
        now_unix_ms: i64,
    ) -> Result<(Vec<IncomingClipboard>, Option<u64>, bool), ClientError> {
        let value = self.require_ok(response)?;
        let messages = value
            .get("messages")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut items: Vec<(u64, Value)> = messages
            .into_iter()
            .filter_map(|item| {
                let sequence = item.get("server_sequence").and_then(Value::as_u64)?;
                let envelope = item.get("envelope").cloned()?;
                Some((sequence, envelope))
            })
            .collect();
        items.sort_by_key(|(sequence, _)| *sequence);

        let mut clipboards = Vec::new();
        let mut max_sequence = self.state.cursor;
        let mut needs_peer_refresh = false;
        for (sequence, envelope_value) in items {
            let actions = self.process_incoming_envelope(sequence, &envelope_value, now_unix_ms);
            if actions
                .iter()
                .any(|action| matches!(action, WsAction::RefreshPeers))
            {
                needs_peer_refresh = true;
                break;
            }
            for action in actions {
                if let WsAction::EmitClipboard(clipboard) = action {
                    clipboards.push(clipboard);
                }
            }
            max_sequence = max_sequence.max(sequence);
        }
        let ack_sequence = if !needs_peer_refresh && max_sequence > self.state.cursor {
            Some(max_sequence)
        } else {
            None
        };
        Ok((clipboards, ack_sequence, needs_peer_refresh))
    }

    fn process_incoming_envelope(
        &mut self,
        server_sequence: u64,
        envelope_value: &Value,
        now_unix_ms: i64,
    ) -> Vec<WsAction> {
        if server_sequence == 0 || self.fatal_auth_error {
            return Vec::new();
        }
        let Ok(envelope) = serde_json::from_value::<Envelope>(envelope_value.clone()) else {
            return Vec::new();
        };
        if self.dedup.contains(&envelope.message_id) {
            return vec![WsAction::Ack { server_sequence }];
        }
        let Some(sender) = self
            .state
            .peers
            .iter()
            .find(|peer| peer.device_id == envelope.sender_device_id)
            .cloned()
        else {
            return vec![WsAction::RefreshPeers];
        };
        if !sender.is_active() || !self.is_peer_trusted(&sender) {
            self.record_dedup(envelope.message_id);
            return vec![WsAction::ServerError {
                code: "untrusted_peer".to_owned(),
            }];
        }
        let Some(identity) = self.state.identity.as_ref() else {
            return Vec::new();
        };
        let plaintext = match crypto::open_envelope(identity, &sender.to_peer_public(), &envelope) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.record_dedup(envelope.message_id);
                return vec![WsAction::ServerError {
                    code: error.as_code().to_owned(),
                }];
            }
        };
        self.record_dedup(envelope.message_id.clone());
        if envelope.kind != MessageKind::Clipboard {
            return Vec::new();
        }
        let Ok(payload) = serde_json::from_slice::<ClipboardPayload>(&plaintext) else {
            return Vec::new();
        };
        if payload.text.is_empty() {
            return Vec::new();
        }
        let is_stale = payload.copied_at_unix_ms > 0
            && self.state.last_clipboard_at_unix_ms > 0
            && payload.copied_at_unix_ms < self.state.last_clipboard_at_unix_ms;
        let should_auto_write = self.state.auto_write && !is_stale;
        if should_auto_write {
            self.record_remote_write(&payload.text, now_unix_ms);
            if payload.copied_at_unix_ms > 0 {
                self.state.last_clipboard_at_unix_ms = self
                    .state
                    .last_clipboard_at_unix_ms
                    .max(payload.copied_at_unix_ms);
            }
        }
        let sender_display_name = if sender.display_name.trim().is_empty() {
            sender.device_id.clone()
        } else {
            sender.display_name
        };
        vec![WsAction::EmitClipboard(IncomingClipboard {
            server_sequence,
            message_id: envelope.message_id,
            sender_device_id: envelope.sender_device_id,
            sender_display_name,
            payload,
            should_auto_write,
        })]
    }
}

pub struct SyncSession<T: HttpTransport> {
    pub client: SyncClient,
    transport: T,
}

impl<T: HttpTransport> SyncSession<T> {
    pub fn new(state: ClientState, transport: T) -> Result<Self, ClientError> {
        Ok(Self {
            client: SyncClient::new(state)?,
            transport,
        })
    }

    pub fn register(
        &mut self,
        server_url: &str,
        display_name: &str,
        platform: Platform,
    ) -> Result<(), ClientError> {
        let (identity, request) =
            self.client
                .prepare_register(server_url, display_name, platform)?;
        let response = self.transport.execute(&request)?;
        self.client.apply_register_response(identity, &response)?;
        let _ = self.refresh_devices()?;
        Ok(())
    }

    pub fn create_invite(
        &self,
        now_unix_ms: i64,
        ttl_ms: i64,
    ) -> Result<InviteBundle, ClientError> {
        let (bundle, request) = self.client.prepare_create_invite(now_unix_ms, ttl_ms)?;
        let response = self.transport.execute(&request)?;
        if !(200..300).contains(&response.status) {
            return Err(ClientError::Http {
                status: response.status,
                code: response.error_code(),
            });
        }
        Ok(bundle)
    }

    pub fn fetch_invite_payload(&self, invite_id: &str) -> Result<String, ClientError> {
        let request = self.client.prepare_get_invite(invite_id)?;
        let response = self.transport.execute(&request)?;
        if !(200..300).contains(&response.status) {
            return Err(ClientError::Http {
                status: response.status,
                code: response.error_code(),
            });
        }
        response
            .parse_json()
            .get("invite_payload")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(ClientError::InvalidResponse("missing invite_payload"))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn join_invite(
        &mut self,
        server_url: &str,
        display_name: &str,
        platform: Platform,
        invite_id: &str,
        invite_secret: &str,
        invite_payload: &str,
        now_unix_ms: i64,
    ) -> Result<JoinAttempt, ClientError> {
        let identity = crypto::generate_identity(display_name, platform)?;
        let request = self.client.prepare_join_invite(
            server_url,
            identity,
            invite_id,
            invite_secret,
            invite_payload,
            now_unix_ms,
        )?;
        let response = self.transport.execute(&request)?;
        self.client
            .apply_join_response(invite_id, invite_payload, &response)
    }

    pub fn poll_join_status(
        &mut self,
        attempt: &JoinAttempt,
    ) -> Result<JoinPollOutcome, ClientError> {
        let request = self.client.prepare_poll_join_status(attempt)?;
        let response = self.transport.execute(&request)?;
        self.client.apply_join_status_response(attempt, &response)
    }

    pub fn list_pairing_requests(
        &mut self,
        invite_id: &str,
    ) -> Result<Vec<PairingRequestSummary>, ClientError> {
        let request = self.client.prepare_list_pairing_requests(invite_id)?;
        let response = self.transport.execute(&request)?;
        self.client.parse_pairing_requests_response(&response)
    }

    pub fn confirm_request(
        &mut self,
        invite_id: &str,
        request_id: &str,
        join_payload: &str,
        now_unix_ms: i64,
    ) -> Result<Vec<PeerRecord>, ClientError> {
        let request = self.client.prepare_confirm_request(
            invite_id,
            request_id,
            join_payload,
            now_unix_ms,
        )?;
        let response = self.transport.execute(&request)?;
        let _ = self.client.require_ok(&response)?;
        self.refresh_devices()
    }

    pub fn refresh_devices(&mut self) -> Result<Vec<PeerRecord>, ClientError> {
        let request = self.client.prepare_list_devices()?;
        let response = self.transport.execute(&request)?;
        self.client.apply_devices_response(&response)
    }

    pub fn revoke_device(&mut self, target_device_id: &str) -> Result<Option<u64>, ClientError> {
        let request = self.client.prepare_revoke_device(target_device_id)?;
        let response = self.transport.execute(&request)?;
        self.client
            .apply_revoke_response(target_device_id, &response)
    }

    pub fn send_clipboard(
        &mut self,
        text: &str,
        now_unix_ms: i64,
        source_app: Option<String>,
    ) -> Result<Vec<u64>, ClientError> {
        let requests =
            match self
                .client
                .prepare_clipboard_send(text, now_unix_ms, source_app.clone())
            {
                Ok(requests) => requests,
                Err(ClientError::NoActivePeers) => {
                    let _ = self.refresh_devices()?;
                    self.client
                        .prepare_clipboard_send(text, now_unix_ms, source_app)?
                }
                Err(error) => return Err(error),
            };
        let mut sequences = Vec::with_capacity(requests.len());
        for request in requests {
            let response = self.transport.execute(&request)?;
            let value = self.client.require_ok(&response)?;
            let seq = value
                .get("server_sequence")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            sequences.push(seq);
        }
        Ok(sequences)
    }

    pub fn pull_pending(
        &mut self,
        limit: u32,
        now_unix_ms: i64,
    ) -> Result<Vec<IncomingClipboard>, ClientError> {
        let _ = self.refresh_devices()?;
        let request = self.client.prepare_pending(limit)?;
        let response = self.transport.execute(&request)?;
        let (items, ack_seq, needs_refresh) = self
            .client
            .process_pending_response(&response, now_unix_ms)?;
        if needs_refresh {
            let _ = self.refresh_devices()?;
            let retry_response = self.transport.execute(&request)?;
            let (retry_items, retry_ack, _) = self
                .client
                .process_pending_response(&retry_response, now_unix_ms)?;
            if let Some(seq) = retry_ack {
                self.ack(seq)?;
            }
            return Ok(retry_items);
        }
        if let Some(seq) = ack_seq {
            self.ack(seq)?;
        }
        Ok(items)
    }

    pub fn ack(&mut self, server_sequence: u64) -> Result<u64, ClientError> {
        let request = self.client.prepare_ack(server_sequence)?;
        let response = self.transport.execute(&request)?;
        self.client.apply_ack_response(&response)
    }

    pub fn sync_status(&mut self) -> Result<Value, ClientError> {
        let request = self.client.prepare_sync_status()?;
        let response = self.transport.execute(&request)?;
        self.client.apply_sync_status_response(&response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_client_pair() -> (SyncClient, SyncClient) {
        let alice_keys = crypto::generate_identity("Alice", Platform::Windows).expect("alice");
        let bob_keys = crypto::generate_identity("Bob", Platform::Macos).expect("bob");
        let bob_cert =
            crypto::issue_member_cert(&alice_keys, "grp_test_1", &bob_keys.to_peer(), 100)
                .expect("bob cert");
        let alice_peer = PeerRecord {
            device_id: alice_keys.device_id.clone(),
            display_name: alice_keys.display_name.clone(),
            platform: "windows".to_owned(),
            ed25519_public_key: alice_keys.ed25519_public_key.clone(),
            x25519_public_key: alice_keys.x25519_public_key.clone(),
            status: "active".to_owned(),
            member_cert: None,
        };
        let bob_peer = PeerRecord {
            device_id: bob_keys.device_id.clone(),
            display_name: bob_keys.display_name.clone(),
            platform: "macos".to_owned(),
            ed25519_public_key: bob_keys.ed25519_public_key.clone(),
            x25519_public_key: bob_keys.x25519_public_key.clone(),
            status: "active".to_owned(),
            member_cert: Some(bob_cert),
        };
        let owner = alice_keys.to_peer();
        let alice = SyncClient::new(ClientState {
            server_url: "https://sync.example.com".to_owned(),
            identity: Some(alice_keys),
            token: "tok_alice_secret".to_owned(),
            group_id: "grp_test_1".to_owned(),
            group_owner: Some(owner.clone()),
            peers: vec![alice_peer.clone(), bob_peer.clone()],
            cursor: 0,
            group_epoch: 1,
            sync_clipboard: true,
            auto_write: true,
            last_clipboard_at_unix_ms: 0,
            recent_message_ids: Vec::new(),
            pending_outbox: Vec::new(),
        })
        .expect("alice client");
        let bob = SyncClient::new(ClientState {
            server_url: "https://sync.example.com".to_owned(),
            identity: Some(bob_keys),
            token: "tok_bob_secret".to_owned(),
            group_id: "grp_test_1".to_owned(),
            group_owner: Some(owner),
            peers: vec![alice_peer, bob_peer],
            cursor: 0,
            group_epoch: 1,
            sync_clipboard: true,
            auto_write: true,
            last_clipboard_at_unix_ms: 0,
            recent_message_ids: Vec::new(),
            pending_outbox: Vec::new(),
        })
        .expect("bob client");
        (alice, bob)
    }

    #[test]
    fn relay_directory_cannot_authorize_new_or_changed_keys() {
        let (mut alice, bob) = test_client_pair();
        let peer = alice.state.peers[1].clone();
        alice.state.peers[1].x25519_public_key = alice.state.peers[0].x25519_public_key.clone();
        assert!(alice.active_recipient_peers().unwrap().is_empty());
        alice.state.peers[1] = peer;
        alice.state.peers[1].member_cert = None;
        assert!(alice.active_recipient_peers().unwrap().is_empty());
        assert!(bob.prepare_create_invite(1_000, 60_000).is_err());
    }

    #[test]
    fn three_devices_sync_via_owner_signed_member_certs() {
        let owner_keys = crypto::generate_identity("Owner Mac", Platform::Macos).expect("owner");
        let win_keys = crypto::generate_identity("Win PC", Platform::Windows).expect("win");
        let android_keys =
            crypto::generate_identity("Android Phone", Platform::Android).expect("android");
        let win_cert =
            crypto::issue_member_cert(&owner_keys, "grp_three", &win_keys.to_peer(), 100)
                .expect("win cert");
        let android_cert =
            crypto::issue_member_cert(&owner_keys, "grp_three", &android_keys.to_peer(), 101)
                .expect("android cert");
        let peers = vec![
            PeerRecord {
                device_id: owner_keys.device_id.clone(),
                display_name: "Owner Mac".to_owned(),
                platform: "macos".to_owned(),
                ed25519_public_key: owner_keys.ed25519_public_key.clone(),
                x25519_public_key: owner_keys.x25519_public_key.clone(),
                status: "active".to_owned(),
                member_cert: None,
            },
            PeerRecord {
                device_id: win_keys.device_id.clone(),
                display_name: "Win PC".to_owned(),
                platform: "windows".to_owned(),
                ed25519_public_key: win_keys.ed25519_public_key.clone(),
                x25519_public_key: win_keys.x25519_public_key.clone(),
                status: "active".to_owned(),
                member_cert: Some(win_cert),
            },
            PeerRecord {
                device_id: android_keys.device_id.clone(),
                display_name: "Android Phone".to_owned(),
                platform: "android".to_owned(),
                ed25519_public_key: android_keys.ed25519_public_key.clone(),
                x25519_public_key: android_keys.x25519_public_key.clone(),
                status: "active".to_owned(),
                member_cert: Some(android_cert),
            },
        ];
        let owner_pub = owner_keys.to_peer();
        let mut win = SyncClient::new(ClientState {
            server_url: "https://sync.example.com".to_owned(),
            identity: Some(win_keys),
            token: "tok_win".to_owned(),
            group_id: "grp_three".to_owned(),
            group_owner: Some(owner_pub.clone()),
            peers: peers.clone(),
            cursor: 0,
            group_epoch: 1,
            sync_clipboard: true,
            auto_write: false,
            last_clipboard_at_unix_ms: 0,
            recent_message_ids: Vec::new(),
            pending_outbox: Vec::new(),
        })
        .expect("win");
        let mut android = SyncClient::new(ClientState {
            server_url: "https://sync.example.com".to_owned(),
            identity: Some(android_keys),
            token: "tok_android".to_owned(),
            group_id: "grp_three".to_owned(),
            group_owner: Some(owner_pub),
            peers,
            cursor: 0,
            group_epoch: 1,
            sync_clipboard: true,
            auto_write: false,
            last_clipboard_at_unix_ms: 0,
            recent_message_ids: Vec::new(),
            pending_outbox: Vec::new(),
        })
        .expect("android");

        let reqs = win
            .prepare_clipboard_send("hello-three-devices", 5_000, None)
            .expect("win send");
        assert_eq!(reqs.len(), 2);
        let android_env: Value = reqs
            .iter()
            .filter_map(|req| serde_json::from_str::<Value>(req.body.as_deref()?).ok())
            .find(|env| {
                env["recipient_device_id"].as_str()
                    == android
                        .state()
                        .identity
                        .as_ref()
                        .map(|id| id.device_id.as_str())
            })
            .expect("envelope for android");
        let frame = json!({
            "type": "message",
            "server_sequence": 1,
            "envelope": android_env,
        })
        .to_string();
        let actions = android.handle_ws_frame(&frame, 5_100);
        let item = actions
            .iter()
            .find_map(|action| match action {
                WsAction::EmitClipboard(item) => Some(item),
                _ => None,
            })
            .expect("android received from win");
        assert_eq!(item.payload.text, "hello-three-devices");
    }

    #[test]
    fn url_normalization_and_ws_derivation() {
        assert_eq!(
            derive_ws_url("https://sync.example.com/").expect("wss"),
            "wss://sync.example.com/ws"
        );
        assert_eq!(
            derive_ws_url("http://127.0.0.1:8787").expect("ws"),
            "ws://127.0.0.1:8787/ws"
        );
        assert!(normalize_server_url("ftp://example.com").is_err());
        assert!(normalize_server_url("   ").is_err());
    }

    #[test]
    fn reconnect_backoff_grows_and_caps() {
        assert_eq!(reconnect_delay_ms(0), 1_000);
        assert_eq!(reconnect_delay_ms(1), 2_000);
        assert_eq!(reconnect_delay_ms(2), 4_000);
        assert_eq!(reconnect_delay_ms(5), 32_000);
        assert_eq!(reconnect_delay_ms(6), 60_000);
        assert_eq!(reconnect_delay_ms(20), 60_000);
    }

    #[test]
    fn chunked_http_response_decodes_cleanly() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n7\r\n{\"ok\":t\r\n4\r\nrue}\r\n0\r\n\r\n";
        let response = parse_http_response(raw).expect("chunked");
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "{\"ok\":true}");
    }

    #[test]
    fn end_to_end_message_dedup_loop_suppression_and_privacy() {
        let (mut alice, mut bob) = test_client_pair();
        let ws_url = bob.start().expect("start");
        assert_eq!(ws_url, "wss://sync.example.com/ws");

        let hello_ok = json!({
            "type": "hello_ok",
            "protocol_version": 1,
            "cursor": 3,
            "group_epoch": 2,
        })
        .to_string();
        let actions = bob.handle_ws_frame(&hello_ok, 1_000);
        assert_eq!(bob.state().cursor, 3);
        assert_eq!(bob.state().group_epoch, 2);
        assert_eq!(actions.len(), 1);
        assert!(actions.iter().any(|action| match action {
            WsAction::SendFrame { json } => {
                let parsed: Value = serde_json::from_str(json).expect("pending frame json");
                parsed["type"] == "pending" && parsed["after"] == 3 && parsed["limit"] == 100
            }
            _ => false,
        }));

        let reqs = alice
            .prepare_clipboard_send("synthetic-clipboard-value", 2_000, None)
            .expect("seal");
        assert_eq!(reqs.len(), 1);
        let debug_req = format!("{:?}", reqs[0]);
        assert!(!debug_req.contains("tok_alice_secret"));
        assert!(!debug_req.contains("synthetic-clipboard-value"));
        let envelope: Value =
            serde_json::from_str(reqs[0].body.as_deref().expect("body")).expect("json");

        let frame = json!({
            "type": "message",
            "server_sequence": 5,
            "envelope": envelope,
        })
        .to_string();
        let first = bob.handle_ws_frame(&frame, 2_100);
        assert_eq!(bob.state().cursor, 3);
        assert!(first
            .iter()
            .any(|action| matches!(action, WsAction::Ack { server_sequence: 5 })));
        let emitted = first.iter().find_map(|action| match action {
            WsAction::EmitClipboard(item) => Some(item),
            _ => None,
        });
        let item = emitted.expect("clipboard emitted");
        assert_eq!(item.payload.text, "synthetic-clipboard-value");
        assert!(item.should_auto_write);
        assert!(!format!("{item:?}").contains("synthetic-clipboard-value"));

        let acked = json!({
            "type": "acked",
            "last_acked_server_sequence": 5,
        })
        .to_string();
        assert!(bob.handle_ws_frame(&acked, 2_150).is_empty());
        assert_eq!(bob.state().cursor, 5);

        let second = bob.handle_ws_frame(&frame, 2_200);
        assert!(!second
            .iter()
            .any(|action| matches!(action, WsAction::EmitClipboard(_))));
        let ack_count = second
            .iter()
            .filter(|action| matches!(action, WsAction::Ack { server_sequence: 5 }))
            .count();
        assert_eq!(ack_count, 1);

        let suppressed = bob
            .prepare_clipboard_send("synthetic-clipboard-value", 2_500, None)
            .expect("suppressed");
        assert!(suppressed.is_empty());

        let status = bob.status();
        let status_json = serde_json::to_string(&status).expect("status json");
        assert!(!status_json.contains("tok_bob_secret"));
        assert!(!format!("{:?}", bob.state()).contains("tok_bob_secret"));
    }

    #[test]
    fn offline_pending_catch_up_and_unknown_sender_refresh() {
        let (mut alice, mut bob) = test_client_pair();
        let req1 = alice
            .prepare_clipboard_send("msg-one", 1_000, None)
            .expect("seal 1");
        let req2 = alice
            .prepare_clipboard_send("msg-two", 3_000, None)
            .expect("seal 2");
        let env1: Value = serde_json::from_str(req1[0].body.as_deref().expect("b1")).expect("j1");
        let env2: Value = serde_json::from_str(req2[0].body.as_deref().expect("b2")).expect("j2");

        let pending_body = json!({
            "messages": [
                { "server_sequence": 12, "envelope": env2 },
                { "server_sequence": 11, "envelope": env1 }
            ]
        });
        let saved_peers = bob.state().peers.clone();
        bob.state.peers.clear();
        let (items_missing, ack_missing, needs_refresh) = bob
            .process_pending_response(
                &HttpResponse {
                    status: 200,
                    body: pending_body.to_string(),
                },
                3_500,
            )
            .expect("missing sender");
        assert!(items_missing.is_empty());
        assert!(ack_missing.is_none());
        assert!(needs_refresh);

        bob.state.peers = saved_peers;
        let (items, ack, needs_refresh_after) = bob
            .process_pending_response(
                &HttpResponse {
                    status: 200,
                    body: pending_body.to_string(),
                },
                3_600,
            )
            .expect("catch up");
        assert!(!needs_refresh_after);
        assert_eq!(ack, Some(12));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].server_sequence, 11);
        assert_eq!(items[0].payload.text, "msg-one");
        assert_eq!(items[1].server_sequence, 12);
        assert_eq!(items[1].payload.text, "msg-two");
    }

    #[test]
    fn revocation_stops_sync_and_prevents_reconnect() {
        let (_, mut bob) = test_client_pair();
        bob.start().expect("start");
        let revoked = json!({ "type": "error", "code": "device_revoked" }).to_string();
        let actions = bob.handle_ws_frame(&revoked, 5_000);
        assert!(actions
            .iter()
            .any(|action| matches!(action, WsAction::FatalAuth { .. })));
        assert!(bob.status().fatal_auth_error);
        assert_eq!(bob.status().phase, "stopped");
        assert_eq!(bob.on_ws_disconnected(), None);
        assert!(matches!(bob.start(), Err(ClientError::AuthRevoked(_))));
        assert!(matches!(
            bob.prepare_clipboard_send("after-revoke", 6_000, None),
            Err(ClientError::AuthRevoked(_))
        ));
    }

    struct MockTransport {
        devices_body: String,
        message_calls: std::cell::Cell<usize>,
    }

    impl HttpTransport for MockTransport {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, ClientError> {
            if request.path == "/api/v1/devices" {
                return Ok(HttpResponse {
                    status: 200,
                    body: self.devices_body.clone(),
                });
            }
            if request.path == "/api/v1/messages" {
                let call_no = self.message_calls.get() + 1;
                self.message_calls.set(call_no);
                return Ok(HttpResponse {
                    status: 200,
                    body: json!({ "server_sequence": 40 + call_no }).to_string(),
                });
            }
            Err(ClientError::InvalidUrl("unexpected mock path"))
        }
    }

    #[test]
    fn send_clipboard_refreshes_empty_peers_without_self_suppressing() {
        let alice_keys = crypto::generate_identity("Alice", Platform::Windows).expect("alice");
        let bob_keys = crypto::generate_identity("Bob", Platform::Macos).expect("bob");
        let bob_cert =
            crypto::issue_member_cert(&alice_keys, "grp_refresh", &bob_keys.to_peer(), 100)
                .expect("bob cert");
        let devices_body = json!({
            "devices": [
                {
                    "device_id": alice_keys.device_id,
                    "display_name": "Alice",
                    "platform": "windows",
                    "ed25519_public_key": alice_keys.ed25519_public_key,
                    "x25519_public_key": alice_keys.x25519_public_key,
                    "status": "active"
                },
                {
                    "device_id": bob_keys.device_id,
                    "display_name": "Bob",
                    "platform": "macos",
                    "ed25519_public_key": bob_keys.ed25519_public_key,
                    "x25519_public_key": bob_keys.x25519_public_key,
                    "status": "active",
                    "member_cert": bob_cert
                }
            ]
        })
        .to_string();
        let transport = MockTransport {
            devices_body,
            message_calls: std::cell::Cell::new(0),
        };
        let owner = alice_keys.to_peer();
        let mut session = SyncSession::new(
            ClientState {
                server_url: "http://127.0.0.1:8787".to_owned(),
                identity: Some(alice_keys),
                token: "tok_alice".to_owned(),
                group_id: "grp_refresh".to_owned(),
                group_owner: Some(owner),
                peers: Vec::new(),
                cursor: 0,
                group_epoch: 1,
                sync_clipboard: true,
                auto_write: false,
                last_clipboard_at_unix_ms: 0,
                recent_message_ids: Vec::new(),
                pending_outbox: Vec::new(),
            },
            transport,
        )
        .expect("session");

        let sequences = session
            .send_clipboard("hello-after-refresh", 1_000, None)
            .expect("send after peer refresh");
        assert_eq!(sequences, vec![41]);
        assert_eq!(session.client.state().peers.len(), 2);
    }

    #[test]
    fn pending_result_emits_single_ack_without_advancing_cursor_early() {
        let (mut alice, mut bob) = test_client_pair();
        let req1 = alice
            .prepare_clipboard_send("batch-one", 1_000, None)
            .expect("seal 1");
        let req2 = alice
            .prepare_clipboard_send("batch-two", 3_000, None)
            .expect("seal 2");
        let env1: Value = serde_json::from_str(req1[0].body.as_deref().expect("b1")).expect("j1");
        let env2: Value = serde_json::from_str(req2[0].body.as_deref().expect("b2")).expect("j2");
        let frame = json!({
            "type": "pending_result",
            "messages": [
                { "server_sequence": 10, "envelope": env2 },
                { "server_sequence": 9, "envelope": env1 }
            ]
        })
        .to_string();
        let actions = bob.handle_ws_frame(&frame, 3_100);
        assert_eq!(bob.state().cursor, 0);
        assert!(actions.iter().any(|action| matches!(
            action,
            WsAction::Ack {
                server_sequence: 10
            }
        )));
        let ack_count = actions
            .iter()
            .filter(|action| matches!(action, WsAction::Ack { .. }))
            .count();
        assert_eq!(ack_count, 1);
        let acked = json!({
            "type": "acked",
            "last_acked_server_sequence": 10,
        })
        .to_string();
        bob.handle_ws_frame(&acked, 3_200);
        assert_eq!(bob.state().cursor, 10);
    }

    #[test]
    fn stale_remote_message_preserves_history_without_overwriting_newer_local_copy() {
        let (mut alice, mut bob) = test_client_pair();
        let old_req = alice
            .prepare_clipboard_send("OLD-REMOTE", 1_000, None)
            .expect("alice seal old");
        let old_env: Value =
            serde_json::from_str(old_req[0].body.as_deref().expect("old body")).expect("old json");

        let _ = bob
            .prepare_clipboard_send("NEW-LOCAL", 2_000, None)
            .expect("bob local copy");

        let frame = json!({
            "type": "message",
            "server_sequence": 1,
            "envelope": old_env,
        })
        .to_string();
        let actions = bob.handle_ws_frame(&frame, 3_000);
        let item = actions
            .iter()
            .find_map(|action| match action {
                WsAction::EmitClipboard(item) => Some(item),
                _ => None,
            })
            .expect("old remote still enters history");
        assert_eq!(item.payload.text, "OLD-REMOTE");
        assert!(!item.should_auto_write);
    }

    #[test]
    fn stale_remote_message_after_newer_remote_auto_write_stays_history_only() {
        let (mut alice, mut bob) = test_client_pair();
        let old_req = alice
            .prepare_clipboard_send("REMOTE-OLD", 1_500, None)
            .expect("alice seal old");
        let new_req = alice
            .prepare_clipboard_send("REMOTE-NEW", 3_000, None)
            .expect("alice seal new");
        let old_env: Value =
            serde_json::from_str(old_req[0].body.as_deref().expect("old body")).expect("old json");
        let new_env: Value =
            serde_json::from_str(new_req[0].body.as_deref().expect("new body")).expect("new json");

        let first = bob.handle_ws_frame(
            &json!({ "type": "message", "server_sequence": 2, "envelope": new_env }).to_string(),
            3_100,
        );
        let first_item = first
            .iter()
            .find_map(|action| match action {
                WsAction::EmitClipboard(item) => Some(item),
                _ => None,
            })
            .expect("new emitted");
        assert!(first_item.should_auto_write);

        let second = bob.handle_ws_frame(
            &json!({ "type": "message", "server_sequence": 1, "envelope": old_env }).to_string(),
            3_200,
        );
        let second_item = second
            .iter()
            .find_map(|action| match action {
                WsAction::EmitClipboard(item) => Some(item),
                _ => None,
            })
            .expect("old still emitted to history");
        assert_eq!(second_item.payload.text, "REMOTE-OLD");
        assert!(!second_item.should_auto_write);
    }

    #[test]
    fn duplicate_message_after_restart_is_suppressed() {
        let (mut alice, mut bob) = test_client_pair();
        let req = alice
            .prepare_clipboard_send("hello-once", 1_000, None)
            .expect("seal");
        let env: Value = serde_json::from_str(req[0].body.as_deref().expect("body")).expect("json");
        let frame = json!({
            "type": "message",
            "server_sequence": 5,
            "envelope": env,
        })
        .to_string();

        let first = bob.handle_ws_frame(&frame, 1_100);
        assert!(first
            .iter()
            .any(|action| matches!(action, WsAction::EmitClipboard(_))));

        let saved_json = bob.export_state_json().expect("export state");
        let restored_state: ClientState =
            serde_json::from_str(&saved_json).expect("deserialize state");
        let mut restarted_bob = SyncClient::new(restored_state).expect("restart bob");

        let replay = restarted_bob.handle_ws_frame(&frame, 2_000);
        assert!(!replay
            .iter()
            .any(|action| matches!(action, WsAction::EmitClipboard(_))));
        assert!(replay
            .iter()
            .any(|action| matches!(action, WsAction::Ack { server_sequence: 5 })));
    }

    #[test]
    fn live_message_during_pending_catchup_defers_ack_until_pending_completes() {
        let (mut alice, mut bob) = test_client_pair();
        let req3 = alice.prepare_clipboard_send("m3", 1_000, None).expect("s3");
        let req4 = alice.prepare_clipboard_send("m4", 3_000, None).expect("s4");
        let req6 = alice.prepare_clipboard_send("m6", 5_000, None).expect("s6");
        let env3: Value = serde_json::from_str(req3[0].body.as_deref().expect("b3")).expect("j3");
        let env4: Value = serde_json::from_str(req4[0].body.as_deref().expect("b4")).expect("j4");
        let env6: Value = serde_json::from_str(req6[0].body.as_deref().expect("b6")).expect("j6");

        let hello = bob.handle_ws_frame(
            &json!({
                "type": "hello_ok",
                "protocol_version": 1,
                "cursor": 2,
                "latest_sequence": 5,
                "group_epoch": 1,
            })
            .to_string(),
            5_100,
        );
        assert!(hello
            .iter()
            .any(|action| matches!(action, WsAction::SendFrame { .. })));

        let live = bob.handle_ws_frame(
            &json!({ "type": "message", "server_sequence": 6, "envelope": env6 }).to_string(),
            5_200,
        );
        assert!(live
            .iter()
            .any(|action| matches!(action, WsAction::EmitClipboard(_))));
        assert!(!live
            .iter()
            .any(|action| matches!(action, WsAction::Ack { .. })));

        let pending = bob.handle_ws_frame(
            &json!({
                "type": "pending_result",
                "latest_sequence": 6,
                "messages": [
                    { "server_sequence": 3, "envelope": env3 },
                    { "server_sequence": 4, "envelope": env4 },
                ]
            })
            .to_string(),
            5_300,
        );
        let received_texts: Vec<&str> = pending
            .iter()
            .filter_map(|action| match action {
                WsAction::EmitClipboard(item) => Some(item.payload.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(received_texts, vec!["m3", "m4"]);
        assert!(pending
            .iter()
            .any(|action| matches!(action, WsAction::Ack { server_sequence: 6 })));
    }

    #[test]
    fn pending_result_paginates_when_backlog_exceeds_batch_limit() {
        let (mut alice, mut bob) = test_client_pair();
        let mut messages = Vec::new();
        for idx in 1..=100_u64 {
            let req = alice
                .prepare_clipboard_send(&format!("msg-{idx}"), 1_000 + (idx as i64) * 2_000, None)
                .expect("seal");
            let env: Value =
                serde_json::from_str(req[0].body.as_deref().expect("body")).expect("json");
            messages.push(json!({ "server_sequence": idx, "envelope": env }));
        }
        let frame = json!({
            "type": "pending_result",
            "latest_sequence": 105,
            "messages": messages,
        })
        .to_string();
        let actions = bob.handle_ws_frame(&frame, 300_000);
        let next_pending = actions.iter().find_map(|action| match action {
            WsAction::SendFrame { json } => {
                let value: Value = serde_json::from_str(json).ok()?;
                if value["type"] == "pending" {
                    Some(value)
                } else {
                    None
                }
            }
            _ => None,
        });
        let next_pending = next_pending.expect("should fetch next pending page");
        assert_eq!(next_pending["after"], 100);
    }

    #[test]
    fn offline_clipboard_send_persists_outbox_and_flushes_after_restart() {
        let (mut alice, mut bob) = test_client_pair();
        let queued = alice
            .queue_clipboard_send("offline-copy-1", 1_000, Some("Notes".to_owned()))
            .expect("queue offline send");
        assert_eq!(queued.len(), 1);
        assert_eq!(alice.status().pending_outbox_count, 1);

        let exported = alice.export_state_json().expect("export state");
        assert!(!exported.contains("offline-copy-1"));
        let debug_out = format!("{:?}", alice.state());
        assert!(!debug_out.contains("offline-copy-1"));
        assert!(!debug_out.contains("tok_alice_secret"));

        let restored_state: ClientState =
            serde_json::from_str(&exported).expect("deserialize state");
        let mut restarted_alice = SyncClient::new(restored_state).expect("restart alice");
        assert_eq!(restarted_alice.status().pending_outbox_count, 1);

        let flushed = restarted_alice
            .prepare_outbox_flush()
            .expect("prepare outbox flush");
        assert_eq!(flushed.len(), 1);
        assert_eq!(flushed[0].message_id, queued[0].message_id);

        let env: Value =
            serde_json::from_str(flushed[0].request.body.as_deref().expect("body")).expect("env");
        let actions = bob.handle_ws_frame(
            &json!({ "type": "message", "server_sequence": 1, "envelope": env }).to_string(),
            2_000,
        );
        let emitted = actions
            .iter()
            .find_map(|action| match action {
                WsAction::EmitClipboard(item) => Some(item),
                _ => None,
            })
            .expect("bob received flushed message");
        assert_eq!(emitted.payload.text, "offline-copy-1");

        let acked = restarted_alice
            .apply_outbox_response(
                &flushed[0].message_id,
                &HttpResponse {
                    status: 200,
                    body: json!({ "server_sequence": 1, "duplicate": true }).to_string(),
                },
            )
            .expect("ack outbox");
        assert!(acked.removed);
        assert!(!acked.retryable);
        assert_eq!(restarted_alice.status().pending_outbox_count, 0);
        assert!(restarted_alice
            .prepare_outbox_flush()
            .expect("empty flush")
            .is_empty());
    }

    #[test]
    fn outbox_retries_on_5xx_drops_on_permanent_error_and_stops_on_revoked() {
        let (mut alice, _) = test_client_pair();
        let first = alice
            .queue_clipboard_send("retry-me", 1_000, None)
            .expect("queue 1");
        let second = alice
            .queue_clipboard_send("drop-me", 3_000, None)
            .expect("queue 2");
        assert_eq!(alice.status().pending_outbox_count, 2);

        let retry = alice
            .apply_outbox_response(
                &first[0].message_id,
                &HttpResponse {
                    status: 503,
                    body: json!({ "error": "unavailable" }).to_string(),
                },
            )
            .expect("503 outcome");
        assert!(!retry.removed);
        assert!(retry.retryable);
        assert_eq!(alice.status().pending_outbox_count, 2);

        let dropped = alice
            .apply_outbox_response(
                &second[0].message_id,
                &HttpResponse {
                    status: 403,
                    body: json!({ "error": "invalid_recipient" }).to_string(),
                },
            )
            .expect("403 outcome");
        assert!(dropped.removed);
        assert!(!dropped.retryable);
        assert_eq!(alice.status().pending_outbox_count, 1);

        let revoked = alice.apply_outbox_response(
            &first[0].message_id,
            &HttpResponse {
                status: 401,
                body: json!({ "error": "device_revoked" }).to_string(),
            },
        );
        assert!(matches!(revoked, Err(ClientError::AuthRevoked(_))));
        assert!(alice.status().fatal_auth_error);
        assert!(matches!(
            alice.prepare_outbox_flush(),
            Err(ClientError::AuthRevoked(_))
        ));
    }

    #[test]
    fn outbox_is_bounded_and_hides_secrets_in_debug() {
        let (mut alice, _) = test_client_pair();
        for idx in 0..(MAX_OUTBOX_CAPACITY + 5) {
            alice
                .queue_clipboard_send(
                    &format!("queued-secret-{idx}"),
                    1_000 + (idx as i64) * 2_000,
                    None,
                )
                .expect("queue");
        }
        assert_eq!(alice.status().pending_outbox_count, MAX_OUTBOX_CAPACITY);
        let debug_text = format!("{:?}", alice.state().pending_outbox[0]);
        assert!(!debug_text.contains("queued-secret-"));
    }
}
