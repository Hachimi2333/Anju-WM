//! Structured error types for the `anju-flutter` embedder crate.

use std::path::PathBuf;

use anju_flutter_sys as sys;
use thiserror::Error;

/// Errors produced while configuring, starting, or interacting with `libflutter_engine.so`.
#[derive(Debug, Error)]
pub enum FlutterError {
    /// A Flutter C API call returned a non-success `FlutterEngineResult`.
    #[error("flutter engine call '{operation}' failed: {reason} (code {code})")]
    EngineResult {
        operation: &'static str,
        code: u32,
        reason: &'static str,
    },

    /// The engine has already been shut down or was not initialized.
    #[error("flutter engine is not running")]
    NotRunning,

    /// An expected asset, ICU data file, or AOT ELF bundle path was missing or invalid.
    #[error("invalid engine asset path ({label}): {path}")]
    InvalidPath { label: &'static str, path: PathBuf },

    /// A string argument passed across FFI contained an interior NUL byte.
    #[error("FFI string '{field}' contained an interior NUL byte")]
    InteriorNul { field: &'static str },

    /// The engine binary was compiled for AOT mode, but no `aot_elf_path` was provided.
    #[error("libflutter_engine.so requires AOT compiled Dart code (libapp.so), but no aot_elf_path was provided")]
    MissingAotSnapshot,

    /// A `calloop` event source or ping could not be created or registered.
    #[error("calloop integration error: {0}")]
    Calloop(String),

    /// JSON serialization or deserialization failed for a platform channel message.
    #[error("platform channel JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Binary decoding failed for a Flutter `StandardMessageCodec` / `StandardMethodCodec` message.
    #[error("standard codec decode error: {0}")]
    StandardCodec(String),

    /// Window metrics or texture dimensions were invalid (for example zero or overflowing `i32`).
    #[error("invalid dimensions: {0}")]
    InvalidDimensions(String),
}

impl FlutterError {
    /// Convert a raw `FlutterEngineResult` into `Result<(), FlutterError>`.
    #[allow(non_upper_case_globals)]
    pub(crate) fn check_result(
        operation: &'static str,
        result: sys::FlutterEngineResult,
    ) -> Result<(), Self> {
        if result == sys::FlutterEngineResult_kSuccess {
            return Ok(());
        }

        let reason = match result {
            sys::FlutterEngineResult_kInvalidLibraryVersion => "invalid library version",
            sys::FlutterEngineResult_kInvalidArguments => "invalid arguments",
            sys::FlutterEngineResult_kInternalInconsistency => "internal inconsistency",
            _ => "unknown engine error",
        };

        Err(Self::EngineResult {
            operation,
            code: result,
            reason,
        })
    }
}
