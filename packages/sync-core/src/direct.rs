use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Cursor, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rcgen::{CertificateParams, KeyPair, PKCS_ED25519};
use rimeflow_protocol::{Envelope, MemberCertificate, PROTOCOL_VERSION};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, DistinguishedName, ServerConfig,
    ServerConnection, SignatureScheme,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::crypto::{self, CryptoError, IdentityKeys, PeerPublic};

pub const DIRECT_PROTOCOL_VERSION: u16 = 1;
pub const DIRECT_ALPN: &[u8] = b"rimeflow-direct/1";
pub const MAX_DIRECT_FRAME_BYTES: usize = 300 * 1024;
pub const MAX_DIRECT_ROSTER_BYTES: usize = 64 * 1024;
pub const MAX_DIRECT_ROSTER_MEMBERS: usize = 128;
pub const MAX_DIRECT_CAPABILITIES: usize = 32;
pub const CAP_DIRECT_V1: &str = "direct.v1";
pub const CAP_GROUP_ROSTER_V1: &str = "group_roster.v1";
pub const DIRECT_CAPABILITIES: &[&str] = &[CAP_DIRECT_V1, CAP_GROUP_ROSTER_V1];

const HANDSHAKE_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HANDSHAKE_IO_TIMEOUT: Duration = Duration::from_secs(10);
const PKCS8_ED25519_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];
const SPKI_ED25519_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectError {
    InvalidInput,
    InvalidKey,
    InvalidSignature,
    InvalidEnvelope,
    UnsupportedProtocolVersion,
    InvalidFrame,
    FrameTooLarge,
    PeerMismatch,
    GroupMismatch,
    NotMember,
    Revoked,
    RosterMissing,
    RosterInvalid,
    RosterConflict,
    Crypto(CryptoError),
    Tls(String),
    Io(io::ErrorKind),
}

impl DirectError {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::InvalidKey => "invalid_key",
            Self::InvalidSignature => "invalid_signature",
            Self::InvalidEnvelope => "invalid_envelope",
            Self::UnsupportedProtocolVersion => "unsupported_protocol_version",
            Self::InvalidFrame => "invalid_frame",
            Self::FrameTooLarge => "frame_too_large",
            Self::PeerMismatch => "peer_mismatch",
            Self::GroupMismatch => "group_mismatch",
            Self::NotMember => "not_member",
            Self::Revoked => "revoked",
            Self::RosterMissing => "roster_missing",
            Self::RosterInvalid => "roster_invalid",
            Self::RosterConflict => "roster_conflict",
            Self::Crypto(error) => error.as_code(),
            Self::Tls(_) => "tls_error",
            Self::Io(_) => "io_error",
        }
    }

    pub fn is_timeout(&self) -> bool {
        matches!(
            self,
            Self::Io(io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
        )
    }
}

impl fmt::Display for DirectError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_code())
    }
}

impl std::error::Error for DirectError {}

impl From<CryptoError> for DirectError {
    fn from(error: CryptoError) -> Self {
        Self::Crypto(error)
    }
}

impl From<io::Error> for DirectError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

