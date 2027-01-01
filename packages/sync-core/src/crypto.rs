use std::fmt;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use hkdf::Hkdf;
use rand_core::{OsRng, RngCore};
use rimeflow_protocol::{
    EncryptedBody, Envelope, MemberCertificate, MessageKind, PairingConfirmPayload,
    PairingInvitePayload, PairingJoinPayload, Platform, PROTOCOL_VERSION,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret};

pub const CIPHER_SUITE: &str = "x25519-xchacha20poly1305-sha256-v1";
pub const DEFAULT_INVITE_TTL_MS: i64 = 10 * 60 * 1000;
pub const MAX_INVITE_TTL_MS: i64 = 15 * 60 * 1000;
pub const DEFAULT_MESSAGE_TTL_MS: i64 = 7 * 24 * 60 * 60 * 1000;
pub const MAX_MESSAGE_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedPayload {
    pub cipher_suite: String,
    pub nonce: String,
    pub ciphertext: String,
    pub associated_data: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptoError {
    Unavailable,
    InvalidInput,
    AuthenticationFailed,
    InvalidKey,
    InvalidEnvelope,
    UnsupportedProtocolVersion,
    RecipientMismatch,
    SenderMismatch,
    InvalidSignature,
    InvalidPayload,
    InvalidInvite,
    Expired,
    InvalidPlaintextUtf8,
}

impl CryptoError {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::InvalidInput => "invalid_input",
            Self::AuthenticationFailed => "authentication_failed",
            Self::InvalidKey => "invalid_key",
            Self::InvalidEnvelope => "invalid_envelope",
            Self::UnsupportedProtocolVersion => "unsupported_protocol_version",
            Self::RecipientMismatch => "recipient_mismatch",
            Self::SenderMismatch => "sender_mismatch",
            Self::InvalidSignature => "invalid_signature",
            Self::InvalidPayload => "invalid_payload",
            Self::InvalidInvite => "invalid_invite",
            Self::Expired => "expired",
            Self::InvalidPlaintextUtf8 => "invalid_plaintext_utf8",
        }
    }
}

impl fmt::Display for CryptoError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_code())
    }
}

impl std::error::Error for CryptoError {}

/// Boundary kept for platform adapters and test doubles.
///
/// The audited suite lives in [`seal_envelope`] / [`open_envelope`] and the
/// pairing helpers in this module. This trait remains the minimal injectable
/// interface for adapters that wrap the suite.
pub trait CryptoProvider {
    fn seal(&self, plaintext: &[u8], associated_data: &[u8]) -> Result<SealedPayload, CryptoError>;
    fn open(&self, sealed: &SealedPayload, associated_data: &[u8]) -> Result<Vec<u8>, CryptoError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityKeys {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub ed25519_public_key: String,
    pub x25519_public_key: String,
    pub ed25519_secret_key: String,
    pub x25519_secret_key: String,
}

impl IdentityKeys {
    /// Public projection that is safe to share with peers and the server.
    pub fn to_peer(&self) -> PeerPublic {
        PeerPublic {
            device_id: self.device_id.clone(),
            ed25519_public_key: self.ed25519_public_key.clone(),
            x25519_public_key: self.x25519_public_key.clone(),
        }
    }

    fn signing_key(&self) -> Result<SigningKey, CryptoError> {
        let seed = decode_fixed::<32>(&self.ed25519_secret_key)?;
        let signing = SigningKey::from_bytes(&seed);
        if b64(&signing.verifying_key().to_bytes()) != self.ed25519_public_key {
            return Err(CryptoError::InvalidKey);
        }
        Ok(signing)
    }

