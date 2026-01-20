//! MCP Server Handler for STDIO transport.
//!
//! This module implements the rmcp ServerHandler trait for proper MCP protocol support.

use rmcp::{
    model::*,
    schemars, tool, tool_handler, tool_router, ServerHandler,
    handler::server::router::tool::ToolRouter,
    handler::server::tool::Parameters,
};
use serde::Deserialize;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use parking_lot::Mutex;
use tracing::{info, warn};

use crate::transport::get_global_plugin_hub;

/// Unity MCP Service that handles tool execution via the MCP protocol.
#[derive(Debug, Clone)]
pub struct UnityMcpService {
    tool_router: ToolRouter<Self>,
    active_instance: Arc<Mutex<Option<String>>>,
}

// =============================================================================
// Parameter Types for Tools
// =============================================================================

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManageSceneParams {
    #[schemars(description = "Action to perform: create, load, save, get_hierarchy, get_active, get_build_settings, screenshot")]
    pub action: String,
    #[schemars(description = "Scene name")]
    pub name: Option<String>,
    #[schemars(description = "Scene path")]
    pub path: Option<String>,
    #[schemars(description = "Build index")]
    pub buildIndex: Option<i32>,
    #[schemars(description = "Maximum depth for hierarchy")]
    pub maxDepth: Option<i32>,
    #[schemars(description = "Page size for pagination")]
    pub pageSize: Option<i32>,
    #[schemars(description = "Cursor for pagination")]
    pub cursor: Option<i32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManageGameObjectParams {
    #[schemars(description = "Action: create, modify, delete, duplicate, move_relative")]
    pub action: Option<String>,
    #[schemars(description = "Target GameObject name, path, or ID")]
    pub target: Option<String>,
    #[schemars(description = "Search method: by_name, by_path, by_id, by_tag, by_layer, by_component")]
    pub searchMethod: Option<String>,
    #[schemars(description = "GameObject name")]
    pub name: Option<String>,
    #[schemars(description = "Primitive type for creation")]
    pub primitiveType: Option<String>,
    #[schemars(description = "Position [x, y, z]")]
    pub position: Option<Vec<f64>>,
    #[schemars(description = "Rotation [x, y, z]")]
    pub rotation: Option<Vec<f64>>,
    #[schemars(description = "Scale [x, y, z]")]
    pub scale: Option<Vec<f64>>,
    #[schemars(description = "Parent GameObject")]
    pub parent: Option<String>,
    #[schemars(description = "Tag to assign")]
    pub tag: Option<String>,
    #[schemars(description = "Layer to assign")]
    pub layer: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManageComponentsParams {
    #[schemars(description = "Action: add, remove, set_property")]
    pub action: String,
    #[schemars(description = "Target GameObject")]
    pub target: String,
    #[schemars(description = "Component type name")]
    pub componentType: String,
    #[schemars(description = "Search method")]
    pub searchMethod: Option<String>,
    #[schemars(description = "Property name for set_property")]
    pub property: Option<String>,
    #[schemars(description = "Property value")]
    pub value: Option<Value>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManageAssetParams {
    #[schemars(description = "Action: import, create, modify, delete, duplicate, move, rename, search, get_info, create_folder, get_components")]
    pub action: String,
    #[schemars(description = "Asset path")]
    pub path: String,
    #[schemars(description = "Asset type")]
    pub assetType: Option<String>,
    #[schemars(description = "Destination path for move/duplicate")]
    pub destination: Option<String>,
    #[schemars(description = "Search pattern")]
    pub searchPattern: Option<String>,
    #[schemars(description = "Page size")]
    pub pageSize: Option<i32>,
    #[schemars(description = "Page number")]
    pub pageNumber: Option<i32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManageEditorParams {
    #[schemars(description = "Action: telemetry_status, telemetry_ping, play, pause, stop, set_active_tool, add_tag, remove_tag, add_layer, remove_layer")]
    pub action: String,
    #[schemars(description = "Tool name for set_active_tool")]
    pub toolName: Option<String>,
    #[schemars(description = "Tag name")]
    pub tagName: Option<String>,
    #[schemars(description = "Layer name")]
    pub layerName: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FindGameObjectsParams {
    #[schemars(description = "Search term")]
    pub searchTerm: String,
    #[schemars(description = "Search method: by_name, by_tag, by_layer, by_component, by_path, by_id")]
    pub searchMethod: Option<String>,
    #[schemars(description = "Include inactive objects")]
    pub includeInactive: Option<bool>,
    #[schemars(description = "Page size")]
    pub pageSize: Option<i32>,
    #[schemars(description = "Cursor")]
    pub cursor: Option<i32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManageScriptParams {
    #[schemars(description = "Action: create, read, delete")]
    pub action: String,
    #[schemars(description = "Script name")]
    pub name: String,
    #[schemars(description = "Script path")]
    pub path: String,
    #[schemars(description = "Script contents")]
    pub contents: Option<String>,
    #[schemars(description = "Namespace")]
    pub namespace: Option<String>,
    #[schemars(description = "Script type")]
    pub scriptType: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunTestsParams {
    #[schemars(description = "Test mode: EditMode or PlayMode")]
    pub mode: Option<String>,
    #[schemars(description = "Test names to run")]
    pub testNames: Option<Vec<String>>,
    #[schemars(description = "Assembly names")]
    pub assemblyNames: Option<Vec<String>>,
    #[schemars(description = "Category names")]
    pub categoryNames: Option<Vec<String>>,
    #[schemars(description = "Include details for all tests")]
    pub includeDetails: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetTestJobParams {
    #[schemars(description = "Job ID returned by run_tests")]
    pub jobId: String,
    #[schemars(description = "Include details")]
    pub includeDetails: Option<bool>,
    #[schemars(description = "Wait timeout in seconds")]
    pub waitTimeout: Option<i32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReadConsoleParams {
    #[schemars(description = "Action: get or clear")]
    pub action: Option<String>,
    #[schemars(description = "Number of entries")]
    pub count: Option<i32>,
    #[schemars(description = "Log types to filter")]
    pub types: Option<Vec<String>>,
    #[schemars(description = "Include stacktrace")]
    pub includeStacktrace: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RefreshUnityParams {
    #[schemars(description = "Refresh mode: if_dirty or force")]
    pub mode: Option<String>,
    #[schemars(description = "Scope: assets, scripts, or all")]
    pub scope: Option<String>,
    #[schemars(description = "Request compilation: none or request")]
    pub compile: Option<String>,
    #[schemars(description = "Wait for ready state")]
    pub waitForReady: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetActiveInstanceParams {
    #[schemars(description = "Instance identifier (Name@hash or hash)")]
    pub instance: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExecuteCustomToolParams {
    #[schemars(description = "Custom tool name")]
    pub toolName: String,
    #[schemars(description = "Tool parameters as JSON")]
    pub parameters: Option<Value>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BatchExecuteParams {
    #[schemars(description = "List of commands with 'tool' and 'params' keys")]
    pub commands: Vec<Value>,
    #[schemars(description = "Run commands in parallel")]
    pub parallel: Option<bool>,
    #[schemars(description = "Stop on first failure")]
    pub failFast: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManageMaterialParams {
    #[schemars(description = "Action: ping, create, set_material_shader_property, set_material_color, assign_material_to_renderer, set_renderer_color, get_material_info")]
    pub action: String,
    #[schemars(description = "Material path")]
    pub materialPath: Option<String>,
    #[schemars(description = "Target GameObject")]
    pub target: Option<String>,
    #[schemars(description = "Shader name")]
    pub shader: Option<String>,
    #[schemars(description = "Color [r, g, b, a]")]
    pub color: Option<Vec<f64>>,
    #[schemars(description = "Property name")]
    pub property: Option<String>,
    #[schemars(description = "Property value")]
    pub value: Option<Value>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ManagePrefabsParams {
    #[schemars(description = "Action: open_stage, close_stage, save_open_stage, create_from_gameobject")]
    pub action: String,
    #[schemars(description = "Prefab path")]
    pub prefabPath: Option<String>,
    #[schemars(description = "Target GameObject")]
    pub target: Option<String>,
    #[schemars(description = "Save before closing")]
    pub saveBeforeClose: Option<bool>,
}

// =============================================================================
// Tool Router Implementation
// =============================================================================

#[tool_router]
impl UnityMcpService {
    /// Create a new Unity MCP service.
    pub fn new() -> Self {
        info!("Creating UnityMcpService");

        Self {
            tool_router: Self::tool_router(),
            active_instance: Arc::new(Mutex::new(None)),
        }
    }

    fn get_instance(&self) -> Option<String> {
        self.active_instance.lock().clone()
    }

    async fn send_to_unity(&self, command: &str, params: HashMap<String, Value>) -> Result<CallToolResult, ErrorData> {
        let hub = get_global_plugin_hub().ok_or_else(|| ErrorData {
            code: ErrorCode::INTERNAL_ERROR,
            message: Cow::Borrowed("Plugin hub not initialized"),
            data: None,
        })?;

        let instance = self.get_instance();
        let result = hub.send_command_for_instance(instance.as_deref(), command, params).await;

        match result {
            Ok(response) => {
                if response.success {
                    let content = serde_json::to_string_pretty(&response.data)
                        .unwrap_or_else(|_| "{}".to_string());
                    Ok(CallToolResult::success(vec![Content::text(content)]))
                } else {
                    let error_msg = response.error.unwrap_or_else(|| "Unknown error".to_string());
                    // Return error with hint for retryable errors
                    if response.hint.as_deref() == Some("retry") {
                        Ok(CallToolResult::success(vec![Content::text(format!(
                            "{{\"success\": false, \"error\": \"{}\", \"hint\": \"retry\"}}",
                            error_msg
                        ))]))
                    } else {
                        Err(ErrorData {
                            code: ErrorCode::INTERNAL_ERROR,
                            message: Cow::Owned(error_msg),
                            data: None,
                        })
                    }
                }
            }
            Err(e) => {
                warn!("Unity command failed: {}", e);
                Err(ErrorData {
                    code: ErrorCode::INTERNAL_ERROR,
                    message: Cow::Owned(e.to_string()),
                    data: None,
                })
            }
        }
    }

    // -------------------------------------------------------------------------
    // Scene Management
    // -------------------------------------------------------------------------

    #[tool(description = "Performs CRUD operations on Unity scenes. Read-only actions: get_hierarchy, get_active, get_build_settings, screenshot. Modifying actions: create, load, save.")]
    async fn manage_scene(
        &self,
        Parameters(params): Parameters<ManageSceneParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("action".to_string(), Value::String(params.action));
        if let Some(v) = params.name { map.insert("name".to_string(), Value::String(v)); }
        if let Some(v) = params.path { map.insert("path".to_string(), Value::String(v)); }
        if let Some(v) = params.buildIndex { map.insert("buildIndex".to_string(), Value::Number(v.into())); }
        if let Some(v) = params.maxDepth { map.insert("maxDepth".to_string(), Value::Number(v.into())); }
        if let Some(v) = params.pageSize { map.insert("pageSize".to_string(), Value::Number(v.into())); }
        if let Some(v) = params.cursor { map.insert("cursor".to_string(), Value::Number(v.into())); }
        self.send_to_unity("manage_scene", map).await
    }

    // -------------------------------------------------------------------------
    // GameObject Management
    // -------------------------------------------------------------------------

    #[tool(description = "Performs CRUD operations on GameObjects. Actions: create, modify, delete, duplicate, move_relative.")]
    async fn manage_gameobject(
        &self,
        Parameters(params): Parameters<ManageGameObjectParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        if let Some(v) = params.action { map.insert("action".to_string(), Value::String(v)); }
        if let Some(v) = params.target { map.insert("target".to_string(), Value::String(v)); }
        if let Some(v) = params.searchMethod { map.insert("searchMethod".to_string(), Value::String(v)); }
        if let Some(v) = params.name { map.insert("name".to_string(), Value::String(v)); }
        if let Some(v) = params.primitiveType { map.insert("primitiveType".to_string(), Value::String(v)); }
        if let Some(v) = params.position { map.insert("position".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.rotation { map.insert("rotation".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.scale { map.insert("scale".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.parent { map.insert("parent".to_string(), Value::String(v)); }
        if let Some(v) = params.tag { map.insert("tag".to_string(), Value::String(v)); }
        if let Some(v) = params.layer { map.insert("layer".to_string(), Value::String(v)); }
        self.send_to_unity("manage_gameobject", map).await
    }

    #[tool(description = "Search for GameObjects in the scene. Returns instance IDs for efficient lookups.")]
    async fn find_gameobjects(
        &self,
        Parameters(params): Parameters<FindGameObjectsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("searchTerm".to_string(), Value::String(params.searchTerm));
        if let Some(v) = params.searchMethod { map.insert("searchMethod".to_string(), Value::String(v)); }
        if let Some(v) = params.includeInactive { map.insert("includeInactive".to_string(), Value::Bool(v)); }
        if let Some(v) = params.pageSize { map.insert("pageSize".to_string(), Value::Number(v.into())); }
        if let Some(v) = params.cursor { map.insert("cursor".to_string(), Value::Number(v.into())); }
        self.send_to_unity("find_gameobjects", map).await
    }

    // -------------------------------------------------------------------------
    // Component Management
    // -------------------------------------------------------------------------

    #[tool(description = "Manages components on GameObjects (add, remove, set_property).")]
    async fn manage_components(
        &self,
        Parameters(params): Parameters<ManageComponentsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("action".to_string(), Value::String(params.action));
        map.insert("target".to_string(), Value::String(params.target));
        map.insert("componentType".to_string(), Value::String(params.componentType));
        if let Some(v) = params.searchMethod { map.insert("searchMethod".to_string(), Value::String(v)); }
        if let Some(v) = params.property { map.insert("property".to_string(), Value::String(v)); }
        if let Some(v) = params.value { map.insert("value".to_string(), v); }
        self.send_to_unity("manage_components", map).await
    }

    // -------------------------------------------------------------------------
    // Asset Management
    // -------------------------------------------------------------------------

    #[tool(description = "Performs asset operations (import, create, modify, delete, search, etc.) in Unity.")]
    async fn manage_asset(
        &self,
        Parameters(params): Parameters<ManageAssetParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("action".to_string(), Value::String(params.action));
        map.insert("path".to_string(), Value::String(params.path));
        if let Some(v) = params.assetType { map.insert("assetType".to_string(), Value::String(v)); }
        if let Some(v) = params.destination { map.insert("destination".to_string(), Value::String(v)); }
        if let Some(v) = params.searchPattern { map.insert("searchPattern".to_string(), Value::String(v)); }
        if let Some(v) = params.pageSize { map.insert("pageSize".to_string(), Value::Number(v.into())); }
        if let Some(v) = params.pageNumber { map.insert("pageNumber".to_string(), Value::Number(v.into())); }
        self.send_to_unity("manage_asset", map).await
    }

    // -------------------------------------------------------------------------
    // Material Management
    // -------------------------------------------------------------------------

    #[tool(description = "Manages Unity materials (set properties, colors, shaders, etc).")]
    async fn manage_material(
        &self,
        Parameters(params): Parameters<ManageMaterialParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("action".to_string(), Value::String(params.action));
        if let Some(v) = params.materialPath { map.insert("materialPath".to_string(), Value::String(v)); }
        if let Some(v) = params.target { map.insert("target".to_string(), Value::String(v)); }
        if let Some(v) = params.shader { map.insert("shader".to_string(), Value::String(v)); }
        if let Some(v) = params.color { map.insert("color".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.property { map.insert("property".to_string(), Value::String(v)); }
        if let Some(v) = params.value { map.insert("value".to_string(), v); }
        self.send_to_unity("manage_material", map).await
    }

    // -------------------------------------------------------------------------
    // Prefab Management
    // -------------------------------------------------------------------------

    #[tool(description = "Performs prefab operations (open_stage, close_stage, save_open_stage, create_from_gameobject).")]
    async fn manage_prefabs(
        &self,
        Parameters(params): Parameters<ManagePrefabsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("action".to_string(), Value::String(params.action));
        if let Some(v) = params.prefabPath { map.insert("prefabPath".to_string(), Value::String(v)); }
        if let Some(v) = params.target { map.insert("target".to_string(), Value::String(v)); }
        if let Some(v) = params.saveBeforeClose { map.insert("saveBeforeClose".to_string(), Value::Bool(v)); }
        self.send_to_unity("manage_prefabs", map).await
    }

    // -------------------------------------------------------------------------
    // Script Management
    // -------------------------------------------------------------------------

    #[tool(description = "Performs CRUD operations on C# scripts.")]
    async fn manage_script(
        &self,
        Parameters(params): Parameters<ManageScriptParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("action".to_string(), Value::String(params.action));
        map.insert("name".to_string(), Value::String(params.name));
        map.insert("path".to_string(), Value::String(params.path));
        if let Some(v) = params.contents { map.insert("contents".to_string(), Value::String(v)); }
        if let Some(v) = params.namespace { map.insert("namespace".to_string(), Value::String(v)); }
        if let Some(v) = params.scriptType { map.insert("scriptType".to_string(), Value::String(v)); }
        self.send_to_unity("manage_script", map).await
    }

    // -------------------------------------------------------------------------
    // Editor Management
    // -------------------------------------------------------------------------

    #[tool(description = "Controls and queries the Unity editor's state and settings.")]
    async fn manage_editor(
        &self,
        Parameters(params): Parameters<ManageEditorParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("action".to_string(), Value::String(params.action));
        if let Some(v) = params.toolName { map.insert("toolName".to_string(), Value::String(v)); }
        if let Some(v) = params.tagName { map.insert("tagName".to_string(), Value::String(v)); }
        if let Some(v) = params.layerName { map.insert("layerName".to_string(), Value::String(v)); }
        self.send_to_unity("manage_editor", map).await
    }

    // -------------------------------------------------------------------------
    // Test Execution
    // -------------------------------------------------------------------------

    #[tool(description = "Starts a Unity test run asynchronously and returns a jobId. Poll with get_test_job for progress.")]
    async fn run_tests(
        &self,
        Parameters(params): Parameters<RunTestsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        if let Some(v) = params.mode { map.insert("mode".to_string(), Value::String(v)); }
        if let Some(v) = params.testNames { map.insert("testNames".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.assemblyNames { map.insert("assemblyNames".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.categoryNames { map.insert("categoryNames".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.includeDetails { map.insert("includeDetails".to_string(), Value::Bool(v)); }
        self.send_to_unity("run_tests", map).await
    }

    #[tool(description = "Polls an async Unity test job by jobId.")]
    async fn get_test_job(
        &self,
        Parameters(params): Parameters<GetTestJobParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("jobId".to_string(), Value::String(params.jobId));
        if let Some(v) = params.includeDetails { map.insert("includeDetails".to_string(), Value::Bool(v)); }
        if let Some(v) = params.waitTimeout { map.insert("waitTimeout".to_string(), Value::Number(v.into())); }
        self.send_to_unity("get_test_job", map).await
    }

    // -------------------------------------------------------------------------
    // Console
    // -------------------------------------------------------------------------

    #[tool(description = "Gets messages from or clears the Unity Editor console.")]
    async fn read_console(
        &self,
        Parameters(params): Parameters<ReadConsoleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        if let Some(v) = params.action { map.insert("action".to_string(), Value::String(v)); }
        if let Some(v) = params.count { map.insert("count".to_string(), Value::Number(v.into())); }
        if let Some(v) = params.types { map.insert("types".to_string(), serde_json::to_value(v).unwrap()); }
        if let Some(v) = params.includeStacktrace { map.insert("includeStacktrace".to_string(), Value::Bool(v)); }
        self.send_to_unity("read_console", map).await
    }

    // -------------------------------------------------------------------------
    // Refresh
    // -------------------------------------------------------------------------

    #[tool(description = "Request a Unity asset database refresh and optionally a script compilation.")]
    async fn refresh_unity(
        &self,
        Parameters(params): Parameters<RefreshUnityParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        if let Some(v) = params.mode { map.insert("mode".to_string(), Value::String(v)); }
        if let Some(v) = params.scope { map.insert("scope".to_string(), Value::String(v)); }
        if let Some(v) = params.compile { map.insert("compile".to_string(), Value::String(v)); }
        if let Some(v) = params.waitForReady { map.insert("waitForReady".to_string(), Value::Bool(v)); }
        self.send_to_unity("refresh_unity", map).await
    }

    // -------------------------------------------------------------------------
    // Batch Execution
    // -------------------------------------------------------------------------

    #[tool(description = "Executes multiple MCP commands in a single batch for better performance.")]
    async fn batch_execute(
        &self,
        Parameters(params): Parameters<BatchExecuteParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("commands".to_string(), serde_json::to_value(params.commands).unwrap());
        if let Some(v) = params.parallel { map.insert("parallel".to_string(), Value::Bool(v)); }
        if let Some(v) = params.failFast { map.insert("failFast".to_string(), Value::Bool(v)); }
        self.send_to_unity("batch_execute", map).await
    }

    // -------------------------------------------------------------------------
    // Instance Management
    // -------------------------------------------------------------------------

    #[tool(description = "Set the active Unity instance for this session. Accepts Name@hash or hash.")]
    async fn set_active_instance(
        &self,
        Parameters(params): Parameters<SetActiveInstanceParams>,
    ) -> Result<CallToolResult, ErrorData> {
        // Update local active instance
        {
            let mut guard = self.active_instance.lock();
            *guard = Some(params.instance.clone());
        }
        info!("Set active Unity instance to: {}", params.instance);

        // Also notify Unity
        let mut map = HashMap::new();
        map.insert("instance".to_string(), Value::String(params.instance));
        self.send_to_unity("set_active_instance", map).await
    }

    // -------------------------------------------------------------------------
    // Custom Tools
    // -------------------------------------------------------------------------

    #[tool(description = "Execute a project-scoped custom tool registered by Unity.")]
    async fn execute_custom_tool(
        &self,
        Parameters(params): Parameters<ExecuteCustomToolParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut map = HashMap::new();
        map.insert("toolName".to_string(), Value::String(params.toolName));
        if let Some(v) = params.parameters { map.insert("parameters".to_string(), v); }
        self.send_to_unity("execute_custom_tool", map).await
    }
}

// =============================================================================
// ServerHandler Implementation
// =============================================================================

#[tool_handler]
impl ServerHandler for UnityMcpService {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
            server_info: Implementation {
                name: "unity-mcp".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            instructions: Some(
                "MCP server for Unity Editor integration. Use tools to manage scenes, \
                 GameObjects, components, assets, scripts, and more. Check resources \
                 for editor state and project info."
                    .to_string(),
            ),
        }
    }
}

impl Default for UnityMcpService {
    fn default() -> Self {
        Self::new()
    }
}