impl From<rustls::Error> for DirectError {
    fn from(error: rustls::Error) -> Self {
        Self::Tls(error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupRosterPayload {
    pub version: u16,
    pub group_id: String,
    pub owner_device_id: String,
    pub roster_version: u64,
    pub active_member_certs: Vec<MemberCertificate>,
    pub revoked_device_ids: Vec<String>,
    pub issued_at_unix_ms: i64,
}

impl GroupRosterPayload {
    pub fn validate(&self, owner: &PeerPublic) -> Result<(), DirectError> {
        if self.version != 1
            || self.group_id.is_empty()
            || self.group_id.len() > 128
            || self.owner_device_id != owner.device_id
            || self.roster_version == 0
            || self.active_member_certs.len() > MAX_DIRECT_ROSTER_MEMBERS
            || self.revoked_device_ids.len() > MAX_DIRECT_ROSTER_MEMBERS
        {
            return Err(DirectError::RosterInvalid);
        }

        let mut previous_member: Option<&str> = None;
        for cert in &self.active_member_certs {
            if cert.version != PROTOCOL_VERSION
                || cert.group_id != self.group_id
                || cert.owner_device_id != owner.device_id
                || cert.device_id == owner.device_id
            {
                return Err(DirectError::RosterInvalid);
            }
            if previous_member.is_some_and(|previous| previous >= cert.device_id.as_str()) {
                return Err(DirectError::RosterInvalid);
            }
            previous_member = Some(&cert.device_id);
            let member = peer_from_cert(cert);
            let cert_json = serde_json::to_string(cert).map_err(|_| DirectError::RosterInvalid)?;
            crypto::verify_member_cert(owner, &self.group_id, &member, &cert_json)?;
        }

        let mut previous_revoked: Option<&str> = None;
        for device_id in &self.revoked_device_ids {
            if device_id.is_empty()
                || device_id.len() > 128
                || device_id == &owner.device_id
                || previous_revoked.is_some_and(|previous| previous >= device_id.as_str())
            {
                return Err(DirectError::RosterInvalid);
            }
            if self
                .active_member_certs
                .iter()
                .any(|cert| &cert.device_id == device_id)
            {
                return Err(DirectError::RosterInvalid);
            }
            previous_revoked = Some(device_id);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupRoster {
    pub payload_b64: String,
    pub signature: String,
}

impl GroupRoster {
    pub fn verify(
        &self,
        owner: &PeerPublic,
        expected_group_id: &str,
    ) -> Result<GroupRosterPayload, DirectError> {
        if self.payload_b64.len() > MAX_DIRECT_ROSTER_BYTES * 2 || self.signature.len() > 128 {
            return Err(DirectError::RosterInvalid);
        }
        let payload_bytes = URL_SAFE_NO_PAD
            .decode(&self.payload_b64)
            .map_err(|_| DirectError::RosterInvalid)?;
        if payload_bytes.is_empty() || payload_bytes.len() > MAX_DIRECT_ROSTER_BYTES {
            return Err(DirectError::RosterInvalid);
        }
        verify_ed25519(
            &owner.ed25519_public_key,
            &roster_signature_input(&payload_bytes),
            &self.signature,
        )?;
        let payload: GroupRosterPayload =
            serde_json::from_slice(&payload_bytes).map_err(|_| DirectError::RosterInvalid)?;
        if payload.group_id != expected_group_id || payload.owner_device_id != owner.device_id {
            return Err(DirectError::RosterInvalid);
        }
        payload.validate(owner)?;
        Ok(payload)
    }

    pub fn payload_sha256(&self) -> Result<String, DirectError> {
        if self.payload_b64.len() > MAX_DIRECT_ROSTER_BYTES * 2 {
            return Err(DirectError::RosterInvalid);
        }
        let payload_bytes = URL_SAFE_NO_PAD
            .decode(&self.payload_b64)
            .map_err(|_| DirectError::RosterInvalid)?;
        if payload_bytes.is_empty() || payload_bytes.len() > MAX_DIRECT_ROSTER_BYTES {
            return Err(DirectError::RosterInvalid);
        }
        Ok(hex_encode(&Sha256::digest(&payload_bytes)))
    }
}

pub fn issue_group_roster(
    owner: &IdentityKeys,
    payload: &GroupRosterPayload,
) -> Result<GroupRoster, DirectError> {
    let owner_public = owner.to_peer();
    if payload.owner_device_id != owner.device_id {
        return Err(DirectError::RosterInvalid);
    }
    let mut payload = payload.clone();
    payload
        .active_member_certs
        .sort_by(|left, right| left.device_id.cmp(&right.device_id));
    payload.revoked_device_ids.sort();
    payload.validate(&owner_public)?;
    let payload_bytes = serde_json::to_vec(&payload).map_err(|_| DirectError::RosterInvalid)?;
    if payload_bytes.len() > MAX_DIRECT_ROSTER_BYTES {
        return Err(DirectError::FrameTooLarge);
    }
    let signing = signing_key_from_identity(owner)?;
    let signature = signing.sign(&roster_signature_input(&payload_bytes));
    Ok(GroupRoster {
        payload_b64: URL_SAFE_NO_PAD.encode(&payload_bytes),
        signature: URL_SAFE_NO_PAD.encode(signature.to_bytes()),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RosterApply {
    Applied(GroupRosterPayload),
    Unchanged,
    Stale,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RosterStore {
    #[serde(default)]
    pub current: Option<GroupRoster>,
    #[serde(default)]
    pub payload_sha256: Option<String>,
    #[serde(default)]
    pub conflict: bool,
}

impl RosterStore {
    pub fn apply(
        &mut self,
        roster: &GroupRoster,
        owner: &PeerPublic,
        group_id: &str,
    ) -> Result<RosterApply, DirectError> {
        if self.conflict {
            return Err(DirectError::RosterConflict);
        }
        let payload = roster.verify(owner, group_id)?;
        let payload_hash = roster.payload_sha256()?;
        if let Some(current) = self.current.as_ref() {
            let current_payload = self.verified_current(owner, group_id)?;
            if payload.roster_version < current_payload.roster_version {
                return Ok(RosterApply::Stale);
            }
            if payload.roster_version == current_payload.roster_version {
                let matches = current.payload_sha256()? == payload_hash;
                if matches && self.payload_sha256.as_deref() == Some(payload_hash.as_str()) {
                    return Ok(RosterApply::Unchanged);
                }
                self.conflict = true;
                return Err(DirectError::RosterConflict);
            }
        } else if self.payload_sha256.is_some() {
            return Err(DirectError::RosterInvalid);
        }

        self.current = Some(roster.clone());
        self.payload_sha256 = Some(payload_hash);
        Ok(RosterApply::Applied(payload))
    }

    pub fn verified_current(
        &self,
        owner: &PeerPublic,
        group_id: &str,
    ) -> Result<GroupRosterPayload, DirectError> {
        if self.conflict {
            return Err(DirectError::RosterConflict);
        }
        let roster = self.current.as_ref().ok_or(DirectError::RosterMissing)?;
        let payload = roster.verify(owner, group_id)?;
        let payload_hash = roster.payload_sha256()?;
        if self.payload_sha256.as_deref() != Some(payload_hash.as_str()) {
            return Err(DirectError::RosterInvalid);
        }
        Ok(payload)
    }

    pub fn check_peer(
        &self,
        owner: &PeerPublic,
        group_id: &str,
        device_id: &str,
    ) -> Result<PeerPublic, DirectError> {
        let payload = self.verified_current(owner, group_id)?;
        if device_id == payload.owner_device_id {
            if owner.device_id == device_id {
                return Ok(owner.clone());
            }
            return Err(DirectError::InvalidKey);
        }
        if payload
            .revoked_device_ids
            .iter()
            .any(|revoked| revoked == device_id)
        {
            return Err(DirectError::Revoked);
        }
        payload
            .active_member_certs
            .iter()
            .find(|cert| cert.device_id == device_id)
            .map(peer_from_cert)
            .ok_or(DirectError::NotMember)
    }

    pub fn is_revoked(
        &self,
        owner: &PeerPublic,
        group_id: &str,
        device_id: &str,
    ) -> Result<bool, DirectError> {
        let payload = self.verified_current(owner, group_id)?;
        Ok(payload
            .revoked_device_ids
            .iter()
            .any(|revoked| revoked == device_id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum DirectFrame {
    Hello {
        protocol_version: u16,
        device_id: String,
        group_id: String,
        capabilities: Vec<String>,
        roster: Option<GroupRoster>,
    },
    Envelope {
        envelope: Envelope,
    },
    Receipt {
        message_ids: Vec<String>,
    },
    Ping {
        nonce: Option<u64>,
    },
    Pong {
        nonce: Option<u64>,
    },
    Bye {
        code: Option<String>,
    },
    Error {
        code: String,
    },
}

pub fn encode_frame(frame: &DirectFrame) -> Result<Vec<u8>, DirectError> {
    let body = serde_json::to_vec(frame).map_err(|_| DirectError::InvalidFrame)?;
    if body.len() > MAX_DIRECT_FRAME_BYTES {
        return Err(DirectError::FrameTooLarge);
    }
    let mut output = Vec::with_capacity(4 + body.len());
    output.extend_from_slice(&(body.len() as u32).to_be_bytes());
    output.extend_from_slice(&body);
    Ok(output)
}

pub fn write_frame<W: Write>(writer: &mut W, frame: &DirectFrame) -> Result<(), DirectError> {
    let encoded = encode_frame(frame)?;
    writer.write_all(&encoded)?;
    writer.flush()?;
    Ok(())
}

pub fn decode_frame(bytes: &[u8]) -> Result<DirectFrame, DirectError> {
    let mut cursor = Cursor::new(bytes);
    let frame = read_frame(&mut cursor)?;
    if cursor.position() != bytes.len() as u64 {
        return Err(DirectError::InvalidFrame);
    }
    Ok(frame)
}

pub fn read_frame<R: Read>(reader: &mut R) -> Result<DirectFrame, DirectError> {
    let mut length_bytes = [0u8; 4];
    reader.read_exact(&mut length_bytes)?;
    let length = u32::from_be_bytes(length_bytes) as usize;
    if length == 0 {
        return Err(DirectError::InvalidFrame);
    }
    if length > MAX_DIRECT_FRAME_BYTES {
        return Err(DirectError::FrameTooLarge);
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    serde_json::from_slice(&body).map_err(|_| DirectError::InvalidFrame)
}

struct DirectIdentity {
    cert_der: Vec<u8>,
    key_pkcs8: Vec<u8>,
}

impl DirectIdentity {
    fn from_identity_keys(keys: &IdentityKeys) -> Result<Self, DirectError> {
        let seed = decode_fixed_32(&keys.ed25519_secret_key)?;
        let signing = SigningKey::from_bytes(&seed);
        if URL_SAFE_NO_PAD.encode(signing.verifying_key().to_bytes()) != keys.ed25519_public_key {
            return Err(DirectError::InvalidKey);
        }
        let key_pkcs8 = pkcs8_from_seed(&seed);
        let key_pair = KeyPair::from_pkcs8_der_and_sign_algo(
            &PrivatePkcs8KeyDer::from(key_pkcs8.clone()),
            &PKCS_ED25519,
        )
        .map_err(|_| DirectError::InvalidKey)?;
        let params = CertificateParams::new(vec!["rimeflow-direct".to_owned()])
            .map_err(|_| DirectError::InvalidKey)?;
        let cert = params
            .self_signed(&key_pair)
            .map_err(|_| DirectError::InvalidKey)?;
        Ok(Self {
            cert_der: cert.der().to_vec(),
            key_pkcs8,
        })
    }

    fn certificate(&self) -> CertificateDer<'static> {
        CertificateDer::from(self.cert_der.clone())
    }

    fn private_key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_pkcs8.clone()))
    }
}

#[allow(deprecated)]
fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

#[derive(Debug)]
struct PinnedServerVerifier {
    expected_spki: Vec<u8>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for PinnedServerVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let spki = extract_spki(end_entity).map_err(|_| {
            rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding)
        })?;
        if spki != self.expected_spki {
            return Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer,
            ));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::PeerIncompatible(
            rustls::PeerIncompatible::Tls12NotOffered,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }
}

#[derive(Debug)]
struct PinnedClientVerifier {
    allowed_spki: BTreeSet<Vec<u8>>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ClientCertVerifier for PinnedClientVerifier {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        let spki = extract_spki(end_entity).map_err(|_| {
            rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding)
        })?;
        if !self.allowed_spki.contains(&spki) {
            return Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer,
            ));
        }
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::PeerIncompatible(
            rustls::PeerIncompatible::Tls12NotOffered,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }
}

fn build_client_config(
    own: &DirectIdentity,
    peer_ed25519_public_key: &str,
) -> Result<Arc<ClientConfig>, DirectError> {
    let provider = crypto_provider();
    let verifier = Arc::new(PinnedServerVerifier {
        expected_spki: ed25519_spki(peer_ed25519_public_key)?,
        provider: provider.clone(),
    });
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_client_auth_cert(vec![own.certificate()], own.private_key())?;
    config.alpn_protocols = vec![DIRECT_ALPN.to_vec()];
    config.resumption = rustls::client::Resumption::disabled();
    config.enable_early_data = false;
    Ok(Arc::new(config))
}

fn build_server_config(
    own: &DirectIdentity,
    allowed_ed25519_public_keys: &[String],
) -> Result<Arc<ServerConfig>, DirectError> {
    if allowed_ed25519_public_keys.is_empty() {
        return Err(DirectError::NotMember);
    }
    let provider = crypto_provider();
    let mut allowed_spki = BTreeSet::new();
    for public_key in allowed_ed25519_public_keys {
        allowed_spki.insert(ed25519_spki(public_key)?);
    }
    let verifier = Arc::new(PinnedClientVerifier {
        allowed_spki,
        provider: provider.clone(),
    });
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![own.certificate()], own.private_key())?;
    config.alpn_protocols = vec![DIRECT_ALPN.to_vec()];
    config.send_tls13_tickets = 0;
    config.max_early_data_size = 0;
    config.send_half_rtt_data = false;
    Ok(Arc::new(config))
}

enum DirectStream {
    Client(rustls::StreamOwned<ClientConnection, TcpStream>),
    Server(rustls::StreamOwned<ServerConnection, TcpStream>),
}

impl DirectStream {
    fn set_handshake_timeouts(&self) -> Result<(), DirectError> {
        match self {
            Self::Client(stream) => {
                stream.sock.set_read_timeout(Some(HANDSHAKE_IO_TIMEOUT))?;
                stream.sock.set_write_timeout(Some(HANDSHAKE_IO_TIMEOUT))?;
            }
            Self::Server(stream) => {
                stream.sock.set_read_timeout(Some(HANDSHAKE_IO_TIMEOUT))?;
                stream.sock.set_write_timeout(Some(HANDSHAKE_IO_TIMEOUT))?;
            }
        }
        Ok(())
    }

    fn clear_timeouts(&self) -> Result<(), DirectError> {
        match self {
            Self::Client(stream) => {
                stream.sock.set_read_timeout(None)?;
                stream.sock.set_write_timeout(None)?;
            }
            Self::Server(stream) => {
                stream.sock.set_read_timeout(None)?;
                stream.sock.set_write_timeout(None)?;
            }
        }
        Ok(())
    }

    fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<(), DirectError> {
        match self {
            Self::Client(stream) => stream.sock.set_read_timeout(timeout)?,
            Self::Server(stream) => stream.sock.set_read_timeout(timeout)?,
        }
        Ok(())
    }

    fn server_peer_certificate(&self) -> Option<&CertificateDer<'static>> {
        match self {
            Self::Client(_) => None,
            Self::Server(stream) => stream
                .conn
                .peer_certificates()
                .and_then(|certificates| certificates.first()),
        }
    }
}

impl Read for DirectStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Client(stream) => stream.read(buffer),
            Self::Server(stream) => stream.read(buffer),
        }
    }
}

impl Write for DirectStream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        match self {
            Self::Client(stream) => stream.write(buffer),
            Self::Server(stream) => stream.write(buffer),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Client(stream) => stream.flush(),
            Self::Server(stream) => stream.flush(),
        }
    }
}