    fn x25519_secret(&self) -> Result<StaticSecret, CryptoError> {
        let seed = decode_fixed::<32>(&self.x25519_secret_key)?;
        let secret = StaticSecret::from(seed);
        if b64(&X25519PublicKey::from(&secret).to_bytes()) != self.x25519_public_key {
            return Err(CryptoError::InvalidKey);
        }
        Ok(secret)
    }
}

pub fn validate_identity(identity: &IdentityKeys) -> Result<(), CryptoError> {
    if identity.device_id.is_empty() || identity.device_id.len() > 128 {
        return Err(CryptoError::InvalidInput);
    }
    if derive_device_id(&identity.ed25519_public_key)? != identity.device_id {
        return Err(CryptoError::InvalidKey);
    }
    let _ = identity.signing_key()?;
    let _ = identity.x25519_secret()?;
    Ok(())
}

pub fn generate_group_id() -> String {
    format!("grp_{}", hex(&random_bytes::<16>()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerPublic {
    pub device_id: String,
    pub ed25519_public_key: String,
    pub x25519_public_key: String,
}

impl PeerPublic {
    fn verifying_key(&self) -> Result<VerifyingKey, CryptoError> {
        decode_ed_key(&self.ed25519_public_key)
    }

    fn x25519_public(&self) -> Result<[u8; 32], CryptoError> {
        decode_fixed::<32>(&self.x25519_public_key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteBundle {
    pub invite_id: String,
    pub invite_secret: String,
    pub invite_hash: String,
    pub invite_payload: String,
    pub expires_at_unix_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedConfirm {
    pub group_id: String,
    pub inviter: PeerPublic,
    pub joiner_device_id: String,
}

pub struct SealParams<'a> {
    pub kind: MessageKind,
    pub group_id: &'a str,
    pub plaintext: &'a [u8],
    pub now_unix_ms: i64,
    pub ttl_ms: i64,
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut output, "{byte:02x}");
    }
    output
}

fn decode_fixed<const N: usize>(value: &str) -> Result<[u8; N], CryptoError> {
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| CryptoError::InvalidKey)?;
    let array: [u8; N] = decoded.try_into().map_err(|_| CryptoError::InvalidKey)?;
    Ok(array)
}

fn decode_ed_key(value: &str) -> Result<VerifyingKey, CryptoError> {
    let bytes = decode_fixed::<32>(value)?;
    VerifyingKey::from_bytes(&bytes).map_err(|_| CryptoError::InvalidKey)
}

fn decode_signature(value: &str) -> Result<Signature, CryptoError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| CryptoError::InvalidSignature)?;
    Signature::from_slice(&bytes).map_err(|_| CryptoError::InvalidSignature)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut output = [0u8; N];
    OsRng.fill_bytes(&mut output);
    output
}

pub fn derive_device_id(ed25519_public_key: &str) -> Result<String, CryptoError> {
    let bytes = decode_fixed::<32>(ed25519_public_key)?;
    let mut hasher = Sha256::new();
    hasher.update(b"rimeflow-device-id-v1:");
    hasher.update(bytes);
    let digest = hasher.finalize();
    Ok(format!("dev_{}", hex(&digest[..16])))
}

pub fn generate_identity(
    display_name: &str,
    platform: Platform,
) -> Result<IdentityKeys, CryptoError> {
    let display_name = display_name.trim();
    if display_name.is_empty() || display_name.len() > 64 {
        return Err(CryptoError::InvalidInput);
    }

    let ed25519_seed = random_bytes::<32>();
    let signing = SigningKey::from_bytes(&ed25519_seed);
    let ed25519_public = signing.verifying_key().to_bytes();

    let x25519_seed = random_bytes::<32>();
    let x25519_secret = StaticSecret::from(x25519_seed);
    let x25519_public = X25519PublicKey::from(&x25519_secret).to_bytes();

    let mut hasher = Sha256::new();
    hasher.update(b"rimeflow-device-id-v1:");
    hasher.update(ed25519_public);
    let digest = hasher.finalize();
    let device_id = format!("dev_{}", hex(&digest[..16]));

    Ok(IdentityKeys {
        device_id,
        display_name: display_name.to_owned(),
        platform,
        ed25519_public_key: b64(&ed25519_public),
        x25519_public_key: b64(&x25519_public),
        ed25519_secret_key: b64(&ed25519_seed),
        x25519_secret_key: b64(&x25519_seed),
    })
}

/// Derive the per-device-pair symmetric key from static X25519 keys.
///
/// Both devices derive the same key because the HKDF info is ordered by
/// lexicographic device id rather than by sender/recipient role.
pub fn pairwise_key(own: &IdentityKeys, peer: &PeerPublic) -> Result<[u8; 32], CryptoError> {
    if own.device_id == peer.device_id || own.device_id.is_empty() || peer.device_id.is_empty() {
        return Err(CryptoError::InvalidInput);
    }
    let own_secret = own.x25519_secret()?;
    let peer_public = peer.x25519_public()?;
    let shared = own_secret.diffie_hellman(&X25519PublicKey::from(peer_public));
    if shared.as_bytes().iter().all(|byte| *byte == 0) {
        return Err(CryptoError::InvalidKey);
    }
    let (low, high) = if own.device_id <= peer.device_id {
        (&own.device_id, &peer.device_id)
    } else {
        (&peer.device_id, &own.device_id)
    };
    let info = format!("rimeflow-pairwise-v1|{low}|{high}");
    let hkdf = Hkdf::<Sha256>::new(Some(b"rimeflow-pairwise-salt-v1"), shared.as_bytes());
    let mut key = [0u8; 32];
    hkdf.expand(info.as_bytes(), &mut key)
        .map_err(|_| CryptoError::Unavailable)?;
    Ok(key)
}

/// Canonical associated data string bound into AEAD and sender signatures.
pub fn envelope_associated_data(envelope: &Envelope) -> String {
    format!(
        "rimeflow-envelope-v1\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        envelope.protocol_version,
        envelope.message_id,
        envelope.kind.as_str(),
        envelope.sender_device_id,
        envelope.recipient_device_id.as_deref().unwrap_or(""),
        envelope.device_group_id.as_deref().unwrap_or(""),
        envelope.sent_at_unix_ms,
        envelope
            .expires_at_unix_ms
            .map(|value| value.to_string())
            .unwrap_or_default(),
    )
}

fn envelope_signature_input(envelope: &Envelope) -> String {
    format!(
        "rimeflow-envelope-sig-v1\n{}\n{}",
        envelope_associated_data(envelope),
        envelope.body.ciphertext
    )
}

pub fn seal_envelope(
    own: &IdentityKeys,
    peer: &PeerPublic,
    params: &SealParams<'_>,
) -> Result<Envelope, CryptoError> {
    if params.group_id.trim().is_empty() || params.group_id.len() > 128 {
        return Err(CryptoError::InvalidInput);
    }
    let ttl = if params.ttl_ms == 0 {
        DEFAULT_MESSAGE_TTL_MS
    } else {
        params.ttl_ms
    };
    if !(1..=MAX_MESSAGE_TTL_MS).contains(&ttl) {
        return Err(CryptoError::InvalidInput);
    }

    let signing = own.signing_key()?;
    let key = pairwise_key(own, peer)?;
    let message_id = format!("msg_{}", hex(&random_bytes::<16>()));
    let nonce_bytes = random_bytes::<24>();

    let mut envelope = Envelope {
        protocol_version: PROTOCOL_VERSION,
        message_id,
        kind: params.kind,
        sender_device_id: own.device_id.clone(),
        recipient_device_id: Some(peer.device_id.clone()),
        device_group_id: Some(params.group_id.to_owned()),
        sent_at_unix_ms: params.now_unix_ms,
        expires_at_unix_ms: Some(params.now_unix_ms.saturating_add(ttl)),
        body: EncryptedBody {
            cipher_suite: CIPHER_SUITE.to_owned(),
            nonce: b64(&nonce_bytes),
            ciphertext: String::new(),
            associated_data: None,
        },
        signature: None,
    };

    let aad = envelope_associated_data(&envelope);
    let cipher = XChaCha20Poly1305::new_from_slice(&key).map_err(|_| CryptoError::Unavailable)?;
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: params.plaintext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| CryptoError::Unavailable)?;
    envelope.body.ciphertext = b64(&ciphertext);

    let signature = signing.sign(envelope_signature_input(&envelope).as_bytes());
    envelope.signature = Some(b64(&signature.to_bytes()));
    Ok(envelope)
}

pub fn open_envelope(
    own: &IdentityKeys,
    sender: &PeerPublic,
    envelope: &Envelope,
) -> Result<Vec<u8>, CryptoError> {
    if envelope.protocol_version != PROTOCOL_VERSION {
        return Err(CryptoError::UnsupportedProtocolVersion);
    }
    if envelope.sender_device_id != sender.device_id {
        return Err(CryptoError::SenderMismatch);
    }
    if envelope.recipient_device_id.as_deref() != Some(own.device_id.as_str()) {
        return Err(CryptoError::RecipientMismatch);
    }
    if envelope.body.cipher_suite != CIPHER_SUITE {
        return Err(CryptoError::InvalidEnvelope);
    }

    let signature_text = envelope
        .signature
        .as_deref()
        .ok_or(CryptoError::InvalidSignature)?;
    let signature = decode_signature(signature_text)?;
    let verifying_key = sender.verifying_key()?;
    verifying_key
        .verify(envelope_signature_input(envelope).as_bytes(), &signature)
        .map_err(|_| CryptoError::InvalidSignature)?;

    let key = pairwise_key(own, sender)?;
    let nonce_bytes: [u8; 24] = URL_SAFE_NO_PAD
        .decode(&envelope.body.nonce)
        .map_err(|_| CryptoError::InvalidEnvelope)?
        .try_into()
        .map_err(|_| CryptoError::InvalidEnvelope)?;
    let ciphertext = URL_SAFE_NO_PAD
        .decode(&envelope.body.ciphertext)
        .map_err(|_| CryptoError::InvalidEnvelope)?;
    let aad = envelope_associated_data(envelope);
    let cipher = XChaCha20Poly1305::new_from_slice(&key).map_err(|_| CryptoError::Unavailable)?;
    cipher
        .decrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ciphertext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| CryptoError::AuthenticationFailed)
}

