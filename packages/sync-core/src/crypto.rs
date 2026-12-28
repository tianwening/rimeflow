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
}

/// Boundary for a future audited crypto implementation.
///
/// Phase 0 intentionally ships no algorithm implementation. Client adapters
/// inject a reviewed implementation only after the threat model and protocol
/// interoperability tests are complete.
pub trait CryptoProvider {
    fn seal(&self, plaintext: &[u8], associated_data: &[u8]) -> Result<SealedPayload, CryptoError>;
    fn open(&self, sealed: &SealedPayload, associated_data: &[u8]) -> Result<Vec<u8>, CryptoError>;
}
