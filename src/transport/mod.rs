//! Transport layer for Unity communication.
//!
//! This module provides two transport modes:
//! - HTTP/WebSocket: Modern transport using WebSocket connections
//! - STDIO/TCP: Legacy transport using TCP sockets with framing protocol

pub mod plugin_hub;
pub mod plugin_registry;
pub mod unity_transport;

pub mod legacy;

pub use plugin_hub::PluginHub;
pub use plugin_registry::{PluginRegistry, PluginSession};
pub use unity_transport::{send_with_unity_instance, TransportMode};

use std::sync::Arc;
use once_cell::sync::OnceCell;

/// Global plugin hub instance for STDIO mode.
static GLOBAL_PLUGIN_HUB: OnceCell<Arc<PluginHub>> = OnceCell::new();

/// Initialize the global plugin hub (call once at startup).
pub fn init_global_plugin_hub(hub: Arc<PluginHub>) {
    let _ = GLOBAL_PLUGIN_HUB.set(hub);
}

/// Get the global plugin hub.
pub fn get_global_plugin_hub() -> Option<Arc<PluginHub>> {
    GLOBAL_PLUGIN_HUB.get().cloned()
}