pub struct DirectSession {
    stream: DirectStream,
    peer: PeerPublic,
    capabilities: Vec<String>,
}

impl DirectSession {
    pub fn connect(
        addr: SocketAddr,
        own: &IdentityKeys,
        roster_store: &mut RosterStore,
        peer: &PeerPublic,
        group_id: &str,
        owner: &PeerPublic,
        capabilities: &[&str],
    ) -> Result<Self, DirectError> {
        let own_identity = DirectIdentity::from_identity_keys(own)?;
        let config = build_client_config(&own_identity, &peer.ed25519_public_key)?;
        let socket = TcpStream::connect_timeout(&addr, HANDSHAKE_CONNECT_TIMEOUT)?;
        let _ = socket.set_nodelay(true);
        let connection = ClientConnection::new(
            config,
            ServerName::try_from("rimeflow-direct").map_err(|_| DirectError::InvalidInput)?,
        )?;
        let mut stream = DirectStream::Client(rustls::StreamOwned::new(connection, socket));
        stream.set_handshake_timeouts()?;

        let local_capabilities = normalize_capabilities(capabilities)?;
        write_frame(
            &mut stream,
            &make_hello(own, roster_store, group_id, local_capabilities),
        )?;
        let frame = read_frame(&mut stream)?;
        let (member, remote_capabilities) = process_hello(
            frame,
            Some(peer),
            group_id,
            owner,
            roster_store,
            &own.device_id,
        )?;
        stream.clear_timeouts()?;
        Ok(Self {
            stream,
            peer: member,
            capabilities: remote_capabilities,
        })
    }

