//! Generic tool stub for forwarding commands to Unity.

use serde_json::Value;
use std::collections::HashMap;

use crate::error::Result;
use crate::middleware::RequestContext;
use crate::models::McpResponse;
use crate::transport::unity_transport::UnityTransportContext;

/// Create a generic tool handler that forwards to Unity.
pub async fn forward_to_unity(
    ctx: &RequestContext,
    transport: &UnityTransportContext,
    command: &str,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    transport
        .send_command(ctx.unity_instance(), command, params)
        .await
}

/// Macro to generate a boxed handler wrapper for async tool handlers.
#[macro_export]
macro_rules! tool_handler_boxed {
    ($handler:path) => {
        pub fn handle_boxed<'a>(
            ctx: &'a $crate::middleware::RequestContext,
            transport: &'a $crate::transport::unity_transport::UnityTransportContext,
            params: std::collections::HashMap<String, serde_json::Value>,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = $crate::error::Result<$crate::models::McpResponse>> + Send + 'a>> {
            Box::pin($handler(ctx, transport, params))
        }
    };
}
