//! Unity instance middleware for session-based routing.
//!
//! This middleware tracks the active Unity instance per client session,
//! allowing multiple MCP clients to target different Unity instances.

use dashmap::DashMap;
use std::sync::Arc;
use tracing::debug;

/// Key used to store the active instance in request state.
pub const UNITY_INSTANCE_KEY: &str = "unity_instance";

/// Middleware for managing per-session Unity instance targeting.
#[derive(Debug, Clone)]
pub struct UnityInstanceMiddleware {
    /// Maps client_id -> active Unity instance ID
    active_by_client: Arc<DashMap<String, String>>,
}

impl UnityInstanceMiddleware {
    /// Create a new Unity instance middleware.
    pub fn new() -> Self {
        Self {
            active_by_client: Arc::new(DashMap::new()),
        }
    }

    /// Set the active Unity instance for a client.
    pub fn set_active_instance(&self, client_id: &str, instance_id: &str) {
        debug!(
            "Setting active instance for client {}: {}",
            client_id, instance_id
        );
        self.active_by_client
            .insert(client_id.to_string(), instance_id.to_string());
    }

    /// Get the active Unity instance for a client.
    pub fn get_active_instance(&self, client_id: &str) -> Option<String> {
        self.active_by_client.get(client_id).map(|v| v.clone())
    }

    /// Clear the active Unity instance for a client.
    pub fn clear_active_instance(&self, client_id: &str) {
        debug!("Clearing active instance for client {}", client_id);
        self.active_by_client.remove(client_id);
    }

    /// Get the active instance, falling back to default if not set.
    pub fn get_active_instance_or_default(
        &self,
        client_id: &str,
        default: Option<&str>,
    ) -> Option<String> {
        self.get_active_instance(client_id)
            .or_else(|| default.map(String::from))
    }

    /// List all active client-instance mappings.
    pub fn list_active_instances(&self) -> Vec<(String, String)> {
        self.active_by_client
            .iter()
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect()
    }

    /// Remove all mappings for instances matching the given ID.
    pub fn remove_instance(&self, instance_id: &str) {
        let clients_to_remove: Vec<String> = self
            .active_by_client
            .iter()
            .filter(|entry| entry.value() == instance_id)
            .map(|entry| entry.key().clone())
            .collect();

        for client_id in clients_to_remove {
            self.active_by_client.remove(&client_id);
        }
    }
}

impl Default for UnityInstanceMiddleware {
    fn default() -> Self {
        Self::new()
    }
}

/// Global middleware instance.
static MIDDLEWARE: once_cell::sync::Lazy<UnityInstanceMiddleware> =
    once_cell::sync::Lazy::new(UnityInstanceMiddleware::new);

/// Get the global Unity instance middleware.
pub fn get_unity_instance_middleware() -> &'static UnityInstanceMiddleware {
    &MIDDLEWARE
}

/// Request context that provides access to the Unity instance.
#[derive(Debug, Clone)]
pub struct RequestContext {
    pub client_id: String,
    pub session_id: Option<String>,
    unity_instance: Option<String>,
}

impl RequestContext {
    /// Create a new request context.
    pub fn new(client_id: impl Into<String>) -> Self {
        let client_id = client_id.into();
        let unity_instance = MIDDLEWARE.get_active_instance(&client_id);

        Self {
            client_id,
            session_id: None,
            unity_instance,
        }
    }

    /// Create a context with a specific session ID.
    pub fn with_session(client_id: impl Into<String>, session_id: impl Into<String>) -> Self {
        let client_id = client_id.into();
        let unity_instance = MIDDLEWARE.get_active_instance(&client_id);

        Self {
            client_id,
            session_id: Some(session_id.into()),
            unity_instance,
        }
    }

    /// Get the Unity instance for this context.
    pub fn unity_instance(&self) -> Option<&str> {
        self.unity_instance.as_deref()
    }

    /// Set a specific Unity instance for this request.
    pub fn with_instance(mut self, instance: impl Into<String>) -> Self {
        self.unity_instance = Some(instance.into());
        self
    }

    /// Get state value by key.
    pub fn get_state(&self, key: &str) -> Option<String> {
        match key {
            UNITY_INSTANCE_KEY => self.unity_instance.clone(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_middleware_set_get() {
        let middleware = UnityInstanceMiddleware::new();

        // Initially no instance
        assert!(middleware.get_active_instance("client1").is_none());

        // Set instance
        middleware.set_active_instance("client1", "MyProject@abc123");
        assert_eq!(
            middleware.get_active_instance("client1"),
            Some("MyProject@abc123".to_string())
        );

        // Different client has no instance
        assert!(middleware.get_active_instance("client2").is_none());

        // Clear instance
        middleware.clear_active_instance("client1");
        assert!(middleware.get_active_instance("client1").is_none());
    }

    #[test]
    fn test_middleware_remove_instance() {
        let middleware = UnityInstanceMiddleware::new();

        middleware.set_active_instance("client1", "Project@abc");
        middleware.set_active_instance("client2", "Project@abc");
        middleware.set_active_instance("client3", "Other@xyz");

        // Remove all clients targeting Project@abc
        middleware.remove_instance("Project@abc");

        assert!(middleware.get_active_instance("client1").is_none());
        assert!(middleware.get_active_instance("client2").is_none());
        assert_eq!(
            middleware.get_active_instance("client3"),
            Some("Other@xyz".to_string())
        );
    }

    #[test]
    fn test_request_context() {
        let middleware = get_unity_instance_middleware();
        middleware.set_active_instance("test_client", "TestProject@test123");

        let ctx = RequestContext::new("test_client");
        assert_eq!(ctx.unity_instance(), Some("TestProject@test123"));

        // Override for specific request
        let ctx2 = ctx.with_instance("OtherProject@other");
        assert_eq!(ctx2.unity_instance(), Some("OtherProject@other"));

        // Cleanup
        middleware.clear_active_instance("test_client");
    }
}
