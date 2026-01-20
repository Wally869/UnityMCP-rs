//! GameObject management tool.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::pin::Pin;
use std::future::Future;

use crate::error::Result;
use crate::middleware::RequestContext;
use crate::models::McpResponse;
use crate::transport::unity_transport::UnityTransportContext;
use crate::utils::{coerce_bool, coerce_int, coerce_float, coerce_string};

/// Handle the manage_gameobject tool.
pub async fn handle(
    ctx: &RequestContext,
    transport: &UnityTransportContext,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    let mut unity_params: HashMap<String, Value> = HashMap::new();

    // Required action
    if let Some(action) = params.get("action").and_then(|v| v.as_str()) {
        unity_params.insert("action".to_string(), json!(action));
    }

    // String parameters
    let string_params = [
        ("name", "name"),
        ("new_name", "newName"),
        ("target", "target"),
        ("search_term", "searchTerm"),
        ("search_method", "searchMethod"),
        ("parent", "parent"),
        ("primitive_type", "primitiveType"),
        ("prefab_path", "prefabPath"),
        ("prefab_folder", "prefabFolder"),
        ("tag", "tag"),
        ("layer", "layer"),
        ("reference_object", "referenceObject"),
        ("direction", "direction"),
        ("component_name", "componentName"),
    ];

    for (param_name, unity_name) in string_params {
        if let Some(value) = coerce_string(params.get(param_name), None) {
            unity_params.insert(unity_name.to_string(), json!(value));
        }
    }

    // Boolean parameters
    let bool_params = [
        ("set_active", "setActive"),
        ("save_as_prefab", "saveAsPrefab"),
        ("find_all", "findAll"),
        ("search_inactive", "searchInactive"),
        ("search_in_children", "searchInChildren"),
        ("include_properties", "includeProperties"),
        ("includeNonPublicSerialized", "includeNonPublicSerialized"),
        ("world_space", "worldSpace"),
    ];

    for (param_name, unity_name) in bool_params {
        if let Some(value) = coerce_bool(params.get(param_name), None) {
            unity_params.insert(unity_name.to_string(), json!(value));
        }
    }

    // Integer parameters
    let int_params = [
        ("page_size", "pageSize"),
        ("cursor", "cursor"),
        ("max_components", "maxComponents"),
    ];

    for (param_name, unity_name) in int_params {
        if let Some(value) = coerce_int(params.get(param_name), None) {
            unity_params.insert(unity_name.to_string(), json!(value));
        }
    }

    // Float parameter
    if let Some(distance) = coerce_float(params.get("distance"), None) {
        unity_params.insert("distance".to_string(), json!(distance));
    }

    // Array parameters (position, rotation, scale, offset)
    let array_params = ["position", "rotation", "scale", "offset"];
    for param_name in array_params {
        if let Some(value) = params.get(param_name) {
            unity_params.insert(param_name.to_string(), value.clone());
        }
    }

    // Components to add/remove
    if let Some(components) = params.get("components_to_add") {
        unity_params.insert("componentsToAdd".to_string(), components.clone());
    }
    if let Some(components) = params.get("components_to_remove") {
        unity_params.insert("componentsToRemove".to_string(), components.clone());
    }

    // Component properties
    if let Some(props) = params.get("component_properties") {
        unity_params.insert("componentProperties".to_string(), props.clone());
    }

    // Send to Unity
    let response = transport
        .send_command(ctx.unity_instance(), "manage_gameobject", unity_params)
        .await?;

    Ok(response)
}

/// Boxed handler wrapper for tool registration.
pub fn handle_boxed<'a>(
    ctx: &'a RequestContext,
    transport: &'a UnityTransportContext,
    params: HashMap<String, Value>,
) -> Pin<Box<dyn Future<Output = Result<McpResponse>> + Send + 'a>> {
    Box::pin(handle(ctx, transport, params))
}
