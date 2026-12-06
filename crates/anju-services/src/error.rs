//! Error types for `anju-services` Linux desktop integrations.

use std::path::PathBuf;

use thiserror::Error;

/// Unified error type returned by `anju-services` subsystems.
#[derive(Debug, Error)]
pub enum ServiceError {
    /// Filesystem I/O failure.
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Failed to parse TOML configuration.
    #[error("failed to parse configuration at {path}: {source}")]
    ConfigParse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    /// Failed to serialize TOML configuration.
    #[error("failed to serialize configuration: {0}")]
    ConfigSerialize(#[from] toml::ser::Error),

    /// Application or command launch failure.
    #[error("failed to launch command '{command}': {reason}")]
    Launch { command: String, reason: String },

    /// External CLI tool invocation failed (`wpctl`, `nmcli`, `systemctl`).
    #[error("external tool '{program}' failed: {reason}")]
    CommandFailed { program: String, reason: String },

    /// D-Bus communication or service registration error.
    #[error("D-Bus error: {0}")]
    Dbus(#[from] zbus::Error),

    /// Background service runtime failed to initialize.
    #[error("failed to start service runtime: {0}")]
    RuntimeInit(String),
}