pub fn invite_hash(invite_secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("rimeflow-invite-v1:{invite_secret}").as_bytes());
    hex(&hasher.finalize())
}

pub fn create_invite(
    own: &IdentityKeys,
    now_unix_ms: i64,
    ttl_ms: i64,
) -> Result<InviteBundle, CryptoError> {
    let ttl = if ttl_ms == 0 {
        DEFAULT_INVITE_TTL_MS
    } else {
        ttl_ms
    };
    if !(1..=MAX_INVITE_TTL_MS).contains(&ttl) {
        return Err(CryptoError::InvalidInput);
    }
    let _ = own.signing_key()?;
    let invite_secret = b64(&random_bytes::<32>());
    let invite_id = format!("inv_{}", hex(&random_bytes::<16>()));
    let expires_at_unix_ms = now_unix_ms.saturating_add(ttl);
    let payload = PairingInvitePayload {
        version: PROTOCOL_VERSION,
        invite_id: invite_id.clone(),
        inviter_device_id: own.device_id.clone(),
        inviter_display_name: own.display_name.clone(),
        inviter_platform: own.platform,
        inviter_ed25519_public_key: own.ed25519_public_key.clone(),
        inviter_x25519_public_key: own.x25519_public_key.clone(),
        created_at_unix_ms: now_unix_ms,
        expires_at_unix_ms,
    };
    let invite_hash = invite_hash(&invite_secret);
    let invite_payload = serde_json::to_string(&payload).map_err(|_| CryptoError::InvalidInput)?;
    Ok(InviteBundle {
        invite_id,
        invite_secret,
        invite_hash,
        invite_payload,
        expires_at_unix_ms,
    })
}

