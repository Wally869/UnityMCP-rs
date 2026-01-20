//! ScriptableObject management tool.

use serde_json::Value;
use std::collections::HashMap;
use std::pin::Pin;
use std::future::Future;
use super::tool_stub::forward_to_unity;
use crate::error::Result;
use crate::middleware::RequestContext;
use crate::models::McpResponse;
use crate::transport::unity_transport::UnityTransportContext;

pub async fn handle(
    ctx: &RequestContext,
    transport: &UnityTransportContext,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    forward_to_unity(ctx, transport, "manage_scriptable_object", params).await
}

/// Boxed handler wrapper for tool registration.
pub fn handle_boxed<'a>(
    ctx: &'a RequestContext,
    transport: &'a UnityTransportContext,
    params: HashMap<String, Value>,
) -> Pin<Box<dyn Future<Output = Result<McpResponse>> + Send + 'a>> {
    Box::pin(handle(ctx, transport, params))
}
