use std::path::PathBuf;

use thiserror::Error;

/// Result type used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors shown to the user. Messages must never contain secret values.
#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),

    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{path}: {source}")]
    Toml {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("crypto error: {0}")]
    Crypto(String),

    #[error("parse error: {0}")]
    Parse(String),

    #[error("insecure permissions on {path}: expected {expected:04o}, found {found:04o}")]
    InsecurePermissions {
        path: PathBuf,
        expected: u32,
        found: u32,
    },

    #[error("invalid profile name: {0}")]
    InvalidProfile(String),

    #[error("profile not found: {0}")]
    ProfileNotFound(String),

    #[error("identity not found; run `sheath init` first")]
    IdentityNotFound,

    #[error("identity is locked; set SHEATH_IDENTITY_PASSPHRASE_FILE or run in a terminal")]
    IdentityLocked,

    #[error("no passphrase available; set SHEATH_IDENTITY_PASSPHRASE_FILE or run in a terminal")]
    NoPassphrase,

    #[error("editor exited with status {0}")]
    EditorFailed(String),

    #[error("program not found: {0}")]
    ProgramNotFound(String),

    #[error("program path is not executable: {0}")]
    ProgramNotExecutable(String),

    #[error("PATH is not set; use an absolute program path or define PATH in the profile")]
    PathNotSet,
}

impl Error {
    /// Attaches a path to an I/O error.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// Attaches a path to a TOML parse error.
    pub fn toml(path: impl Into<PathBuf>, source: toml::de::Error) -> Self {
        Self::Toml {
            path: path.into(),
            source,
        }
    }

    /// Creates a user-facing message.
    pub fn msg(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}
