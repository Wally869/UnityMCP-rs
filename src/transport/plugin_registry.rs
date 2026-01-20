//! In-memory registry for connected Unity plugin sessions.

use chrono::{DateTime, Utc};
use dashmap::DashMap;
use std::collections::HashMap;
use std::sync::Arc;

use crate::models::ToolDefinitionModel;

/// Represents a single Unity plugin connection.
#[derive(Debug, Clone)]
pub struct PluginSession {
    pub session_id: String,
    pub project_name: String,
    pub project_hash: String,
    pub unity_version: String,
    pub registered_at: DateTime<Utc>,
    pub connected_at: DateTime<Utc>,
    pub tools: HashMap<String, ToolDefinitionModel>,
    pub project_id: Option<String>,
}

impl PluginSession {
    /// Create a new plugin session.
    pub fn new(
        session_id: impl Into<String>,
        project_name: impl Into<String>,
        project_hash: impl Into<String>,
        unity_version: impl Into<String>,
    ) -> Self {
        let now = Utc::now();
        Self {
            session_id: session_id.into(),
            project_name: project_name.into(),
            project_hash: project_hash.into(),
            unity_version: unity_version.into(),
            registered_at: now,
            connected_at: now,
            tools: HashMap::new(),
            project_id: None,
        }
    }

    /// Update the connected_at timestamp.
    pub fn touch(&mut self) {
        self.connected_at = Utc::now();
    }
}

/// Stores active plugin sessions in-memory.
///
/// The registry is optimized for quick lookup by either `session_id` or
/// `project_hash` (which is used as the canonical "instance id" across the
/// HTTP command routing stack).
#[derive(Debug, Clone)]
pub struct PluginRegistry {
    /// Session ID -> PluginSession
    sessions: Arc<DashMap<String, PluginSession>>,
    /// Project hash -> Session ID (for quick lookup)
    hash_to_session: Arc<DashMap<String, String>>,
}

impl PluginRegistry {
    /// Create a new plugin registry.
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(DashMap::new()),
            hash_to_session: Arc::new(DashMap::new()),
        }
    }

    /// Register (or replace) a plugin session.
    ///
    /// If an existing session already claims the same `project_hash` it will be
    /// replaced, ensuring that reconnect scenarios always map to the latest
    /// WebSocket connection.
    pub async fn register(
        &self,
        session_id: impl Into<String>,
        project_name: impl Into<String>,
        project_hash: impl Into<String>,
        unity_version: impl Into<String>,
    ) -> PluginSession {
        let session_id = session_id.into();
        let project_name = project_name.into();
        let project_hash = project_hash.into();
        let unity_version = unity_version.into();

        let session = PluginSession::new(
            session_id.clone(),
            project_name,
            project_hash.clone(),
            unity_version,
        );

        // Remove old mapping for this hash if it existed under a different session
        if let Some(entry) = self.hash_to_session.get(&project_hash) {
            let previous_session_id = entry.value().clone();
            if previous_session_id != session_id {
                self.sessions.remove(&previous_session_id);
            }
        }

        self.sessions.insert(session_id.clone(), session.clone());
        self.hash_to_session.insert(project_hash, session_id);

        session
    }

    /// Update the `connected_at` timestamp when a heartbeat is received.
    pub async fn touch(&self, session_id: &str) {
        if let Some(mut session) = self.sessions.get_mut(session_id) {
            session.touch();
        }
    }

    /// Remove a plugin session from the registry.
    pub async fn unregister(&self, session_id: &str) {
        if let Some((_, session)) = self.sessions.remove(session_id) {
            // Only delete the mapping if it still points at the removed session.
            if let Some(entry) = self.hash_to_session.get(&session.project_hash) {
                if entry.value() == session_id {
                    drop(entry);
                    self.hash_to_session.remove(&session.project_hash);
                }
            }
        }
    }

    /// Register tools for a specific session.
    pub async fn register_tools_for_session(
        &self,
        session_id: &str,
        tools: Vec<ToolDefinitionModel>,
    ) {
        if let Some(mut session) = self.sessions.get_mut(session_id) {
            // Replace existing tools
            session.tools.clear();
            for tool in tools {
                session.tools.insert(tool.name.clone(), tool);
            }
        }
    }

    /// Fetch a session by its `session_id`.
    pub async fn get_session(&self, session_id: &str) -> Option<PluginSession> {
        self.sessions.get(session_id).map(|s| s.clone())
    }

    /// Resolve a `project_hash` (Unity instance id) to a session id.
    pub async fn get_session_id_by_hash(&self, project_hash: &str) -> Option<String> {
        self.hash_to_session.get(project_hash).map(|s| s.clone())
    }

    /// Return a shallow copy of all known sessions.
    pub async fn list_sessions(&self) -> HashMap<String, PluginSession> {
        self.sessions
            .iter()
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect()
    }

    /// Get the number of active sessions.
    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    /// Check if a specific hash has an active session.
    pub fn has_session_for_hash(&self, project_hash: &str) -> bool {
        self.hash_to_session.contains_key(project_hash)
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_register_and_lookup() {
        let registry = PluginRegistry::new();

        let session = registry
            .register("session1", "MyProject", "abc123", "2023.2.0")
            .await;

        assert_eq!(session.session_id, "session1");
        assert_eq!(session.project_name, "MyProject");

        // Lookup by session_id
        let found = registry.get_session("session1").await;
        assert!(found.is_some());
        assert_eq!(found.unwrap().project_hash, "abc123");

        // Lookup by hash
        let session_id = registry.get_session_id_by_hash("abc123").await;
        assert_eq!(session_id, Some("session1".to_string()));
    }

    #[tokio::test]
    async fn test_replace_on_reconnect() {
        let registry = PluginRegistry::new();

        // First connection
        registry
            .register("session1", "MyProject", "abc123", "2023.2.0")
            .await;

        // Same project reconnects with new session
        registry
            .register("session2", "MyProject", "abc123", "2023.2.0")
            .await;

        // Old session should be gone
        assert!(registry.get_session("session1").await.is_none());

        // New session should be mapped
        let session_id = registry.get_session_id_by_hash("abc123").await;
        assert_eq!(session_id, Some("session2".to_string()));
    }

    #[tokio::test]
    async fn test_unregister() {
        let registry = PluginRegistry::new();

        registry
            .register("session1", "MyProject", "abc123", "2023.2.0")
            .await;

        registry.unregister("session1").await;

        assert!(registry.get_session("session1").await.is_none());
        assert!(registry.get_session_id_by_hash("abc123").await.is_none());
    }

    #[tokio::test]
    async fn test_register_tools() {
        let registry = PluginRegistry::new();

        registry
            .register("session1", "MyProject", "abc123", "2023.2.0")
            .await;

        let tools = vec![
            ToolDefinitionModel::new("tool1").with_description("First tool"),
            ToolDefinitionModel::new("tool2").with_description("Second tool"),
        ];

        registry.register_tools_for_session("session1", tools).await;

        let session = registry.get_session("session1").await.unwrap();
        assert_eq!(session.tools.len(), 2);
        assert!(session.tools.contains_key("tool1"));
        assert!(session.tools.contains_key("tool2"));
    }
}
