//! Custom tool service for Unity-registered tools.
//!
//! This service manages tools that are registered dynamically by Unity plugins.

use dashmap::DashMap;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, info, warn};

use crate::error::Result;
use crate::middleware::RequestContext;
use crate::models::{McpResponse, ToolDefinitionModel};
use crate::transport::unity_transport::UnityTransportContext;

/// Default polling timeout for long-running tools.
const DEFAULT_POLL_TIMEOUT: Duration = Duration::from_secs(600);
const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(1);
const MAX_POLL_INTERVAL: Duration = Duration::from_secs(5);

/// Service for managing custom tools registered by Unity.
#[derive(Debug, Clone)]
pub struct CustomToolService {
    /// Project ID -> Tools (name -> definition)
    tools_by_project: Arc<DashMap<String, HashMap<String, ToolDefinitionModel>>>,
}

impl CustomToolService {
    /// Create a new custom tool service.
    pub fn new() -> Self {
        Self {
            tools_by_project: Arc::new(DashMap::new()),
        }
    }

    /// Register tools for a project.
    pub async fn register_tools(&self, project_id: &str, tools: Vec<ToolDefinitionModel>) {
        let mut map = HashMap::new();
        for tool in tools {
            debug!("Registering custom tool: {} for project {}", tool.name, project_id);
            map.insert(tool.name.clone(), tool);
        }
        let count = map.len();
        self.tools_by_project.insert(project_id.to_string(), map);
        info!(
            "Registered {} custom tools for project {}",
            count,
            project_id
        );
    }

    /// Clear tools for a project.
    pub async fn clear_tools(&self, project_id: &str) {
        self.tools_by_project.remove(project_id);
    }

    /// List registered tools for a project.
    pub async fn list_registered_tools(&self, project_id: &str) -> Vec<ToolDefinitionModel> {
        self.tools_by_project
            .get(project_id)
            .map(|tools| tools.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Get a specific tool definition.
    pub async fn get_tool_definition(
        &self,
        project_id: &str,
        tool_name: &str,
    ) -> Option<ToolDefinitionModel> {
        self.tools_by_project
            .get(project_id)
            .and_then(|tools| tools.get(tool_name).cloned())
    }

    /// Execute a custom tool.
    pub async fn execute_tool(
        &self,
        project_id: &str,
        tool_name: &str,
        ctx: &RequestContext,
        transport: &UnityTransportContext,
        params: HashMap<String, Value>,
    ) -> Result<McpResponse> {
        // Get tool definition
        let tool_def = self
            .get_tool_definition(project_id, tool_name)
            .await
            .ok_or_else(|| {
                crate::Error::ToolExecution(format!(
                    "Custom tool '{}' not found for project '{}'",
                    tool_name, project_id
                ))
            })?;

        // Build execution params
        let mut exec_params = params;
        exec_params.insert("tool_name".to_string(), serde_json::json!(tool_name));

        // Execute the tool
        let response = transport
            .send_command(ctx.unity_instance(), "execute_custom_tool", exec_params)
            .await?;

        // Handle polling if required
        if tool_def.requires_polling && response.success {
            return self
                .poll_tool_completion(ctx, transport, &tool_def, response)
                .await;
        }

        Ok(response)
    }

    /// Poll for tool completion.
    async fn poll_tool_completion(
        &self,
        ctx: &RequestContext,
        transport: &UnityTransportContext,
        tool_def: &ToolDefinitionModel,
        initial_response: McpResponse,
    ) -> Result<McpResponse> {
        let start = std::time::Instant::now();
        let timeout = DEFAULT_POLL_TIMEOUT;
        let mut interval = DEFAULT_POLL_INTERVAL;
        let poll_action = &tool_def.poll_action;

        // Extract job ID from initial response
        let job_id = initial_response
            .data
            .as_ref()
            .and_then(|d| d.get("job_id"))
            .and_then(|j| j.as_str())
            .map(String::from);

        let job_id = match job_id {
            Some(id) => id,
            None => return Ok(initial_response), // No job ID, return as-is
        };

        debug!(
            "Polling custom tool '{}' with job_id: {}",
            tool_def.name, job_id
        );

        while start.elapsed() < timeout {
            tokio::time::sleep(interval).await;

            // Build poll params
            let mut poll_params = HashMap::new();
            poll_params.insert("tool_name".to_string(), serde_json::json!(tool_def.name));
            poll_params.insert("action".to_string(), serde_json::json!(poll_action));
            poll_params.insert("job_id".to_string(), serde_json::json!(job_id));

            // Poll for status
            let status = transport
                .send_command(ctx.unity_instance(), "execute_custom_tool", poll_params)
                .await?;

            // Check if complete
            if let Some(data) = &status.data {
                if let Some(complete) = data.get("complete").and_then(|c| c.as_bool()) {
                    if complete {
                        return Ok(status);
                    }
                }
                // Also check for explicit status field
                if let Some(state) = data.get("status").and_then(|s| s.as_str()) {
                    if state == "complete" || state == "done" || state == "finished" {
                        return Ok(status);
                    }
                    if state == "failed" || state == "error" {
                        return Ok(McpResponse {
                            success: false,
                            error: data
                                .get("error")
                                .and_then(|e| e.as_str())
                                .map(String::from)
                                .or(Some("Tool execution failed".to_string())),
                            ..status
                        });
                    }
                }
            }

            // Increase interval with backoff
            interval = (interval * 2).min(MAX_POLL_INTERVAL);
        }

        // Timeout
        warn!(
            "Custom tool '{}' polling timed out after {:?}",
            tool_def.name, timeout
        );
        Ok(McpResponse::error_with_retry(format!(
            "Tool '{}' did not complete within {:?}",
            tool_def.name, timeout
        )))
    }
}

impl Default for CustomToolService {
    fn default() -> Self {
        Self::new()
    }
}

/// Global custom tool service instance.
static CUSTOM_TOOL_SERVICE: once_cell::sync::Lazy<CustomToolService> =
    once_cell::sync::Lazy::new(CustomToolService::new);

/// Get the global custom tool service.
pub fn get_custom_tool_service() -> &'static CustomToolService {
    &CUSTOM_TOOL_SERVICE
}
