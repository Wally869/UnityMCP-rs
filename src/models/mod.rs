//! Core data models for the Unity MCP server.

mod mcp_response;
mod tool_definition;
mod transport_messages;
mod unity_instance;

pub use mcp_response::{normalize_unity_response, McpResponse};
pub use tool_definition::{ToolDefinitionModel, ToolParameterModel};
pub use transport_messages::*;
pub use unity_instance::UnityInstanceInfo;
