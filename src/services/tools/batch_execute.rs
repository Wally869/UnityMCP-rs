//! Batch execution tool.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::pin::Pin;
use std::future::Future;

use crate::error::Result;
use crate::middleware::RequestContext;
use crate::models::McpResponse;
use crate::transport::unity_transport::UnityTransportContext;

/// Handle batch execution of multiple commands.
pub async fn handle(
    ctx: &RequestContext,
    transport: &UnityTransportContext,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    let commands = params
        .get("commands")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            crate::Error::InvalidParameter("Missing required parameter: commands (array)".to_string())
        })?;

    if commands.len() > 25 {
        return Err(crate::Error::InvalidParameter(
            "Batch execute supports up to 25 commands".to_string(),
        ));
    }

    let mut results = Vec::new();

    for (idx, cmd) in commands.iter().enumerate() {
        let cmd_obj = cmd.as_object().ok_or_else(|| {
            crate::Error::InvalidParameter(format!(
                "Command {} is not an object",
                idx
            ))
        })?;

        let tool = cmd_obj
            .get("tool")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                crate::Error::InvalidParameter(format!(
                    "Command {} missing 'tool' field",
                    idx
                ))
            })?;

        let cmd_params: HashMap<String, Value> = cmd_obj
            .get("params")
            .and_then(|v| v.as_object())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();

        // Execute the command
        match transport
            .send_command(ctx.unity_instance(), tool, cmd_params)
            .await
        {
            Ok(response) => {
                results.push(json!({
                    "index": idx,
                    "tool": tool,
                    "success": response.success,
                    "data": response.data,
                    "error": response.error,
                }));

                // Check fail_fast
                if !response.success {
                    if params
                        .get("fail_fast")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        break;
                    }
                }
            }
            Err(e) => {
                results.push(json!({
                    "index": idx,
                    "tool": tool,
                    "success": false,
                    "error": e.to_string(),
                }));

                if params
                    .get("fail_fast")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    break;
                }
            }
        }
    }

    let all_success = results.iter().all(|r| {
        r.get("success")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    });

    Ok(McpResponse::success_with_data(
        format!(
            "Executed {} commands, {} successful",
            results.len(),
            results
                .iter()
                .filter(|r| r.get("success").and_then(|v| v.as_bool()).unwrap_or(false))
                .count()
        ),
        json!({
            "success": all_success,
            "results": results,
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
