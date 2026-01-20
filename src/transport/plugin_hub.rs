//! WebSocket hub for Unity plugin communication.

use axum::extract::ws::{Message, WebSocket};
use dashmap::DashMap;
use futures::{SinkExt, StreamExt};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{oneshot, RwLock};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::config::CONFIG;
use crate::error::{Error, Result};
use crate::models::{
    normalize_unity_response, CommandResultPayload, ExecuteCommandMessage, IncomingMessage,
    McpResponse, PongPayload, RegisterMessagePayload, RegisterToolsPayload, RegisteredMessage,
    SessionDetails, SessionList, WelcomeMessage,
};
use crate::transport::plugin_registry::PluginRegistry;

/// Commands that should fail fast instead of blocking.
const FAST_FAIL_COMMANDS: &[&str] = &["read_console", "get_editor_state", "ping"];

/// Pending command entry.
struct PendingCommand {
    sender: oneshot::Sender<Value>,
    session_id: String,
}

/// Manages persistent WebSocket connections to Unity plugins.
#[derive(Clone)]
pub struct PluginHub {
    registry: Arc<PluginRegistry>,
    /// Session ID -> WebSocket sender
    connections: Arc<DashMap<String, tokio::sync::mpsc::Sender<Message>>>,
    /// Command ID -> Pending command
    pending: Arc<DashMap<String, PendingCommand>>,
}

impl PluginHub {
    /// Create a new plugin hub.
    pub fn new(registry: Arc<PluginRegistry>) -> Self {
        Self {
            registry,
            connections: Arc::new(DashMap::new()),
            pending: Arc::new(DashMap::new()),
        }
    }

