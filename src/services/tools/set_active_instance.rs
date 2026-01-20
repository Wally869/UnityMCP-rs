//! Set active Unity instance tool.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::pin::Pin;
use std::future::Future;

use crate::error::Result;
use crate::middleware::{get_unity_instance_middleware, RequestContext};
use crate::models::McpResponse;
use crate::transport::unity_transport::UnityTransportContext;

/// Handle the set_active_instance tool.
pub async fn handle(
    ctx: &RequestContext,
    _transport: &UnityTransportContext,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    let instance = params
        .get("instance")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            crate::Error::InvalidParameter("Missing required parameter: instance".to_string())
        })?;

    // Set the active instance for this client
    let middleware = get_unity_instance_middleware();
    middleware.set_active_instance(&ctx.client_id, instance);

    Ok(McpResponse::success_with_data(
        format!("Active instance set to: {}", instance),
        json!({
            "instance": instance,
            "client_id": ctx.client_id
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