pub fn accept_invite(
    joiner: &IdentityKeys,
    invite_id: &str,
    invite_payload_json: &str,
    now_unix_ms: i64,
) -> Result<String, CryptoError> {
    let payload: PairingInvitePayload =
        serde_json::from_str(invite_payload_json).map_err(|_| CryptoError::InvalidPayload)?;
    if payload.version != PROTOCOL_VERSION || payload.invite_id != invite_id {
        return Err(CryptoError::InvalidInvite);
    }
    if payload.inviter_device_id == joiner.device_id {
        return Err(CryptoError::InvalidInvite);
    }
    if payload.expires_at_unix_ms <= now_unix_ms {
        return Err(CryptoError::Expired);
    }
    let _ = decode_ed_key(&payload.inviter_ed25519_public_key)?;
    let _ = decode_fixed::<32>(&payload.inviter_x25519_public_key)?;

    let signing = joiner.signing_key()?;
    let mut join = PairingJoinPayload {
        version: PROTOCOL_VERSION,
        invite_id: invite_id.to_owned(),
        joiner_device_id: joiner.device_id.clone(),
        joiner_display_name: joiner.display_name.clone(),
        joiner_platform: joiner.platform,
        joiner_ed25519_public_key: joiner.ed25519_public_key.clone(),
        joiner_x25519_public_key: joiner.x25519_public_key.clone(),
        nonce: b64(&random_bytes::<16>()),
        sent_at_unix_ms: now_unix_ms,
        signature: String::new(),
    };
    let signature = signing.sign(join.transcript().as_bytes());
    join.signature = b64(&signature.to_bytes());
    serde_json::to_string(&join).map_err(|_| CryptoError::InvalidInput)
}