    pub fn accept(
        listener: &TcpListener,
        own: &IdentityKeys,
        roster_store: &mut RosterStore,
        group_id: &str,
        owner: &PeerPublic,
        capabilities: &[&str],
    ) -> Result<Self, DirectError> {
        let _ = roster_store.verified_current(owner, group_id)?;
        let (socket, _) = listener.accept()?;
        Self::accept_stream(socket, own, roster_store, group_id, owner, capabilities)
    }

    pub fn accept_stream(
        socket: TcpStream,
        own: &IdentityKeys,
        roster_store: &mut RosterStore,
        group_id: &str,
        owner: &PeerPublic,
        capabilities: &[&str],
    ) -> Result<Self, DirectError> {
        let local_payload = roster_store.verified_current(owner, group_id)?;
        let mut allowed_public_keys = vec![owner.ed25519_public_key.clone()];
        allowed_public_keys.extend(
            local_payload
                .active_member_certs
                .iter()
                .map(|cert| cert.ed25519_public_key.clone()),
        );
        let own_identity = DirectIdentity::from_identity_keys(own)?;
        let config = build_server_config(&own_identity, &allowed_public_keys)?;

        let _ = socket.set_nodelay(true);
        let connection = ServerConnection::new(config)?;
        let mut stream = DirectStream::Server(rustls::StreamOwned::new(connection, socket));
        stream.set_handshake_timeouts()?;

        let frame = read_frame(&mut stream)?;
        let tls_peer = tls_peer_from_stream(&stream, &local_payload, owner)?;
        let (member, remote_capabilities) = process_hello(
            frame,
            Some(&tls_peer),
            group_id,
            owner,
            roster_store,
            &own.device_id,
        )?;

        let local_capabilities = normalize_capabilities(capabilities)?;
        write_frame(
            &mut stream,
            &make_hello(own, roster_store, group_id, local_capabilities),
        )?;
        stream.clear_timeouts()?;
        Ok(Self {
            stream,
            peer: member,
            capabilities: remote_capabilities,
        })
    }

