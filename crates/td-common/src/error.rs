//! Shared error types for TailDesk crates.

use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TdError {
    #[error("I/O error at {path}: {source}")]
    IoPath {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration parse error: {0}")]
    ConfigDeserialize(#[from] toml::de::Error),

    #[error("Configuration serialize error: {0}")]
    ConfigSerialize(#[from] toml::ser::Error),

    #[error("Could not determine OS application directories")]
    NoAppDirs,

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
}

pub type TdResult<T> = Result<T, TdError>;