    /// Handle a new WebSocket connection.
    pub async fn handle_connection(&self, socket: WebSocket) {
        let (mut ws_sender, mut ws_receiver) = socket.split();

        // Create a channel for sending messages to this connection
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Message>(32);

        // Session ID will be set after registration
        let session_id = Arc::new(RwLock::new(None::<String>));
        let session_id_clone = session_id.clone();

        // Send welcome message
        let welcome = WelcomeMessage::new(
            CONFIG.websocket_server_timeout.as_secs() as u32,
            CONFIG.websocket_keepalive_interval.as_secs() as u32,
        );
        if let Ok(msg) = serde_json::to_string(&welcome) {
            if ws_sender.send(Message::Text(msg)).await.is_err() {
                return;
            }
        }

        let hub = self.clone();
        let hub_clone = self.clone();

        // Spawn task to forward messages from channel to WebSocket
        let send_task = tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                if ws_sender.send(msg).await.is_err() {
                    break;
                }
            }
        });

        // Handle incoming messages
        while let Some(result) = ws_receiver.next().await {
            match result {
                Ok(Message::Text(text)) => {
                    if let Ok(msg) = serde_json::from_str::<IncomingMessage>(&text) {
                        match msg {
                            IncomingMessage::Register(payload) => {
                                if let Some(sid) = hub
                                    .handle_register(&tx, payload, session_id.clone())
                                    .await
                                {
                                    let mut guard = session_id.write().await;
                                    *guard = Some(sid);
                                }
                            }
                            IncomingMessage::RegisterTools(payload) => {
                                let guard = session_id.read().await;
                                if let Some(sid) = guard.as_ref() {
                                    hub.handle_register_tools(sid, payload).await;
                                }
                            }
                            IncomingMessage::Pong(payload) => {
                                hub.handle_pong(payload).await;
                            }
                            IncomingMessage::CommandResult(payload) => {
                                hub.handle_command_result(payload).await;
                            }
                        }
                    } else {
                        debug!("Ignoring unrecognized message: {}", text);
                    }
                }
                Ok(Message::Close(_)) => break,
                Err(e) => {
                    warn!("WebSocket error: {}", e);
                    break;
                }
                _ => {}
            }
        }

        // Cleanup on disconnect
        send_task.abort();

        let guard = session_id_clone.read().await;
        if let Some(sid) = guard.as_ref() {
            hub_clone.handle_disconnect(sid).await;
        }
    }

    /// Handle plugin registration.
    async fn handle_register(
        &self,
        tx: &tokio::sync::mpsc::Sender<Message>,
        payload: RegisterMessagePayload,
        _session_id_holder: Arc<RwLock<Option<String>>>,
    ) -> Option<String> {
        if payload.project_hash.is_empty() {
            warn!("Plugin registration missing project_hash");
            return None;
        }

        let session_id = Uuid::new_v4().to_string();

        // Send registration confirmation
        let response = RegisteredMessage::new(&session_id);
        if let Ok(msg) = serde_json::to_string(&response) {
            if tx.send(Message::Text(msg)).await.is_err() {
                return None;
            }
        }

        // Register the session
        self.registry
            .register(
                &session_id,
                &payload.project_name,
                &payload.project_hash,
                &payload.unity_version,
            )
            .await;

        // Store the connection
        self.connections.insert(session_id.clone(), tx.clone());

        info!(
            "Plugin registered: {} ({})",
            payload.project_name, payload.project_hash
        );

        Some(session_id)
    }

    /// Handle tool registration.
    async fn handle_register_tools(&self, session_id: &str, payload: RegisterToolsPayload) {
        self.registry
            .register_tools_for_session(session_id, payload.tools.clone())
            .await;
        info!(
            "Registered {} tools for session {}",
            payload.tools.len(),
            session_id
        );
    }

    /// Handle pong (heartbeat) message.
    async fn handle_pong(&self, payload: PongPayload) {
        if let Some(session_id) = payload.session_id {
            self.registry.touch(&session_id).await;
        }
    }

    /// Handle command result from plugin.
    async fn handle_command_result(&self, payload: CommandResultPayload) {
        if payload.id.is_empty() {
            warn!("Command result missing id");
            return;
        }

        if let Some((_, pending)) = self.pending.remove(&payload.id) {
            let _ = pending.sender.send(payload.result);
        }
    }

    /// Handle plugin disconnect.
    async fn handle_disconnect(&self, session_id: &str) {
        self.connections.remove(session_id);

        // Fail any pending commands for this session
        let pending_ids: Vec<String> = self
            .pending
            .iter()
            .filter(|entry| entry.value().session_id == session_id)
            .map(|entry| entry.key().clone())
            .collect();

        for command_id in pending_ids {
            if let Some((_, pending)) = self.pending.remove(&command_id) {
                let _ = pending.sender.send(serde_json::json!({
                    "success": false,
                    "error": format!("Unity plugin session {} disconnected", session_id),
                    "hint": "retry"
                }));
            }
        }

        self.registry.unregister(session_id).await;
        info!("Plugin session {} disconnected", session_id);
    }

    /// Send a command to a specific session.
    pub async fn send_command(
        &self,
        session_id: &str,
        command_type: &str,
        params: HashMap<String, Value>,
    ) -> Result<Value> {
        let tx = self
            .connections
            .get(session_id)
            .ok_or_else(|| Error::Connection(format!("Session {} not connected", session_id)))?
            .clone();

        let command_id = Uuid::new_v4().to_string();

        // Determine timeout
        let (unity_timeout, server_wait) = if FAST_FAIL_COMMANDS.contains(&command_type) {
            let fast = CONFIG.websocket_fast_fail_timeout.as_secs_f64();
            (fast, fast)
        } else {
            let base = CONFIG.websocket_command_timeout.as_secs_f64();
            // Check for custom timeout in params
            let requested = params
                .get("timeout_seconds")
                .or_else(|| params.get("timeoutSeconds"))
                .and_then(|v| v.as_f64())
                .map(|t| t.clamp(1.0, 3600.0))
                .unwrap_or(base);
            (requested, requested + 5.0)
        };

        // Create response channel
        let (sender, receiver) = oneshot::channel();
        self.pending.insert(
            command_id.clone(),
            PendingCommand {
                sender,
                session_id: session_id.to_string(),
            },
        );

        // Send command
        let msg = ExecuteCommandMessage::new(&command_id, command_type, params, unity_timeout);
        let json = serde_json::to_string(&msg)?;

        if tx.send(Message::Text(json)).await.is_err() {
            self.pending.remove(&command_id);
            return Err(Error::Connection("Failed to send command".to_string()));
        }

        // Wait for response
        let result = tokio::time::timeout(Duration::from_secs_f64(server_wait), receiver).await;

        // Cleanup
        self.pending.remove(&command_id);

        match result {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(_)) => Err(Error::PluginDisconnected(session_id.to_string())),
            Err(_) => {
                if FAST_FAIL_COMMANDS.contains(&command_type) {
                    Ok(serde_json::json!({
                        "success": false,
                        "error": format!("Unity did not respond to '{}' within {:.1}s; please retry", command_type, server_wait),
                        "hint": "retry"
                    }))
                } else {
                    Err(Error::Timeout(format!(
                        "Command {} timed out after {:.1}s",
                        command_type, server_wait
                    )))
                }
            }
        }
    }

    /// Resolve a Unity instance identifier to an active plugin session.
    ///
    /// During Unity domain reloads the plugin's WebSocket session is torn down
    /// and reconnected shortly afterwards. Instead of failing immediately when
    /// no sessions are available, we wait for a bounded period for a plugin
    /// to reconnect.
    pub async fn resolve_session_id(&self, unity_instance: Option<&str>) -> Result<String> {
        let max_wait = CONFIG.session_resolve_max_wait;
        let sleep_duration = Duration::from_millis(CONFIG.reload_retry_ms.min(250));

        // Parse the target hash from the instance identifier
        let target_hash = unity_instance.map(|id| {
            if id.contains('@') {
                id.rsplit_once('@').map(|(_, h)| h).unwrap_or(id)
            } else {
                id
            }
        });

        let try_resolve = || async {
            if let Some(hash) = target_hash {
                let session_id = self.registry.get_session_id_by_hash(hash).await;
                let count = self.registry.session_count();
                (session_id, count)
            } else {
                let sessions = self.registry.list_sessions().await;
                let count = sessions.len();
                if count == 0 {
                    (None, count)
                } else if count == 1 {
                    (Some(sessions.keys().next().unwrap().clone()), count)
                } else {
                    // Multiple sessions but no explicit target
                    (None, count)
                }
            }
        };

        let (mut session_id, mut session_count) = try_resolve().await;
        let start = Instant::now();

        // Wait for a session to appear if none available
        while session_id.is_none() && start.elapsed() < max_wait {
            // Check for ambiguous case
            if target_hash.is_none() && session_count > 1 {
                return Err(Error::AmbiguousInstance);
            }

            tokio::time::sleep(sleep_duration).await;
            let result = try_resolve().await;
            session_id = result.0;
            session_count = result.1;
        }

        // Final ambiguity check
        if session_id.is_none() && target_hash.is_none() && session_count > 1 {
            return Err(Error::AmbiguousInstance);
        }

        session_id.ok_or(Error::NoUnitySessions)
    }

    /// Send a command to a Unity instance, resolving the session first.
    pub async fn send_command_for_instance(
        &self,
        unity_instance: Option<&str>,
        command_type: &str,
        params: HashMap<String, Value>,
    ) -> Result<McpResponse> {
        // Resolve session
        let session_id = match self.resolve_session_id(unity_instance).await {
            Ok(id) => id,
            Err(Error::NoUnitySessions) => {
                return Ok(McpResponse::retry_with_data(
                    "Unity session not available; please retry",
                    serde_json::json!({
                        "reason": "no_unity_session",
                        "retry_after_ms": CONFIG.reload_retry_ms
                    }),
                ));
            }
            Err(e) => return Err(e),
        };

        // For fast-fail commands, do a readiness probe first
        if FAST_FAIL_COMMANDS.contains(&command_type) && command_type != "ping" {
            let max_wait = CONFIG.session_ready_wait;
            let start = Instant::now();

            while start.elapsed() < max_wait {
                match self
                    .send_command(&session_id, "ping", HashMap::new())
                    .await
                {
                    Ok(probe) => {
                        if let Some(obj) = probe.as_object() {
                            if obj.get("status") == Some(&Value::String("success".to_string())) {
                                if let Some(result) = obj.get("result").and_then(|r| r.as_object())
                                {
                                    if result.get("message")
                                        == Some(&Value::String("pong".to_string()))
                                    {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Err(_) => {}
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }

            if start.elapsed() >= max_wait {
                return Ok(McpResponse::error_with_retry(format!(
                    "Unity session not ready for '{}' (ping not answered); please retry",
                    command_type
                )));
            }
        }

        // Send the actual command
        let raw = self.send_command(&session_id, command_type, params).await?;
        Ok(normalize_unity_response(raw))
    }

    /// Get list of active sessions.
    pub async fn get_sessions(&self) -> SessionList {
        let sessions = self.registry.list_sessions().await;
        SessionList {
            sessions: sessions
                .into_iter()
                .map(|(id, session)| {
                    (
                        id,
                        SessionDetails {
                            project: session.project_name,
                            hash: session.project_hash,
                            unity_version: session.unity_version,
                            connected_at: session.connected_at.to_rfc3339(),
                        },
                    )
                })
                .collect(),
        }
    }

    /// Get tools for a specific project.
    pub async fn get_tools_for_project(&self, project_hash: &str) -> Vec<crate::models::ToolDefinitionModel> {
        if let Some(session_id) = self.registry.get_session_id_by_hash(project_hash).await {
            if let Some(session) = self.registry.get_session(&session_id).await {
                return session.tools.values().cloned().collect();
            }
        }
        Vec::new()
    }

    /// Get a specific tool definition.
    pub async fn get_tool_definition(
        &self,
        project_hash: &str,
        tool_name: &str,
    ) -> Option<crate::models::ToolDefinitionModel> {
        if let Some(session_id) = self.registry.get_session_id_by_hash(project_hash).await {
            if let Some(session) = self.registry.get_session(&session_id).await {
                return session.tools.get(tool_name).cloned();
            }
        }
        None
    }
}
