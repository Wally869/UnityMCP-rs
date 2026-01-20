//! MCP Server implementation.
//!
//! This module provides the main server that handles MCP protocol communication.

use axum::{
    extract::{
        ws::{WebSocket, WebSocketUpgrade},
        State,
    },
    response::{IntoResponse, Json},
    routing::{get, post},
    Router,
};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpService,
};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tracing::{error, info};

use crate::config::{ServerConfig, CONFIG};
use crate::error::Result;
use crate::mcp_handler::UnityMcpService;
use crate::middleware::RequestContext;
use crate::models::McpResponse;
use crate::services::custom_tool_service::get_custom_tool_service;
use crate::services::resources::ResourceRegistry;
use crate::services::tools::ToolRegistry;
use crate::telemetry::{record_milestone, record_telemetry, MilestoneType, RecordType};
use crate::transport::unity_transport::UnityTransportContext;
use crate::transport::{init_global_plugin_hub, PluginHub, PluginRegistry};

/// Shared application state.
pub struct AppState {
    pub plugin_hub: Arc<PluginHub>,
    pub plugin_registry: Arc<PluginRegistry>,
    pub tool_registry: Arc<ToolRegistry>,
    pub resource_registry: Arc<ResourceRegistry>,
    pub transport_context: Arc<UnityTransportContext>,
}

/// MCP Server.
pub struct McpServer {
    config: ServerConfig,
    state: Arc<AppState>,
}

impl McpServer {
    /// Create a new MCP server.
    pub fn new() -> Self {
        let config = CONFIG.clone();

        let plugin_registry = Arc::new(PluginRegistry::new());
        let plugin_hub = Arc::new(PluginHub::new(plugin_registry.clone()));

        // Initialize global plugin hub for mcp_handler access
        init_global_plugin_hub(plugin_hub.clone());

        let transport_context = Arc::new(UnityTransportContext::new(Some(plugin_hub.clone())));

        let state = Arc::new(AppState {
            plugin_hub,
            plugin_registry,
            tool_registry: Arc::new(ToolRegistry::new()),
            resource_registry: Arc::new(ResourceRegistry::new()),
            transport_context,
        });

        Self { config, state }
    }

    /// Run the server with HTTP transport.
    pub async fn run_http(self) -> Result<()> {
        let addr = SocketAddr::from((
            self.config
                .http_host
                .parse::<std::net::IpAddr>()
                .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)),
            self.config.http_port,
        ));

        info!("Starting MCP server with HTTP transport on {}", addr);

        // Record startup telemetry
        record_telemetry(
            RecordType::Startup,
            json!({
                "server_version": env!("CARGO_PKG_VERSION"),
                "transport": "http",
            }),
        );
        record_milestone(MilestoneType::FirstStartup);

        let app = self.build_router();

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;

        Ok(())
    }

    /// Run the server with STDIO transport.
    pub async fn run_stdio(self) -> Result<()> {
        info!("Starting MCP server with STDIO transport");

        // Record startup telemetry
        record_telemetry(
            RecordType::Startup,
            json!({
                "server_version": env!("CARGO_PKG_VERSION"),
                "transport": "stdio",
            }),
        );
        record_milestone(MilestoneType::FirstStartup);

        // Create the MCP service handler
        let service = UnityMcpService::new();

        // Create stdio transport and serve
        let transport = rmcp::transport::stdio();

        info!("MCP STDIO server starting...");

        match service.serve(transport).await {
            Ok(server) => {
                info!("MCP STDIO server running, waiting for requests...");
                if let Err(e) = server.waiting().await {
                    error!("MCP server error: {}", e);
                }
                info!("MCP STDIO server shutdown");
                Ok(())
            }
            Err(e) => {
                error!("Failed to start MCP STDIO server: {}", e);
                Err(crate::Error::Other(format!("STDIO server failed: {}", e)))
            }
        }
    }

    /// Build the Axum router.
    fn build_router(self) -> Router {
        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);

        let state = self.state;

        // Create the MCP HTTP service for /mcp endpoint
        let mcp_service = StreamableHttpService::new(
            || Ok(UnityMcpService::new()),
            LocalSessionManager::default().into(),
            Default::default(),
        );

        Router::new()
            // MCP protocol endpoint (streamable HTTP)
            .nest_service("/mcp", mcp_service)
            // Health check
            .route("/health", get(health_handler))
            // Plugin sessions
            .route("/plugin/sessions", get(sessions_handler))
            // WebSocket hub for Unity plugins
            .route("/hub/plugin", get(websocket_handler))
            // Tool execution
            .route("/tools/:name", post(tool_handler))
            // Resource reading
            .route("/resources/*uri", get(resource_handler))
            // Custom tool registration
            .route("/register-tools", post(register_tools_handler))
            .layer(cors)
            .with_state(state)
    }
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Route Handlers
// =============================================================================

/// Health check endpoint.
async fn health_handler() -> impl IntoResponse {
    info!("Health check requested");
    Json(json!({
        "status": "healthy",
        "timestamp": chrono::Utc::now().timestamp(),
        "message": "MCP for Unity server is running"
    }))
}

/// Plugin sessions endpoint.
async fn sessions_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let sessions = state.plugin_hub.get_sessions().await;
    Json(sessions)
}

/// WebSocket handler for Unity plugin connections.
async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_websocket(socket, state))
}

/// Handle WebSocket connection.
async fn handle_websocket(socket: WebSocket, state: Arc<AppState>) {
    state.plugin_hub.handle_connection(socket).await;
}

/// Tool execution handler.
async fn tool_handler(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(tool_name): axum::extract::Path<String>,
    Json(params): Json<HashMap<String, Value>>,
) -> impl IntoResponse {
    // Create request context
    let client_id = params
        .get("_client_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default")
        .to_string();

    let ctx = RequestContext::new(client_id);

    // Execute tool
    let result = state
        .tool_registry
        .execute(&tool_name, &ctx, &state.transport_context, params)
        .await;

    match result {
        Ok(response) => Json(serde_json::to_value(response).unwrap_or_default()),
        Err(e) => Json(serde_json::to_value(McpResponse::from(e)).unwrap_or_default()),
    }
}

/// Resource reading handler.
async fn resource_handler(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(uri): axum::extract::Path<String>,
) -> impl IntoResponse {
    let full_uri = format!("mcpforunity://{}", uri);
    let ctx = RequestContext::new("default");

    let result = state
        .resource_registry
        .read(&full_uri, &ctx, &state.transport_context)
        .await;

    match result {
        Ok(data) => Json(json!({
            "success": true,
            "data": data
        })),
        Err(e) => Json(json!({
            "success": false,
            "error": e.to_string()
        })),
    }
}

/// Custom tool registration handler.
async fn register_tools_handler(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    let project_id = payload
        .get("project_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");

    let tools = payload
        .get("tools")
        .and_then(|v| serde_json::from_value::<Vec<crate::models::ToolDefinitionModel>>(v.clone()).ok())
        .unwrap_or_default();

    get_custom_tool_service()
        .register_tools(project_id, tools.clone())
        .await;

    Json(json!({
        "success": true,
        "registered": tools.len()
    }))
}
