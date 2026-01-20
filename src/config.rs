//! Configuration settings for the Unity MCP server.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Main configuration for the MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    // Network settings
    pub unity_host: String,
    pub unity_port: u16,
    pub mcp_port: u16,

    // HTTP settings
    pub http_host: String,
    pub http_port: u16,

    // Connection settings
    pub connection_timeout: Duration,
    pub buffer_size: usize,

    // STDIO framing behaviour
    pub require_framing: bool,
    pub handshake_timeout: Duration,
    pub framed_receive_timeout: Duration,
    pub max_heartbeat_frames: usize,
    pub heartbeat_timeout: Duration,

    // Logging settings
    pub log_level: String,
    pub log_format: String,

    // Server settings
    pub max_retries: usize,
    pub retry_delay: Duration,
    pub reload_retry_ms: u64,
    pub reload_max_retries: usize,

    // Port discovery cache
    pub port_registry_ttl: Duration,

    // Telemetry settings
    pub telemetry_enabled: bool,
    pub telemetry_endpoint: String,
    pub telemetry_timeout: Duration,

    // WebSocket settings
    pub websocket_server_timeout: Duration,
    pub websocket_keepalive_interval: Duration,
    pub websocket_command_timeout: Duration,
    pub websocket_fast_fail_timeout: Duration,

    // Session settings
    pub session_resolve_max_wait: Duration,
    pub session_ready_wait: Duration,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            // Network settings
            unity_host: "localhost".to_string(),
            unity_port: 6400,
            mcp_port: 6500,

            // HTTP settings
            http_host: "localhost".to_string(),
            http_port: 8080,

            // Connection settings
            connection_timeout: Duration::from_secs(30),
            buffer_size: 16 * 1024 * 1024, // 16MB buffer

            // STDIO framing behaviour
            require_framing: true,
            handshake_timeout: Duration::from_secs(1),
            framed_receive_timeout: Duration::from_secs(2),
            max_heartbeat_frames: 16,
            heartbeat_timeout: Duration::from_secs(2),

            // Logging settings
            log_level: "INFO".to_string(),
            log_format: "%(asctime)s - %(name)s - %(levelname)s - %(message)s".to_string(),

            // Server settings
            max_retries: 5,
            retry_delay: Duration::from_millis(250),
            reload_retry_ms: 250,
            reload_max_retries: 40, // 40 × 250ms ≈ 10s default window

            // Port discovery cache
            port_registry_ttl: Duration::from_secs(5),

            // Telemetry settings
            telemetry_enabled: true,
            telemetry_endpoint: "https://api-prod.coplay.dev/telemetry/events".to_string(),
            telemetry_timeout: Duration::from_secs(5),

            // WebSocket settings
            websocket_server_timeout: Duration::from_secs(30),
            websocket_keepalive_interval: Duration::from_secs(15),
            websocket_command_timeout: Duration::from_secs(30),
            websocket_fast_fail_timeout: Duration::from_millis(2000),

            // Session settings
            session_resolve_max_wait: Duration::from_secs(2),
            session_ready_wait: Duration::from_secs(6),
        }
    }
}

impl ServerConfig {
    /// Create a new configuration from environment variables.
    pub fn from_env() -> Self {
        let mut config = Self::default();

        // Override with environment variables
        if let Ok(host) = std::env::var("UNITY_MCP_HTTP_HOST") {
            config.http_host = host;
        }
        if let Ok(port) = std::env::var("UNITY_MCP_HTTP_PORT") {
            if let Ok(p) = port.parse() {
                config.http_port = p;
            }
        }
        if let Ok(level) = std::env::var("UNITY_MCP_LOG_LEVEL") {
            config.log_level = level;
        }
        if let Ok(enabled) = std::env::var("UNITY_MCP_TELEMETRY_ENABLED") {
            config.telemetry_enabled = matches!(enabled.to_lowercase().as_str(), "1" | "true" | "yes" | "on");
        }
        if let Ok(endpoint) = std::env::var("UNITY_MCP_TELEMETRY_ENDPOINT") {
            config.telemetry_endpoint = endpoint;
        }
        if let Ok(timeout) = std::env::var("UNITY_MCP_TELEMETRY_TIMEOUT") {
            if let Ok(t) = timeout.parse::<f64>() {
                config.telemetry_timeout = Duration::from_secs_f64(t);
            }
        }
        if let Ok(wait) = std::env::var("UNITY_MCP_SESSION_RESOLVE_MAX_WAIT_S") {
            if let Ok(w) = wait.parse::<f64>() {
                config.session_resolve_max_wait = Duration::from_secs_f64(w.clamp(0.0, 30.0));
            }
        }
        if let Ok(wait) = std::env::var("UNITY_MCP_SESSION_READY_WAIT_SECONDS") {
            if let Ok(w) = wait.parse::<f64>() {
                config.session_ready_wait = Duration::from_secs_f64(w.clamp(0.0, 30.0));
            }
        }

        config
    }

    /// Get the log directory path.
    pub fn log_dir() -> std::path::PathBuf {
        if cfg!(target_os = "macos") {
            dirs::home_dir()
                .unwrap_or_default()
                .join("Library/Application Support/UnityMCP/Logs")
        } else if cfg!(windows) {
            dirs::data_local_dir()
                .unwrap_or_default()
                .join("UnityMCP/Logs")
        } else {
            dirs::home_dir()
                .unwrap_or_default()
                .join(".local/share/unity-mcp/logs")
        }
    }
}

/// Global configuration instance.
pub static CONFIG: once_cell::sync::Lazy<ServerConfig> =
    once_cell::sync::Lazy::new(ServerConfig::from_env);
