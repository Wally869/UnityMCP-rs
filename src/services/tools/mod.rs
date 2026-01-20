//! MCP tool implementations.
//!
//! This module contains all the Unity MCP tools that can be invoked by clients.

mod tool_stub;
mod manage_scene;
mod manage_gameobject;
mod manage_components;
mod manage_asset;
mod manage_editor;
mod manage_material;
mod manage_prefabs;
mod manage_script;
mod manage_scriptable_object;
mod manage_shader;
mod manage_vfx;
mod execute_menu_item;
mod find_gameobjects;
mod find_in_file;
mod read_console;
mod run_tests;
mod get_test_job;
mod refresh_unity;
mod set_active_instance;
mod batch_execute;
mod execute_custom_tool;
mod debug_request_context;
mod script_apply_edits;
mod validate_script;
mod create_script;
mod delete_script;
mod apply_text_edits;
mod get_sha;
mod manage_script_capabilities;

use std::collections::HashMap;
use std::pin::Pin;
use std::future::Future;
use serde_json::Value;

use crate::error::Result;
use crate::models::McpResponse;
use crate::middleware::RequestContext;
use crate::transport::unity_transport::UnityTransportContext;

/// Boxed future type for tool handlers.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Tool handler function type.
pub type ToolHandlerFn = for<'a> fn(
    &'a RequestContext,
    &'a UnityTransportContext,
    HashMap<String, Value>,
) -> BoxFuture<'a, Result<McpResponse>>;

/// Information about a registered tool.
pub struct ToolInfo {
    pub name: String,
    pub description: String,
    pub handler: ToolHandlerFn,
}

/// Registry of available tools.
pub struct ToolRegistry {
    tools: HashMap<String, ToolInfo>,
}

impl ToolRegistry {
    /// Create a new tool registry with all built-in tools.
    pub fn new() -> Self {
        let mut registry = Self {
            tools: HashMap::new(),
        };

        // Register all tools
        registry.register_all();

        registry
    }

