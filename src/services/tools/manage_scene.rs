//! Scene management tool.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::pin::Pin;
use std::future::Future;

use crate::error::Result;
use crate::middleware::RequestContext;
use crate::models::McpResponse;
use crate::transport::unity_transport::UnityTransportContext;
use crate::utils::{coerce_bool, coerce_int};

/// Handle the manage_scene tool.
pub async fn handle(
    ctx: &RequestContext,
    transport: &UnityTransportContext,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    let action = params
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or_else(|| crate::Error::InvalidParameter("Missing required parameter: action".to_string()))?;

    // Build Unity command params
    let mut unity_params: HashMap<String, Value> = HashMap::new();
    unity_params.insert("action".to_string(), json!(action));

    // Optional parameters
    if let Some(name) = params.get("name").and_then(|v| v.as_str()) {
        unity_params.insert("name".to_string(), json!(name));
    }
    if let Some(path) = params.get("path").and_then(|v| v.as_str()) {
        unity_params.insert("path".to_string(), json!(path));
    }

    // Coerced integer parameters
    if let Some(build_index) = coerce_int(params.get("build_index"), None) {
        unity_params.insert("buildIndex".to_string(), json!(build_index));
    }
    if let Some(super_size) = coerce_int(params.get("screenshot_super_size"), None) {
        unity_params.insert("superSize".to_string(), json!(super_size));
    }
    if let Some(page_size) = coerce_int(params.get("page_size"), None) {
        unity_params.insert("pageSize".to_string(), json!(page_size));
    }
    if let Some(cursor) = coerce_int(params.get("cursor"), None) {
        unity_params.insert("cursor".to_string(), json!(cursor));
    }
    if let Some(max_nodes) = coerce_int(params.get("max_nodes"), None) {
        unity_params.insert("maxNodes".to_string(), json!(max_nodes));
    }
    if let Some(max_depth) = coerce_int(params.get("max_depth"), None) {
        unity_params.insert("maxDepth".to_string(), json!(max_depth));
    }
    if let Some(max_children) = coerce_int(params.get("max_children_per_node"), None) {
        unity_params.insert("maxChildrenPerNode".to_string(), json!(max_children));
    }

    // Boolean parameters
    if let Some(include_transform) = coerce_bool(params.get("include_transform"), None) {
        unity_params.insert("includeTransform".to_string(), json!(include_transform));
    }

    // String parameters
    if let Some(file_name) = params.get("screenshot_file_name").and_then(|v| v.as_str()) {
        unity_params.insert("fileName".to_string(), json!(file_name));
    }
    if let Some(parent) = params.get("parent") {
        unity_params.insert("parent".to_string(), parent.clone());
    }

    // Send to Unity
    let response = transport
        .send_command(ctx.unity_instance(), "manage_scene", unity_params)
        .await?;

    // Format successful response
    if response.success {
        Ok(McpResponse {
            success: true,
            message: response.message.or(Some("Scene operation successful.".to_string())),
            error: None,
            data: response.data,
            hint: None,
        })
    } else {
        Ok(response)
    }
}

/// Boxed handler wrapper for tool registration.
pub fn handle_boxed<'a>(
    ctx: &'a RequestContext,
    transport: &'a UnityTransportContext,
    params: HashMap<String, Value>,
) -> Pin<Box<dyn Future<Output = Result<McpResponse>> + Send + 'a>> {
    Box::pin(handle(ctx, transport, params))
}