    pub fn peer(&self) -> &PeerPublic {
        &self.peer
    }

    pub fn capabilities(&self) -> &[String] {
        &self.capabilities
    }

    pub fn supports(&self, capability: &str) -> bool {
        self.capabilities
            .iter()
            .any(|candidate| candidate == capability)
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<(), DirectError> {
        self.stream.set_read_timeout(timeout)
    }

    pub fn send_frame(&mut self, frame: &DirectFrame) -> Result<(), DirectError> {
        write_frame(&mut self.stream, frame)
    }

    pub fn read_frame(&mut self) -> Result<DirectFrame, DirectError> {
        read_frame(&mut self.stream)
    }

    pub fn send_envelope(&mut self, envelope: &Envelope) -> Result<(), DirectError> {
        self.send_frame(&DirectFrame::Envelope {
            envelope: envelope.clone(),
        })
    }

    pub fn send_receipt(&mut self, message_ids: &[String]) -> Result<(), DirectError> {
        self.send_frame(&DirectFrame::Receipt {
            message_ids: message_ids.to_vec(),
        })
    }

    pub fn send_ping(&mut self, nonce: Option<u64>) -> Result<(), DirectError> {
        self.send_frame(&DirectFrame::Ping { nonce })
    }

    pub fn send_pong(&mut self, nonce: Option<u64>) -> Result<(), DirectError> {
        self.send_frame(&DirectFrame::Pong { nonce })
    }

    pub fn send_bye(&mut self, code: Option<&str>) -> Result<(), DirectError> {
        self.send_frame(&DirectFrame::Bye {
            code: code.map(str::to_owned),
        })
    }
}

fn make_hello(
    own: &IdentityKeys,
    roster_store: &RosterStore,
    group_id: &str,
    capabilities: Vec<String>,
) -> DirectFrame {
    DirectFrame::Hello {
        protocol_version: DIRECT_PROTOCOL_VERSION,
        device_id: own.device_id.clone(),
        group_id: group_id.to_owned(),
        capabilities,
        roster: roster_store.current.clone(),
    }
}

fn process_hello(
    frame: DirectFrame,
    expected_peer: Option<&PeerPublic>,
    group_id: &str,
    owner: &PeerPublic,
    roster_store: &mut RosterStore,
    local_device_id: &str,
) -> Result<(PeerPublic, Vec<String>), DirectError> {
    let DirectFrame::Hello {
        protocol_version,
        device_id,
        group_id: hello_group_id,
        capabilities,
        roster,
    } = frame
    else {
        return Err(DirectError::InvalidFrame);
    };
    if protocol_version != DIRECT_PROTOCOL_VERSION {
        return Err(DirectError::UnsupportedProtocolVersion);
    }
    if hello_group_id != group_id {
        return Err(DirectError::GroupMismatch);
    }
    if let Some(expected) = expected_peer {
        if device_id != expected.device_id {
            return Err(DirectError::PeerMismatch);
        }
    }
    let remote_capabilities = normalize_capabilities_owned(capabilities)?;
    let roster = roster.ok_or(DirectError::RosterMissing)?;
    roster_store.apply(&roster, owner, group_id)?;
    let member = roster_store.check_peer(owner, group_id, &device_id)?;
    if let Some(expected) = expected_peer {
        if member.device_id != expected.device_id
            || member.ed25519_public_key != expected.ed25519_public_key
            || member.x25519_public_key != expected.x25519_public_key
        {
            return Err(DirectError::PeerMismatch);
        }
    }
    roster_store.check_peer(owner, group_id, local_device_id)?;
    Ok((member, remote_capabilities))
}

fn tls_peer_from_stream(
    stream: &DirectStream,
    local_payload: &GroupRosterPayload,
    owner: &PeerPublic,
) -> Result<PeerPublic, DirectError> {
    let certificate = stream
        .server_peer_certificate()
        .ok_or(DirectError::PeerMismatch)?;
    let spki = extract_spki(certificate)?;
    if spki == ed25519_spki(&owner.ed25519_public_key)? {
        return Ok(owner.clone());
    }
    for cert in &local_payload.active_member_certs {
        if spki == ed25519_spki(&cert.ed25519_public_key)? {
            return Ok(peer_from_cert(cert));
        }
    }
    Err(DirectError::PeerMismatch)
}

fn normalize_capabilities(capabilities: &[&str]) -> Result<Vec<String>, DirectError> {
    normalize_capabilities_owned(
        capabilities
            .iter()
            .map(|capability| (*capability).to_owned())
            .collect(),
    )
}

fn normalize_capabilities_owned(capabilities: Vec<String>) -> Result<Vec<String>, DirectError> {
    if capabilities.len() > MAX_DIRECT_CAPABILITIES {
        return Err(DirectError::InvalidInput);
    }
    let mut output = Vec::with_capacity(capabilities.len());
    for capability in capabilities {
        if capability.is_empty()
            || capability.len() > 64
            || !capability
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(DirectError::InvalidInput);
        }
        if !output.contains(&capability) {
            output.push(capability);
        }
    }
    Ok(output)
}

