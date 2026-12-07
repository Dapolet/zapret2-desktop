use std::path::PathBuf;

use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("invalid strategy bundle: {0}")]
    Bundle(String),

    #[error("network error: {0}")]
    Network(String),

    #[error("daemon not reachable: {0}")]
    Daemon(String),

    #[error("operation not permitted: {0}")]
    Permission(String),

    #[error("not supported on this platform: {0}")]
    Unsupported(String),

    #[error("{0}")]
    Other(String),
}

impl From<anyhow::Error> for Error {
    fn from(value: anyhow::Error) -> Self {
        Error::Other(value.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Error::Config(value.to_string())
    }
}

impl From<toml::de::Error> for Error {
    fn from(value: toml::de::Error) -> Self {
        Error::Config(value.to_string())
    }
}

impl From<toml::ser::Error> for Error {
    fn from(value: toml::ser::Error) -> Self {
        Error::Config(value.to_string())
    }
}

impl From<reqwest::Error> for Error {
    fn from(value: reqwest::Error) -> Self {
        Error::Network(value.to_string())
    }
}

impl Error {
    pub fn config(message: impl Into<String>) -> Self {
        Error::Config(message.into())
    }

    pub fn bundle(message: impl Into<String>) -> Self {
        Error::Bundle(message.into())
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Error::Unsupported(message.into())
    }

    pub fn permission(message: impl Into<String>) -> Self {
        Error::Permission(message.into())
    }

    pub fn daemon(message: impl Into<String>) -> Self {
        Error::Daemon(message.into())
    }
}

pub fn path_display(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

pub fn path_join(base: &std::path::Path, child: impl AsRef<std::path::Path>) -> PathBuf {
    base.join(child)
}
