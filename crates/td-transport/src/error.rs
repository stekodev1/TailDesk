//! Error types for `td-transport`.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Crypto error: {0}")]
    Crypto(#[from] td_crypto::CryptoError),

    #[error("TLS error: {0}")]
    Tls(#[from] rustls::Error),

    #[error("QUIC connect error: {0}")]
    Connect(#[from] quinn::ConnectError),

    #[error("QUIC connection error: {0}")]
    Connection(#[from] quinn::ConnectionError),

    #[error("QUIC write error: {0}")]
    Write(#[from] quinn::WriteError),

    #[error("QUIC read error: {0}")]
    Read(#[from] quinn::ReadExactError),

    #[error("QUIC datagram error: {0}")]
    Datagram(#[from] quinn::SendDatagramError),

    #[error("Protobuf decode error: {0}")]
    ProtoDecode(#[from] prost::DecodeError),

    #[error("Incompatible protocol version: local {local_major}.{local_minor}, remote {remote_major}.{remote_minor}")]
    IncompatibleVersion {
        local_major: u32,
        local_minor: u32,
        remote_major: u32,
        remote_minor: u32,
    },

    #[error("Authentication rejected: {reason}")]
    AuthRejected {
        reason: String,
        retry_after_secs: u32,
        attempts_remaining: u32,
    },

    #[error("Unexpected protocol message: {0}")]
    UnexpectedMessage(String),

    #[error("Invalid datagram header: {0}")]
    InvalidDatagram(String),

    #[error("Channel closed")]
    Closed,
}

pub type TransportResult<T> = Result<T, TransportError>;
