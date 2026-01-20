//! Legacy STDIO/TCP transport for Unity communication.
//!
//! This module provides the original transport mechanism using TCP sockets
//! with a custom framing protocol.

mod port_discovery;
mod unity_connection;

pub use port_discovery::PortDiscovery;
pub use unity_connection::{
    get_unity_connection_pool, send_command_stdio, UnityConnection, UnityConnectionPool,
};
