//! MCP resource implementations.
//!
//! Resources provide read-only access to Unity Editor state.

use serde_json::Value;
use std::collections::HashMap;

use crate::error::Result;
use crate::middleware::RequestContext;
use crate::transport::unity_transport::UnityTransportContext;

/// Resource handler function type.
pub type ResourceHandler = Box<
    dyn Fn(&RequestContext, &UnityTransportContext, &str) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value>> + Send>>
        + Send
        + Sync,
>;

/// Information about a registered resource.
pub struct ResourceInfo {
    pub uri_template: String,
    pub name: String,
    pub description: String,
    pub mime_type: String,
}

/// Registry of available resources.
pub struct ResourceRegistry {
    resources: HashMap<String, ResourceInfo>,
}

impl ResourceRegistry {
    /// Create a new resource registry with all built-in resources.
    pub fn new() -> Self {
        let mut registry = Self {
            resources: HashMap::new(),
        };

        registry.register_all();
        registry
    }

    /// Register all built-in resources.
    fn register_all(&mut self) {
        // Editor state
        self.register(
            "mcpforunity://editor_state",
            "editor_state",
            "Full editor state snapshot including compilation status, play mode, active scene, test status",
        );

        // Project info
        self.register(
            "mcpforunity://project_info",
            "project_info",
            "Project metadata including path, name, Unity version, and target platform",
        );

        // Unity instances
        self.register(
            "mcpforunity://instances",
            "unity_instances",
            "List of active Unity instances with Name@hash IDs",
        );

        // GameObject resources
        self.register(
            "mcpforunity://scene/gameobject/{id}",
            "gameobject",
            "Read-only GameObject data by instance ID",
        );
        self.register(
            "mcpforunity://scene/gameobject/{id}/components",
            "gameobject_components",
            "Components on a GameObject by instance ID",
        );
        self.register(
            "mcpforunity://scene/gameobject/{id}/component/{name}",
            "gameobject_component",
            "Specific component on a GameObject",
        );

        // Tags
        self.register(
            "mcpforunity://project_tags",
            "tags",
            "Available project tags",
        );

        // Layers
        self.register(
            "mcpforunity://project_layers",
            "layers",
            "Available project layers",
        );

        // Selection
        self.register(
            "mcpforunity://selection",
            "selection",
            "Current editor selection (GameObjects, assets)",
        );

        // Menu items
        self.register(
            "mcpforunity://menu_items",
            "menu_items",
            "Available menu items",
        );

        // Custom tools
        self.register(
            "mcpforunity://custom-tools",
            "custom_tools",
            "Custom tools registered by current project",
        );

        // Active tool
        self.register(
            "mcpforunity://active_tool",
            "active_tool",
            "Currently active tool info",
        );

        // Prefab stage
        self.register(
            "mcpforunity://prefab_stage",
            "prefab_stage",
            "Prefab editing stage context",
        );

        // Tests
        self.register(
            "mcpforunity://tests",
            "tests",
            "Test discovery and run status",
        );

        // Windows
        self.register(
            "mcpforunity://windows",
            "windows",
            "Open editor windows",
        );
    }

    /// Register a resource.
    fn register(&mut self, uri_template: &str, name: &str, description: &str) {
        self.resources.insert(
            uri_template.to_string(),
            ResourceInfo {
                uri_template: uri_template.to_string(),
                name: name.to_string(),
                description: description.to_string(),
                mime_type: "application/json".to_string(),
            },
        );
    }

    /// Get a resource by URI template.
    pub fn get(&self, uri_template: &str) -> Option<&ResourceInfo> {
        self.resources.get(uri_template)
    }

    /// List all registered resources.
    pub fn list(&self) -> Vec<&ResourceInfo> {
        self.resources.values().collect()
    }

    /// Read a resource by URI.
    pub async fn read(
        &self,
        uri: &str,
        ctx: &RequestContext,
        transport: &UnityTransportContext,
    ) -> Result<Value> {
        // Parse the URI to determine which resource to fetch
        let command = self.uri_to_command(uri);

        let params: HashMap<String, Value> = self.extract_uri_params(uri);

        let response = transport
            .send_command(ctx.unity_instance(), &command, params)
            .await?;

        if let Some(data) = response.data {
            Ok(data)
        } else if response.success {
            Ok(serde_json::json!({"success": true}))
        } else {
            Err(crate::Error::Resource(
                response.error.unwrap_or_else(|| "Unknown error".to_string()),
            ))
        }
    }

    /// Convert a resource URI to a Unity command.
    fn uri_to_command(&self, uri: &str) -> String {
        // Strip protocol
        let path = uri
            .strip_prefix("mcpforunity://")
            .unwrap_or(uri);

        // Map to commands
        match path {
            "editor_state" => "get_editor_state".to_string(),
            "project_info" => "get_project_info".to_string(),
            "instances" => "list_instances".to_string(),
            "project_tags" => "get_tags".to_string(),
            "project_layers" => "get_layers".to_string(),
            "selection" => "get_selection".to_string(),
            "menu_items" => "get_menu_items".to_string(),
            "custom-tools" => "get_custom_tools".to_string(),
            "active_tool" => "get_active_tool".to_string(),
            "prefab_stage" => "get_prefab_stage".to_string(),
            "tests" => "get_tests".to_string(),
            "windows" => "get_windows".to_string(),
            _ if path.starts_with("scene/gameobject/") => "get_gameobject".to_string(),
            _ => "read_resource".to_string(),
        }
    }

    /// Extract parameters from a URI.
    fn extract_uri_params(&self, uri: &str) -> HashMap<String, Value> {
        let mut params = HashMap::new();
        params.insert("uri".to_string(), serde_json::json!(uri));

        // Extract instance ID from gameobject URIs
        if uri.contains("scene/gameobject/") {
            let parts: Vec<&str> = uri.split('/').collect();
            if parts.len() >= 3 {
                // Find the index of "gameobject" and get the next part
                if let Some(idx) = parts.iter().position(|&p| p == "gameobject") {
                    if let Some(id) = parts.get(idx + 1) {
                        params.insert("instanceId".to_string(), serde_json::json!(*id));
                    }
                    // Check for component name
                    if let Some(component_idx) = parts.iter().position(|&p| p == "component") {
                        if let Some(name) = parts.get(component_idx + 1) {
                            params.insert("componentName".to_string(), serde_json::json!(*name));
                        }
                    }
                }
            }
        }

        params
    }
}

impl Default for ResourceRegistry {
    fn default() -> Self {
        Self::new()
    }
}
