// SPDX-License-Identifier: GPL-3.0-or-later
//! Error types used across RiceKit.
//!
//! All fallible operations return [`Result<T>`], which is an alias for
//! [`std::result::Result`] with [`RiceKitError`] as the error type. Keeping a
//! single error type lets the CLI render consistent messages while the core
//! stays independent of the presentation layer.

use std::path::PathBuf;

use thiserror::Error;

/// Convenience result alias for every RiceKit operation.
pub type Result<T> = std::result::Result<T, RiceKitError>;

/// Errors produced by the manifest subsystem.
#[derive(Debug, Error)]
pub enum RiceKitError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid TOML: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("cannot serialize TOML: {0}")]
    TomlSer(#[from] toml::ser::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("directory walk failed: {0}")]
    WalkDir(#[from] walkdir::Error),

    #[error("path prefix error: {0}")]
    StripPrefix(#[from] std::path::StripPrefixError),

    #[error("{0}")]
    Manifest(String),

    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    Compatibility(String),

    #[error("{0}")]
    Dependencies(String),

    #[error("{0}")]
    Security(String),

    #[error("{0}")]
    Apply(String),

    #[error("{0}")]
    Backup(String),

    #[error("{0}")]
    Rollback(String),

    #[error("{0}")]
    State(String),

    #[error("{0}")]
    System(String),

    #[error("operation cancelled by the user")]
    Cancelled,

    #[error("application plan expired: reviewed {reviewed}, current {current}: {message}")]
    StalePlan {
        reviewed: String,
        current: String,
        message: String,
    },

    #[error("another RiceKit operation is already in progress (lock file: {0})")]
    Busy(PathBuf),

    #[error("{0}")]
    RecoveryRequired(String),
}

impl RiceKitError {
    pub fn manifest(message: impl Into<String>) -> Self {
        Self::Manifest(message.into())
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation(message.into())
    }

    pub fn security(message: impl Into<String>) -> Self {
        Self::Security(message.into())
    }

    pub fn apply(message: impl Into<String>) -> Self {
        Self::Apply(message.into())
    }

    pub fn backup(message: impl Into<String>) -> Self {
        Self::Backup(message.into())
    }

    pub fn rollback(message: impl Into<String>) -> Self {
        Self::Rollback(message.into())
    }

    pub fn state(message: impl Into<String>) -> Self {
        Self::State(message.into())
    }
}
