//! Debug request context tool.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::pin::Pin;
use std::future::Future;

use crate::error::Result;
use crate::middleware::RequestContext;
use crate::models::McpResponse;
use crate::transport::unity_transport::UnityTransportContext;

pub async fn handle(
    ctx: &RequestContext,
    _transport: &UnityTransportContext,
    _params: HashMap<String, Value>,
) -> Result<McpResponse> {
    Ok(McpResponse::success_with_data(
        "Request context details",
        json!({
            "client_id": ctx.client_id,
            "session_id": ctx.session_id,
            "unity_instance": ctx.unity_instance(),
        }),
    ))
}

/// Boxed handler wrapper for tool registration.
pub fn handle_boxed<'a>(
    ctx: &'a RequestContext,
    transport: &'a UnityTransportContext,
    params: HashMap<String, Value>,
) -> Pin<Box<dyn Future<Output = Result<McpResponse>> + Send + 'a>> {
    Box::pin(handle(ctx, transport, params))
}