fn peer_from_cert(cert: &MemberCertificate) -> PeerPublic {
    PeerPublic {
        device_id: cert.device_id.clone(),
        ed25519_public_key: cert.ed25519_public_key.clone(),
        x25519_public_key: cert.x25519_public_key.clone(),
    }
}

fn roster_signature_input(payload_bytes: &[u8]) -> Vec<u8> {
    let mut input = Vec::with_capacity(26 + payload_bytes.len());
    input.extend_from_slice(b"rimeflow-group-roster-v1\n");
    input.extend_from_slice(payload_bytes);
    input
}

fn signing_key_from_identity(keys: &IdentityKeys) -> Result<SigningKey, DirectError> {
    let seed = decode_fixed_32(&keys.ed25519_secret_key)?;
    let signing = SigningKey::from_bytes(&seed);
    if URL_SAFE_NO_PAD.encode(signing.verifying_key().to_bytes()) != keys.ed25519_public_key {
        return Err(DirectError::InvalidKey);
    }
    Ok(signing)
}

fn verify_ed25519(
    public_key_b64: &str,
    message: &[u8],
    signature_b64: &str,
) -> Result<(), DirectError> {
    let public_key = decode_fixed_32(public_key_b64)?;
    let verifying_key =
        VerifyingKey::from_bytes(&public_key).map_err(|_| DirectError::InvalidKey)?;
    let signature_bytes = URL_SAFE_NO_PAD
        .decode(signature_b64)
        .map_err(|_| DirectError::InvalidSignature)?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| DirectError::InvalidSignature)?;
    verifying_key
        .verify(message, &signature)
        .map_err(|_| DirectError::InvalidSignature)
}

fn decode_fixed_32(value: &str) -> Result<[u8; 32], DirectError> {
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| DirectError::InvalidKey)?;
    decoded.try_into().map_err(|_| DirectError::InvalidKey)
}

fn pkcs8_from_seed(seed: &[u8; 32]) -> Vec<u8> {
    let mut output = Vec::with_capacity(48);
    output.extend_from_slice(&PKCS8_ED25519_PREFIX);
    output.extend_from_slice(seed);
    output
}

fn ed25519_spki(public_key_b64: &str) -> Result<Vec<u8>, DirectError> {
    let public_key = decode_fixed_32(public_key_b64)?;
    let mut output = Vec::with_capacity(44);
    output.extend_from_slice(&SPKI_ED25519_PREFIX);
    output.extend_from_slice(&public_key);
    Ok(output)
}

