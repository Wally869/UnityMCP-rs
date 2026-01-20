//! Error types for the Unity MCP server.

use thiserror::Error;

/// Main error type for Unity MCP operations.
#[derive(Error, Debug)]
pub enum Error {
    #[error("Connection error: {0}")]
    Connection(String),

    #[error("Unity instance not found: {0}")]
    InstanceNotFound(String),

    #[error("No Unity sessions available")]
    NoUnitySessions,

    #[error("Plugin disconnected: {0}")]
    PluginDisconnected(String),

    #[error("Command timeout: {0}")]
    Timeout(String),

    #[error("Transport error: {0}")]
    Transport(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Unity is reloading, please retry")]
    UnityReloading,

    #[error("Multiple Unity instances connected, please specify instance")]
    AmbiguousInstance,

    #[error("WebSocket error: {0}")]
    WebSocket(String),

    #[error("HTTP error: {0}")]
    Http(String),

    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),

    #[error("Tool execution error: {0}")]
    ToolExecution(String),

    #[error("Resource error: {0}")]
    Resource(String),

    #[error("{0}")]
    Other(String),
}

impl Error {
    /// Returns true if this error indicates a retry might succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Error::UnityReloading
                | Error::Timeout(_)
                | Error::PluginDisconnected(_)
                | Error::NoUnitySessions
        )
    }

    /// Get a hint for the error response.
    pub fn hint(&self) -> Option<&'static str> {
        if self.is_retryable() {
            Some("retry")
        } else {
            None
        }
    }
}

/// Result type alias for Unity MCP operations.
pub type Result<T> = std::result::Result<T, Error>;

// Conversions from common error types
impl From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        Error::Http(err.to_string())
    }
}

impl From<tokio::sync::oneshot::error::RecvError> for Error {
    fn from(err: tokio::sync::oneshot::error::RecvError) -> Self {
        Error::Other(err.to_string())
    }
}

impl From<tokio::time::error::Elapsed> for Error {
    fn from(err: tokio::time::error::Elapsed) -> Self {
        Error::Timeout(err.to_string())
    }
}

impl From<anyhow::Error> for Error {
    fn from(err: anyhow::Error) -> Self {
        Error::Other(err.to_string())
    }
}