pub fn inspect_join_payload(join_payload_json: &str) -> Result<PairingJoinPayload, CryptoError> {
    let join: PairingJoinPayload =
        serde_json::from_str(join_payload_json).map_err(|_| CryptoError::InvalidPayload)?;
    if join.version != PROTOCOL_VERSION {
        return Err(CryptoError::UnsupportedProtocolVersion);
    }
    if join.invite_id.is_empty()
        || join.joiner_device_id.is_empty()
        || join.joiner_device_id.len() > 128
    {
        return Err(CryptoError::InvalidInvite);
    }
    if derive_device_id(&join.joiner_ed25519_public_key)? != join.joiner_device_id {
        return Err(CryptoError::InvalidKey);
    }
    let joiner_key = decode_ed_key(&join.joiner_ed25519_public_key)?;
    let _ = decode_fixed::<32>(&join.joiner_x25519_public_key)?;
    let signature = decode_signature(&join.signature)?;
    joiner_key
        .verify(join.transcript().as_bytes(), &signature)
        .map_err(|_| CryptoError::InvalidSignature)?;
    Ok(join)
}

pub fn confirm_invite(
    inviter: &IdentityKeys,
    invite_id: &str,
    group_id: &str,
    join_payload_json: &str,
    now_unix_ms: i64,
) -> Result<String, CryptoError> {
    if group_id.trim().is_empty() || group_id.len() > 128 {
        return Err(CryptoError::InvalidInput);
    }
    let join: PairingJoinPayload =
        serde_json::from_str(join_payload_json).map_err(|_| CryptoError::InvalidPayload)?;
    if join.version != PROTOCOL_VERSION || join.invite_id != invite_id {
        return Err(CryptoError::InvalidInvite);
    }
    if join.joiner_device_id == inviter.device_id {
        return Err(CryptoError::InvalidInvite);
    }

    let joiner_key = decode_ed_key(&join.joiner_ed25519_public_key)?;
    let _ = decode_fixed::<32>(&join.joiner_x25519_public_key)?;
    let joiner_signature = decode_signature(&join.signature)?;
    joiner_key
        .verify(join.transcript().as_bytes(), &joiner_signature)
        .map_err(|_| CryptoError::InvalidSignature)?;

    let signing = inviter.signing_key()?;
    let mut confirm = PairingConfirmPayload {
        version: PROTOCOL_VERSION,
        invite_id: invite_id.to_owned(),
        group_id: group_id.to_owned(),
        inviter_device_id: inviter.device_id.clone(),
        joiner_device_id: join.joiner_device_id.clone(),
        inviter_ed25519_public_key: inviter.ed25519_public_key.clone(),
        inviter_x25519_public_key: inviter.x25519_public_key.clone(),
        confirmed_at_unix_ms: now_unix_ms,
        signature: String::new(),
    };
    let signature = signing.sign(confirm.transcript().as_bytes());
    confirm.signature = b64(&signature.to_bytes());
    serde_json::to_string(&confirm).map_err(|_| CryptoError::InvalidInput)
}

pub fn verify_confirm(
    invite_payload_json: &str,
    joiner_device_id: &str,
    confirm_payload_json: &str,
) -> Result<VerifiedConfirm, CryptoError> {
    let invite: PairingInvitePayload =
        serde_json::from_str(invite_payload_json).map_err(|_| CryptoError::InvalidPayload)?;
    let confirm: PairingConfirmPayload =
        serde_json::from_str(confirm_payload_json).map_err(|_| CryptoError::InvalidPayload)?;
    if invite.version != PROTOCOL_VERSION || confirm.version != PROTOCOL_VERSION {
        return Err(CryptoError::UnsupportedProtocolVersion);
    }
    if confirm.invite_id != invite.invite_id
        || confirm.joiner_device_id != joiner_device_id
        || confirm.inviter_device_id != invite.inviter_device_id
        || confirm.inviter_ed25519_public_key != invite.inviter_ed25519_public_key
        || confirm.inviter_x25519_public_key != invite.inviter_x25519_public_key
        || confirm.group_id.trim().is_empty()
    {
        return Err(CryptoError::InvalidInvite);
    }

    let inviter_key = decode_ed_key(&invite.inviter_ed25519_public_key)?;
    let _ = decode_fixed::<32>(&invite.inviter_x25519_public_key)?;
    let signature = decode_signature(&confirm.signature)?;
    inviter_key
        .verify(confirm.transcript().as_bytes(), &signature)
        .map_err(|_| CryptoError::InvalidSignature)?;

    Ok(VerifiedConfirm {
        group_id: confirm.group_id,
        inviter: PeerPublic {
            device_id: invite.inviter_device_id,
            ed25519_public_key: invite.inviter_ed25519_public_key,
            x25519_public_key: invite.inviter_x25519_public_key,
        },
        joiner_device_id: confirm.joiner_device_id,
    })
}

