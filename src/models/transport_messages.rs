//! WebSocket message types for Unity plugin communication.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

use super::ToolDefinitionModel;

// =============================================================================
// Outgoing Messages (Server -> Plugin)
// =============================================================================

/// Welcome message sent when a plugin connects.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WelcomeMessage {
    #[serde(rename = "type")]
    pub msg_type: String,
    pub server_timeout: u32,
    pub keep_alive_interval: u32,
}

impl WelcomeMessage {
    pub fn new(server_timeout: u32, keep_alive_interval: u32) -> Self {
        Self {
            msg_type: "welcome".to_string(),
            server_timeout,
            keep_alive_interval,
        }
    }
}

/// Message confirming plugin registration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredMessage {
    #[serde(rename = "type")]
    pub msg_type: String,
    pub session_id: String,
}

impl RegisteredMessage {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            msg_type: "registered".to_string(),
            session_id: session_id.into(),
        }
    }
}

/// Command execution request sent to plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteCommandMessage {
    #[serde(rename = "type")]
    pub msg_type: String,
    pub id: String,
    pub name: String,
    pub params: HashMap<String, Value>,
    pub timeout: f64,
}

impl ExecuteCommandMessage {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        params: HashMap<String, Value>,
        timeout: f64,
    ) -> Self {
        Self {
            msg_type: "execute".to_string(),
            id: id.into(),
            name: name.into(),
            params,
            timeout,
        }
    }
}

/// Ping message for keepalive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PingMessage {
    #[serde(rename = "type")]
    pub msg_type: String,
}

impl Default for PingMessage {
    fn default() -> Self {
        Self {
            msg_type: "ping".to_string(),
        }
    }
}

// =============================================================================
// Incoming Messages (Plugin -> Server)
// =============================================================================

/// Registration request from a Unity plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterMessage {
    #[serde(rename = "type")]
    pub msg_type: String,

    #[serde(default = "default_project_name")]
    pub project_name: String,

    pub project_hash: String,

    #[serde(default = "default_unity_version")]
    pub unity_version: String,
}

fn default_project_name() -> String {
    "Unknown Project".to_string()
}

fn default_unity_version() -> String {
    "Unknown".to_string()
}

/// Tool registration message from a Unity plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterToolsMessage {
    #[serde(rename = "type")]
    pub msg_type: String,
    pub tools: Vec<ToolDefinitionModel>,
}

/// Pong response to keepalive ping.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PongMessage {
    #[serde(rename = "type")]
    pub msg_type: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

/// Command result from plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResultMessage {
    #[serde(rename = "type")]
    pub msg_type: String,
    pub id: String,
    #[serde(default)]
    pub result: Value,
}

// =============================================================================
// Session Info (API Response)
// =============================================================================

/// Details about a connected session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDetails {
    pub project: String,
    pub hash: String,
    pub unity_version: String,
    pub connected_at: String,
}

/// List of active sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionList {
    pub sessions: HashMap<String, SessionDetails>,
}

impl SessionList {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }
}

impl Default for SessionList {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Generic Message Parsing
// =============================================================================

/// Parse an incoming WebSocket message.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum IncomingMessage {
    #[serde(rename = "register")]
    Register(RegisterMessagePayload),

    #[serde(rename = "register_tools")]
    RegisterTools(RegisterToolsPayload),

    #[serde(rename = "pong")]
    Pong(PongPayload),

    #[serde(rename = "command_result")]
    CommandResult(CommandResultPayload),
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterMessagePayload {
    #[serde(default = "default_project_name")]
    pub project_name: String,
    pub project_hash: String,
    #[serde(default = "default_unity_version")]
    pub unity_version: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterToolsPayload {
    pub tools: Vec<ToolDefinitionModel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PongPayload {
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CommandResultPayload {
    pub id: String,
    #[serde(default)]
    pub result: Value,
}
