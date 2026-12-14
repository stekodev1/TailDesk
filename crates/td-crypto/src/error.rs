//! Error types for `td-crypto`.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid key length: expected 32 bytes, got {0}")]
    InvalidKeyLength(usize),

    #[error("Certificate generation error: {0}")]
    CertGen(String),

    #[error("Password hashing error: {0}")]
    PasswordHash(String),

    #[error("PAKE exchange failed: {0}")]
    Pake(String),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

pub type CryptoResult<T> = Result<T, CryptoError>;