pub fn issue_member_cert(
    owner: &IdentityKeys,
    group_id: &str,
    member: &PeerPublic,
    now_unix_ms: i64,
) -> Result<String, CryptoError> {
    if group_id.trim().is_empty() || group_id.len() > 128 {
        return Err(CryptoError::InvalidInput);
    }
    if derive_device_id(&member.ed25519_public_key)? != member.device_id {
        return Err(CryptoError::InvalidKey);
    }
    let _ = member.verifying_key()?;
    let _ = member.x25519_public()?;
    let signing = owner.signing_key()?;
    let mut cert = MemberCertificate {
        version: PROTOCOL_VERSION,
        group_id: group_id.to_owned(),
        owner_device_id: owner.device_id.clone(),
        device_id: member.device_id.clone(),
        ed25519_public_key: member.ed25519_public_key.clone(),
        x25519_public_key: member.x25519_public_key.clone(),
        issued_at_unix_ms: now_unix_ms,
        signature: String::new(),
    };
    let signature = signing.sign(cert.transcript().as_bytes());
    cert.signature = b64(&signature.to_bytes());
    serde_json::to_string(&cert).map_err(|_| CryptoError::InvalidInput)
}

pub fn verify_member_cert(
    owner: &PeerPublic,
    group_id: &str,
    member: &PeerPublic,
    cert_json: &str,
) -> Result<(), CryptoError> {
    let cert: MemberCertificate =
        serde_json::from_str(cert_json).map_err(|_| CryptoError::InvalidPayload)?;
    if cert.version != PROTOCOL_VERSION {
        return Err(CryptoError::UnsupportedProtocolVersion);
    }
    if cert.group_id != group_id
        || cert.owner_device_id != owner.device_id
        || cert.device_id != member.device_id
        || cert.ed25519_public_key != member.ed25519_public_key
        || cert.x25519_public_key != member.x25519_public_key
    {
        return Err(CryptoError::InvalidInvite);
    }
    if derive_device_id(&member.ed25519_public_key)? != member.device_id {
        return Err(CryptoError::InvalidKey);
    }
    let _ = member.x25519_public()?;
    let owner_key = owner.verifying_key()?;
    let signature = decode_signature(&cert.signature)?;
    owner_key
        .verify(cert.transcript().as_bytes(), &signature)
        .map_err(|_| CryptoError::InvalidSignature)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(name: &str) -> IdentityKeys {
        generate_identity(name, Platform::Macos).expect("identity")
    }

    #[test]
    fn identity_derives_stable_device_id_and_encodes_keys() {
        let first = identity("Alice");
        let second = identity("Alice");
        assert_ne!(first.device_id, second.device_id);
        assert!(first.device_id.starts_with("dev_"));
        assert_eq!(first.device_id.len(), 36);
        assert_eq!(first.ed25519_public_key.len(), 43);
        assert_eq!(first.x25519_public_key.len(), 43);
        assert_eq!(first.ed25519_secret_key.len(), 43);
        assert_eq!(first.x25519_secret_key.len(), 43);
        assert!(first.signing_key().is_ok());
        assert!(first.x25519_secret().is_ok());
    }

    #[test]
    fn sealed_envelope_round_trips_between_devices() {
        let alice = identity("Alice");
        let bob = identity("Bob");
        let bob_peer = bob.to_peer();
        let envelope = seal_envelope(
            &alice,
            &bob_peer,
            &SealParams {
                kind: MessageKind::Clipboard,
                group_id: "grp_test",
                plaintext: br#"{"text":"hello from RimeFlow"}"#,
                now_unix_ms: 1_700_000_000_000,
                ttl_ms: 0,
            },
        )
        .expect("seal");

        assert_eq!(envelope.protocol_version, PROTOCOL_VERSION);
        assert_eq!(envelope.body.cipher_suite, CIPHER_SUITE);
        assert_eq!(envelope.sender_device_id, alice.device_id);
        assert_eq!(
            envelope.recipient_device_id.as_deref(),
            Some(bob.device_id.as_str())
        );
        assert!(envelope.signature.is_some());
        assert!(envelope.body.ciphertext.len() > 40);

        let opened = open_envelope(&bob, &alice.to_peer(), &envelope).expect("open");
        assert_eq!(opened, br#"{"text":"hello from RimeFlow"}"#);
    }

    #[test]
    fn pairwise_key_is_symmetric_and_bound_to_device_ids() {
        let alice = identity("Alice");
        let bob = identity("Bob");
        let alice_to_bob = pairwise_key(&alice, &bob.to_peer()).expect("alice key");
        let bob_to_alice = pairwise_key(&bob, &alice.to_peer()).expect("bob key");
        assert_eq!(alice_to_bob, bob_to_alice);

        let carol = identity("Carol");
        let alice_to_carol = pairwise_key(&alice, &carol.to_peer()).expect("carol key");
        assert_ne!(alice_to_bob, alice_to_carol);
    }

    #[test]
    fn nonce_is_unique_per_envelope() {
        let alice = identity("Alice");
        let bob = identity("Bob");
        let params = || SealParams {
            kind: MessageKind::Clipboard,
            group_id: "grp_test",
            plaintext: b"same plaintext",
            now_unix_ms: 1_700_000_000_000,
            ttl_ms: 60_000,
        };
        let first = seal_envelope(&alice, &bob.to_peer(), &params()).expect("first");
        let second = seal_envelope(&alice, &bob.to_peer(), &params()).expect("second");
        assert_ne!(first.message_id, second.message_id);
        assert_ne!(first.body.nonce, second.body.nonce);
        assert_ne!(first.body.ciphertext, second.body.ciphertext);
    }

    #[test]
    fn tampering_with_ciphertext_or_metadata_is_rejected() {
        let alice = identity("Alice");
        let bob = identity("Bob");
        let mut envelope = seal_envelope(
            &alice,
            &bob.to_peer(),
            &SealParams {
                kind: MessageKind::Clipboard,
                group_id: "grp_test",
                plaintext: b"secret",
                now_unix_ms: 1_700_000_000_000,
                ttl_ms: 60_000,
            },
        )
        .expect("seal");

        let mut tampered = envelope.clone();
        let mut ciphertext = URL_SAFE_NO_PAD
            .decode(&tampered.body.ciphertext)
            .expect("decode");
        ciphertext[0] ^= 0x01;
        tampered.body.ciphertext = b64(&ciphertext);
        assert_eq!(
            open_envelope(&bob, &alice.to_peer(), &tampered),
            Err(CryptoError::InvalidSignature)
        );

        // Even a correctly re-signed envelope with modified ciphertext must fail
        // AEAD authentication without revealing plaintext.
        let resigning = alice.signing_key().expect("alice signing key");
        let signature = resigning.sign(envelope_signature_input(&tampered).as_bytes());
        tampered.signature = Some(b64(&signature.to_bytes()));
        assert_eq!(
            open_envelope(&bob, &alice.to_peer(), &tampered),
            Err(CryptoError::AuthenticationFailed)
        );

        envelope.message_id = "msg_tampered".to_owned();
        assert_eq!(
            open_envelope(&bob, &alice.to_peer(), &envelope),
            Err(CryptoError::InvalidSignature)
        );
    }

    #[test]
    fn wrong_recipient_and_sender_are_rejected() {
        let alice = identity("Alice");
        let bob = identity("Bob");
        let carol = identity("Carol");
        let envelope = seal_envelope(
            &alice,
            &bob.to_peer(),
            &SealParams {
                kind: MessageKind::Clipboard,
                group_id: "grp_test",
                plaintext: b"secret",
                now_unix_ms: 1_700_000_000_000,
                ttl_ms: 60_000,
            },
        )
        .expect("seal");

        assert_eq!(
            open_envelope(&carol, &alice.to_peer(), &envelope),
            Err(CryptoError::RecipientMismatch)
        );
        assert_eq!(
            open_envelope(&bob, &carol.to_peer(), &envelope),
            Err(CryptoError::SenderMismatch)
        );
        let forged_sender = PeerPublic {
            device_id: carol.device_id.clone(),
            ed25519_public_key: carol.ed25519_public_key.clone(),
            x25519_public_key: carol.x25519_public_key.clone(),
        };
        let mut forged = envelope.clone();
        forged.sender_device_id = forged_sender.device_id.clone();
        assert_eq!(
            open_envelope(&bob, &forged_sender, &forged),
            Err(CryptoError::InvalidSignature)
        );
    }

    #[test]
    fn pairing_flow_binds_keys_with_signatures() {
        let inviter = identity("Inviter");
        let joiner = identity("Joiner");
        let now = 1_700_000_000_000;
        let bundle = create_invite(&inviter, now, 0).expect("invite");
        assert_eq!(bundle.invite_hash, invite_hash(&bundle.invite_secret));
        assert_eq!(bundle.invite_hash.len(), 64);
        assert_eq!(bundle.expires_at_unix_ms, now + DEFAULT_INVITE_TTL_MS);

        let join_payload = accept_invite(
            &joiner,
            &bundle.invite_id,
            &bundle.invite_payload,
            now + 1_000,
        )
        .expect("accept");
        let join: PairingJoinPayload = serde_json::from_str(&join_payload).expect("join json");
        assert_eq!(join.joiner_device_id, joiner.device_id);
        assert_eq!(join.joiner_x25519_public_key, joiner.x25519_public_key);

        let confirm_payload = confirm_invite(
            &inviter,
            &bundle.invite_id,
            "grp_pair_1",
            &join_payload,
            now + 2_000,
        )
        .expect("confirm");
        let verified = verify_confirm(&bundle.invite_payload, &joiner.device_id, &confirm_payload)
            .expect("verify");
        assert_eq!(verified.group_id, "grp_pair_1");
        assert_eq!(verified.inviter.device_id, inviter.device_id);
        assert_eq!(
            verified.inviter.x25519_public_key,
            inviter.x25519_public_key
        );

        let sealed = seal_envelope(
            &joiner,
            &verified.inviter,
            &SealParams {
                kind: MessageKind::Clipboard,
                group_id: &verified.group_id,
                plaintext: b"paired",
                now_unix_ms: now + 3_000,
                ttl_ms: 60_000,
            },
        )
        .expect("seal after pair");
        assert_eq!(
            open_envelope(&inviter, &joiner.to_peer(), &sealed).expect("open after pair"),
            b"paired"
        );
    }

    #[test]
    fn pairing_rejects_tampered_payloads_and_expired_invites() {
        let inviter = identity("Inviter");
        let joiner = identity("Joiner");
        let now = 1_700_000_000_000;
        let bundle = create_invite(&inviter, now, 60_000).expect("invite");

        assert_eq!(
            accept_invite(
                &joiner,
                &bundle.invite_id,
                &bundle.invite_payload,
                now + 60_000
            ),
            Err(CryptoError::Expired)
        );

        let join_payload = accept_invite(
            &joiner,
            &bundle.invite_id,
            &bundle.invite_payload,
            now + 1_000,
        )
        .expect("accept");
        let mut tampered_join: PairingJoinPayload =
            serde_json::from_str(&join_payload).expect("join json");
        tampered_join.nonce = b64(&[9u8; 16]);
        let tampered_json = serde_json::to_string(&tampered_join).expect("serialize");
        assert_eq!(
            confirm_invite(
                &inviter,
                &bundle.invite_id,
                "grp_pair_1",
                &tampered_json,
                now + 2_000
            ),
            Err(CryptoError::InvalidSignature)
        );

        let confirm_payload = confirm_invite(
            &inviter,
            &bundle.invite_id,
            "grp_pair_1",
            &join_payload,
            now + 2_000,
        )
        .expect("confirm");
        let mut tampered_confirm: PairingConfirmPayload =
            serde_json::from_str(&confirm_payload).expect("confirm json");
        tampered_confirm.group_id = "grp_other".to_owned();
        let tampered_confirm_json = serde_json::to_string(&tampered_confirm).expect("serialize");
        assert_eq!(
            verify_confirm(
                &bundle.invite_payload,
                &joiner.device_id,
                &tampered_confirm_json
            ),
            Err(CryptoError::InvalidSignature)
        );
        assert_eq!(
            verify_confirm(&bundle.invite_payload, "dev_wrong", &confirm_payload),
            Err(CryptoError::InvalidInvite)
        );
    }

    #[test]
    fn invite_hash_matches_server_documented_derivation() {
        let secret = "sample-invite-secret";
        let expected = {
            let mut hasher = Sha256::new();
            hasher.update(b"rimeflow-invite-v1:sample-invite-secret");
            let digest = hasher.finalize();
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        assert_eq!(invite_hash(secret), expected);
    }
}