    /// Register all built-in tools.
    fn register_all(&mut self) {
        // Scene management
        self.register(
            "manage_scene",
            "Performs CRUD operations on Unity scenes. Read-only actions: get_hierarchy, get_active, get_build_settings, screenshot. Modifying actions: create, load, save.",
            manage_scene::handle_boxed,
        );

        // GameObject management
        self.register(
            "manage_gameobject",
            "Performs CRUD operations on GameObjects. Actions: create, modify, delete, duplicate, move_relative.",
            manage_gameobject::handle_boxed,
        );

        // Component management
        self.register(
            "manage_components",
            "Manages components on GameObjects (add, remove, set_property).",
            manage_components::handle_boxed,
        );

        // Asset management
        self.register(
            "manage_asset",
            "Performs asset operations (import, create, modify, delete, search, etc.) in Unity.",
            manage_asset::handle_boxed,
        );

        // Editor control
        self.register(
            "manage_editor",
            "Controls and queries the Unity editor's state and settings.",
            manage_editor::handle_boxed,
        );

        // Material management
        self.register(
            "manage_material",
            "Manages Unity materials (set properties, colors, shaders, etc).",
            manage_material::handle_boxed,
        );

        // Prefab management
        self.register(
            "manage_prefabs",
            "Performs prefab operations (open_stage, close_stage, save_open_stage, create_from_gameobject).",
            manage_prefabs::handle_boxed,
        );

        // Script management
        self.register(
            "manage_script",
            "Compatibility router for legacy script operations.",
            manage_script::handle_boxed,
        );

        // ScriptableObject management
        self.register(
            "manage_scriptable_object",
            "Creates and modifies ScriptableObject assets.",
            manage_scriptable_object::handle_boxed,
        );

        // Shader management
        self.register(
            "manage_shader",
            "Manages shader scripts in Unity (create, read, update, delete).",
            manage_shader::handle_boxed,
        );

        // VFX management
        self.register(
            "manage_vfx",
            "Unified VFX management for Unity visual effects components.",
            manage_vfx::handle_boxed,
        );

        // Menu item execution
        self.register(
            "execute_menu_item",
            "Execute a Unity menu item by path.",
            execute_menu_item::handle_boxed,
        );

        // GameObject search
        self.register(
            "find_gameobjects",
            "Search for GameObjects in the scene.",
            find_gameobjects::handle_boxed,
        );

        // File search
        self.register(
            "find_in_file",
            "Searches a file with a regex pattern and returns line numbers and excerpts.",
            find_in_file::handle_boxed,
        );

        // Console reading
        self.register(
            "read_console",
            "Gets messages from or clears the Unity Editor console.",
            read_console::handle_boxed,
        );

        // Test running
        self.register(
            "run_tests",
            "Starts a Unity test run asynchronously and returns a job_id.",
            run_tests::handle_boxed,
        );

        // Test job polling
        self.register(
            "get_test_job",
            "Polls an async Unity test job by job_id.",
            get_test_job::handle_boxed,
        );

        // Unity refresh
        self.register(
            "refresh_unity",
            "Request a Unity asset database refresh and optionally a script compilation.",
            refresh_unity::handle_boxed,
        );

        // Instance selection
        self.register(
            "set_active_instance",
            "Set the active Unity instance for this client/session.",
            set_active_instance::handle_boxed,
        );

        // Batch execution
        self.register(
            "batch_execute",
            "Executes multiple MCP commands in a single batch for better performance.",
            batch_execute::handle_boxed,
        );

        // Custom tool execution
        self.register(
            "execute_custom_tool",
            "Execute a project-scoped custom tool registered by Unity.",
            execute_custom_tool::handle_boxed,
        );

        // Debug context
        self.register(
            "debug_request_context",
            "Return the current MCP request context details.",
            debug_request_context::handle_boxed,
        );

        // Script editing
        self.register(
            "script_apply_edits",
            "Structured C# edits (methods/classes) with safer boundaries.",
            script_apply_edits::handle_boxed,
        );

        // Script validation
        self.register(
            "validate_script",
            "Validate a C# script and return diagnostics.",
            validate_script::handle_boxed,
        );

        // Script creation
        self.register(
            "create_script",
            "Create a new C# script at the given project path.",
            create_script::handle_boxed,
        );

        // Script deletion
        self.register(
            "delete_script",
            "Delete a C# script by URI or Assets-relative path.",
            delete_script::handle_boxed,
        );

        // Text edits
        self.register(
            "apply_text_edits",
            "Apply small text edits to a C# script identified by URI.",
            apply_text_edits::handle_boxed,
        );

        // SHA retrieval
        self.register(
            "get_sha",
            "Get SHA256 and basic metadata for a Unity C# script.",
            get_sha::handle_boxed,
        );

        // Script capabilities
        self.register(
            "manage_script_capabilities",
            "Get manage_script capabilities (supported ops, limits, and guards).",
            manage_script_capabilities::handle_boxed,
        );
    }

    /// Register a tool with a boxed handler.
    fn register(&mut self, name: &str, description: &str, handler: ToolHandlerFn) {
        self.tools.insert(
            name.to_string(),
            ToolInfo {
                name: name.to_string(),
                description: description.to_string(),
                handler,
            },
        );
    }

    /// Get a tool by name.
    pub fn get(&self, name: &str) -> Option<&ToolInfo> {
        self.tools.get(name)
    }

    /// List all registered tools.
    pub fn list(&self) -> Vec<&ToolInfo> {
        self.tools.values().collect()
    }

    /// Execute a tool.
    pub async fn execute(
        &self,
        name: &str,
        ctx: &RequestContext,
        transport: &UnityTransportContext,
        params: HashMap<String, Value>,
    ) -> Result<McpResponse> {
        let tool = self
            .tools
            .get(name)
            .ok_or_else(|| crate::Error::ToolExecution(format!("Unknown tool: {}", name)))?;

        (tool.handler)(ctx, transport, params).await
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}
