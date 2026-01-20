//! Transport abstraction for routing commands to Unity.

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::models::{normalize_unity_response, McpResponse};
use crate::transport::PluginHub;

/// Transport mode for Unity communication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    /// HTTP/WebSocket transport (modern)
    Http,
    /// STDIO/TCP transport (legacy)
    Stdio,
}

impl TransportMode {
    /// Get the current transport mode from environment.
    pub fn from_env() -> Self {
        match std::env::var("UNITY_MCP_TRANSPORT")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "http" => Self::Http,
            _ => Self::Stdio,
        }
    }

    /// Check if HTTP transport is active.
    pub fn is_http(&self) -> bool {
        matches!(self, Self::Http)
    }
}

/// Context for sending commands to Unity.
pub struct UnityTransportContext {
    pub plugin_hub: Option<Arc<PluginHub>>,
    pub transport_mode: TransportMode,
}

impl UnityTransportContext {
    /// Create a new transport context.
    pub fn new(plugin_hub: Option<Arc<PluginHub>>) -> Self {
        Self {
            plugin_hub,
            transport_mode: TransportMode::from_env(),
        }
    }

    /// Send a command to Unity with instance routing.
    pub async fn send_command(
        &self,
        unity_instance: Option<&str>,
        command_type: &str,
        params: HashMap<String, Value>,
    ) -> Result<McpResponse> {
        match self.transport_mode {
            TransportMode::Http => {
                let hub = self
                    .plugin_hub
                    .as_ref()
                    .ok_or_else(|| Error::Transport("PluginHub not configured".to_string()))?;

                hub.send_command_for_instance(unity_instance, command_type, params)
                    .await
            }
            TransportMode::Stdio => {
                // For STDIO transport, we need to use the legacy TCP connection
                // This will be implemented in the legacy module
                use crate::transport::legacy::send_command_stdio;
                send_command_stdio(unity_instance, command_type, params).await
            }
        }
    }
}

/// Send a command using the appropriate transport.
///
/// This is the main entry point for tools to communicate with Unity.
pub async fn send_with_unity_instance(
    ctx: &UnityTransportContext,
    unity_instance: Option<&str>,
    command_type: &str,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    ctx.send_command(unity_instance, command_type, params).await
}

/// Simplified send function that creates a response from raw JSON.
pub fn response_from_raw(raw: Value) -> McpResponse {
    normalize_unity_response(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transport_mode_from_env() {
        // Default should be STDIO
        std::env::remove_var("UNITY_MCP_TRANSPORT");
        assert_eq!(TransportMode::from_env(), TransportMode::Stdio);

        std::env::set_var("UNITY_MCP_TRANSPORT", "http");
        assert_eq!(TransportMode::from_env(), TransportMode::Http);

        std::env::set_var("UNITY_MCP_TRANSPORT", "HTTP");
        assert_eq!(TransportMode::from_env(), TransportMode::Http);

        std::env::set_var("UNITY_MCP_TRANSPORT", "stdio");
        assert_eq!(TransportMode::from_env(), TransportMode::Stdio);

        // Cleanup
        std::env::remove_var("UNITY_MCP_TRANSPORT");
    }
}