fn extract_spki(certificate: &CertificateDer<'_>) -> Result<Vec<u8>, DirectError> {
    let cert = webpki::EndEntityCert::try_from(certificate).map_err(|_| DirectError::InvalidKey)?;
    Ok(cert.subject_public_key_info().as_ref().to_vec())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use rimeflow_protocol::{MessageKind, Platform};

    use super::*;
    use crate::crypto::{
        generate_identity, issue_member_cert, open_envelope, seal_envelope, SealParams,
    };

    struct TestGroup {
        owner: IdentityKeys,
        alice: IdentityKeys,
        bob: IdentityKeys,
        roster: GroupRoster,
        roster_store: RosterStore,
        group_id: String,
    }

    fn setup_group() -> TestGroup {
        let owner = generate_identity("Owner", Platform::Macos).expect("owner");
        let alice = generate_identity("Alice", Platform::Macos).expect("alice");
        let bob = generate_identity("Bob", Platform::Windows).expect("bob");
        let group_id = "grp_direct_test".to_owned();
        let alice_cert =
            issue_member_cert(&owner, &group_id, &alice.to_peer(), 1_000).expect("alice cert");
        let bob_cert =
            issue_member_cert(&owner, &group_id, &bob.to_peer(), 1_000).expect("bob cert");
        let alice_cert: MemberCertificate =
            serde_json::from_str(&alice_cert).expect("alice cert json");
        let bob_cert: MemberCertificate = serde_json::from_str(&bob_cert).expect("bob cert json");
        let payload = GroupRosterPayload {
            version: 1,
            group_id: group_id.clone(),
            owner_device_id: owner.device_id.clone(),
            roster_version: 1,
            active_member_certs: vec![alice_cert, bob_cert],
            revoked_device_ids: Vec::new(),
            issued_at_unix_ms: 1_000,
        };
        let roster = issue_group_roster(&owner, &payload).expect("roster");
        let mut roster_store = RosterStore::default();
        roster_store
            .apply(&roster, &owner.to_peer(), &group_id)
            .expect("apply roster");
        TestGroup {
            owner,
            alice,
            bob,
            roster,
            roster_store,
            group_id,
        }
    }

    fn signed_roster(
        group: &TestGroup,
        roster_version: u64,
        active_member_certs: Vec<MemberCertificate>,
        revoked_device_ids: Vec<String>,
        issued_at_unix_ms: i64,
    ) -> GroupRoster {
        let payload = GroupRosterPayload {
            version: 1,
            group_id: group.group_id.clone(),
            owner_device_id: group.owner.device_id.clone(),
            roster_version,
            active_member_certs,
            revoked_device_ids,
            issued_at_unix_ms,
        };
        issue_group_roster(&group.owner, &payload).expect("signed roster")
    }

    fn member_cert(group: &TestGroup, device_id: &str) -> MemberCertificate {
        let payload = group
            .roster
            .verify(&group.owner.to_peer(), &group.group_id)
            .expect("verify");
        payload
            .active_member_certs
            .into_iter()
            .find(|cert| cert.device_id == device_id)
            .expect("member cert")
    }

    #[test]
    fn roster_issues_verifies_and_rejects_forks_and_tampering() {
        let group = setup_group();
        let owner = group.owner.to_peer();
        let payload = group
            .roster
            .verify(&owner, &group.group_id)
            .expect("verify roster");
        assert_eq!(payload.active_member_certs.len(), 2);
        assert_eq!(
            group
                .roster_store
                .check_peer(&owner, &group.group_id, &group.alice.device_id)
                .expect("alice active")
                .device_id,
            group.alice.device_id
        );
        assert_eq!(
            group
                .roster_store
                .check_peer(&owner, &group.group_id, &group.owner.device_id)
                .expect("owner active")
                .device_id,
            group.owner.device_id
        );
        assert!(matches!(
            group
                .roster_store
                .check_peer(&owner, &group.group_id, "dev_missing"),
            Err(DirectError::NotMember)
        ));

        let tampered = GroupRoster {
            payload_b64: group.roster.payload_b64.clone(),
            signature: URL_SAFE_NO_PAD.encode([0u8; 64]),
        };
        assert!(matches!(
            tampered.verify(&owner, &group.group_id),
            Err(DirectError::InvalidSignature)
        ));

        let alice_cert = member_cert(&group, &group.alice.device_id);
        let fork = signed_roster(&group, 1, vec![alice_cert.clone()], Vec::new(), 9_999);
        let mut store = group.roster_store.clone();
        assert!(matches!(
            store.apply(&fork, &owner, &group.group_id),
            Err(DirectError::RosterConflict)
        ));
        assert!(store.conflict);

        let newer = signed_roster(
            &group,
            2,
            vec![alice_cert],
            vec![group.bob.device_id.clone()],
            2_000,
        );
        let mut store = group.roster_store.clone();
        assert!(matches!(
            store.apply(&newer, &owner, &group.group_id),
            Ok(RosterApply::Applied(_))
        ));
        assert!(matches!(
            store.check_peer(&owner, &group.group_id, &group.bob.device_id),
            Err(DirectError::Revoked)
        ));
        assert!(matches!(
            store.apply(&group.roster, &owner, &group.group_id),
            Ok(RosterApply::Stale)
        ));
        assert!(matches!(
            store.apply(&fork, &owner, &group.group_id),
            Ok(RosterApply::Stale)
        ));
    }

    #[test]
    fn roster_requires_existing_store_and_active_local_member() {
        let group = setup_group();
        let owner = group.owner.to_peer();
        let empty = RosterStore::default();
        assert!(matches!(
            empty.check_peer(&owner, &group.group_id, &group.alice.device_id),
            Err(DirectError::RosterMissing)
        ));
        let alice_cert = member_cert(&group, &group.alice.device_id);
        let roster = signed_roster(
            &group,
            2,
            vec![alice_cert],
            vec![group.bob.device_id.clone()],
            2_000,
        );
        let mut store = group.roster_store.clone();
        store
            .apply(&roster, &owner, &group.group_id)
            .expect("apply");
        assert!(matches!(
            store.check_peer(&owner, &group.group_id, &group.bob.device_id),
            Err(DirectError::Revoked)
        ));
    }

    #[test]
    fn direct_frames_round_trip_and_enforce_size_limit() {
        let frame = DirectFrame::Receipt {
            message_ids: vec!["msg_1".to_owned(), "msg_2".to_owned()],
        };
        let encoded = encode_frame(&frame).expect("encode");
        assert_eq!(decode_frame(&encoded).expect("decode"), frame);

        let mut oversized = ((MAX_DIRECT_FRAME_BYTES + 1) as u32).to_be_bytes().to_vec();
        oversized.extend_from_slice(&[0u8; 4]);
        assert!(matches!(
            decode_frame(&oversized),
            Err(DirectError::FrameTooLarge)
        ));
    }

    #[test]
    fn mutual_tls_pinning_exchanges_envelope_and_receipt() {
        let group = setup_group();
        let owner = group.owner.to_peer();
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let group_id = group.group_id.clone();
        let mut server_store = group.roster_store.clone();
        let bob_keys = group.bob.clone();
        let alice_public = group.alice.to_peer();
        let server_owner = owner.clone();
        let server = thread::spawn(move || -> Result<(), DirectError> {
            let mut session = DirectSession::accept(
                &listener,
                &bob_keys,
                &mut server_store,
                &group_id,
                &server_owner,
                DIRECT_CAPABILITIES,
            )?;
            let frame = session.read_frame()?;
            let DirectFrame::Envelope { envelope } = frame else {
                return Err(DirectError::InvalidFrame);
            };
            let plaintext = open_envelope(&bob_keys, &alice_public, &envelope)?;
            assert_eq!(plaintext, b"direct-clipboard");
            session.send_receipt(std::slice::from_ref(&envelope.message_id))?;
            Ok(())
        });

        let mut client_store = group.roster_store.clone();
        let mut session = DirectSession::connect(
            addr,
            &group.alice,
            &mut client_store,
            &group.bob.to_peer(),
            &group.group_id,
            &owner,
            DIRECT_CAPABILITIES,
        )
        .expect("connect");
        assert!(session.supports(CAP_GROUP_ROSTER_V1));
        assert_eq!(session.peer().device_id, group.bob.device_id);

        let envelope = seal_envelope(
            &group.alice,
            &group.bob.to_peer(),
            &SealParams {
                kind: MessageKind::Clipboard,
                group_id: &group.group_id,
                plaintext: b"direct-clipboard",
                now_unix_ms: 10_000,
                ttl_ms: 60_000,
            },
        )
        .expect("seal");
        session.send_envelope(&envelope).expect("send envelope");
        let receipt = session.read_frame().expect("read receipt");
        assert_eq!(
            receipt,
            DirectFrame::Receipt {
                message_ids: vec![envelope.message_id.clone()]
            }
        );
        server.join().expect("server join").expect("server ok");
    }

    #[test]
    fn wrong_pinned_peer_and_missing_roster_fail_closed() {
        let group = setup_group();
        let owner = group.owner.to_peer();
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let group_id = group.group_id.clone();
        let mut server_store = group.roster_store.clone();
        let bob = group.bob.clone();
        let server_owner = owner.clone();
        let server = thread::spawn(move || {
            DirectSession::accept(
                &listener,
                &bob,
                &mut server_store,
                &group_id,
                &server_owner,
                DIRECT_CAPABILITIES,
            )
        });
        let mut client_store = group.roster_store.clone();
        let error = DirectSession::connect(
            addr,
            &group.alice,
            &mut client_store,
            &group.owner.to_peer(),
            &group.group_id,
            &owner,
            DIRECT_CAPABILITIES,
        );
        assert!(error.is_err());
        assert!(server.join().expect("join").is_err());

        let mut empty_store = RosterStore::default();
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let result = DirectSession::accept(
            &listener,
            &group.bob,
            &mut empty_store,
            &group.group_id,
            &owner,
            DIRECT_CAPABILITIES,
        );
        assert!(matches!(result, Err(DirectError::RosterMissing)));
    }
}
