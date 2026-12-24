//! Structured application errors.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PortNetError {
    #[error("discovery failed: {0}")]
    Discovery(String),

    #[error("process {0} not found")]
    ProcessNotFound(u32),

    #[error("port {0} is out of range (1-65535)")]
    InvalidPort(u32),

    #[error("invalid PID '{0}'")]
    InvalidPid(String),

    #[error("process {pid} is protected and cannot be terminated ({reason})")]
    ProtectedProcess { pid: u32, reason: String },

    #[error("permission denied: cannot access process {pid} information")]
    PermissionDenied { pid: u32 },

    #[error("termination of process {pid} failed: {reason}")]
    TerminateFailed { pid: u32, reason: String },

    #[error("process {pid} did not exit within {secs}s")]
    TerminateTimeout { pid: u32, secs: u64 },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, PortNetError>;
