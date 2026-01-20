//! TCP socket connection to Unity with framing protocol.

use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use parking_lot::Mutex;
use tracing::{debug, info};

use crate::config::CONFIG;
use crate::error::{Error, Result};
use crate::models::{normalize_unity_response, McpResponse, UnityInstanceInfo};
use crate::transport::legacy::PortDiscovery;

/// Maximum payload size (64MB).
const MAX_PAYLOAD_SIZE: usize = 64 * 1024 * 1024;

/// TCP connection to a Unity Editor instance.
pub struct UnityConnection {
    stream: Option<TcpStream>,
    instance: UnityInstanceInfo,
    framing_enabled: bool,
}

impl UnityConnection {
    /// Create a new connection to a Unity instance.
    pub fn new(instance: UnityInstanceInfo) -> Self {
        Self {
            stream: None,
            instance,
            framing_enabled: CONFIG.require_framing,
        }
    }

    /// Connect to the Unity instance.
    pub fn connect(&mut self) -> Result<()> {
        let addr = format!("{}:{}", CONFIG.unity_host, self.instance.port);
        debug!("Connecting to Unity at {}", addr);

        let stream = TcpStream::connect_timeout(
            &addr.parse().map_err(|e| Error::Connection(format!("Invalid address: {}", e)))?,
            CONFIG.connection_timeout,
        )?;

        // Configure socket
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(CONFIG.connection_timeout))?;
        stream.set_write_timeout(Some(CONFIG.connection_timeout))?;

        self.stream = Some(stream);

        // Perform handshake if framing is required
        if self.framing_enabled {
            self.handshake()?;
        }

        info!("Connected to Unity instance: {}", self.instance.id);
        Ok(())
    }

    /// Disconnect from Unity.
    pub fn disconnect(&mut self) {
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    /// Check if connected.
    pub fn is_connected(&self) -> bool {
        self.stream.is_some()
    }

    /// Perform framing handshake.
    fn handshake(&mut self) -> Result<()> {
        let stream = self.stream.as_mut().ok_or(Error::Connection("Not connected".to_string()))?;

        // Set short timeout for handshake
        stream.set_read_timeout(Some(CONFIG.handshake_timeout))?;

        // Read handshake message
        let mut buf = [0u8; 64];
        let n = stream.read(&mut buf)?;

        let handshake = String::from_utf8_lossy(&buf[..n]);
        if !handshake.starts_with("FRAMING=1") {
            return Err(Error::Connection(format!(
                "Invalid handshake response: {}",
                handshake.trim()
            )));
        }

        debug!("Framing handshake successful");

        // Restore normal timeout
        stream.set_read_timeout(Some(CONFIG.connection_timeout))?;

        Ok(())
    }

    /// Send a command and receive the response.
    pub fn send_command(&mut self, command: &str, params: &HashMap<String, Value>) -> Result<Value> {
        let framing_enabled = self.framing_enabled;
        let stream = self.stream.as_mut().ok_or(Error::Connection("Not connected".to_string()))?;

        // Build command payload
        let payload = serde_json::json!({
            "command": command,
            "params": params
        });
        let payload_bytes = serde_json::to_vec(&payload)?;

        if framing_enabled {
            Self::send_framed(stream, &payload_bytes)?;
            Self::receive_framed(stream)
        } else {
            Self::send_raw(stream, &payload_bytes)?;
            Self::receive_raw(stream)
        }
    }

    /// Send a framed message.
    fn send_framed(stream: &mut TcpStream, data: &[u8]) -> Result<()> {
        // Write 4-byte length prefix (big-endian)
        let len = data.len() as u32;
        stream.write_all(&len.to_be_bytes())?;
        stream.write_all(data)?;
        stream.flush()?;
        Ok(())
    }

    /// Receive a framed response.
    fn receive_framed(stream: &mut TcpStream) -> Result<Value> {
        stream.set_read_timeout(Some(CONFIG.framed_receive_timeout))?;

        let mut heartbeat_count = 0;

        loop {
            // Read 4-byte length
            let mut len_buf = [0u8; 4];
            stream.read_exact(&mut len_buf)?;
            let len = u32::from_be_bytes(len_buf) as usize;

            // Zero-length frame is a heartbeat
            if len == 0 {
                heartbeat_count += 1;
                if heartbeat_count > CONFIG.max_heartbeat_frames {
                    return Err(Error::Timeout("Too many heartbeat frames".to_string()));
                }
                debug!("Received heartbeat frame {}", heartbeat_count);
                continue;
            }

            // Validate length
            if len > MAX_PAYLOAD_SIZE {
                return Err(Error::Transport(format!(
                    "Payload too large: {} bytes (max {})",
                    len, MAX_PAYLOAD_SIZE
                )));
            }

            // Read payload
            let mut payload = vec![0u8; len];
            stream.read_exact(&mut payload)?;

            // Parse JSON
            let value: Value = serde_json::from_slice(&payload)?;
            return Ok(value);
        }
    }

    /// Send a raw (unframed) message.
    fn send_raw(stream: &mut TcpStream, data: &[u8]) -> Result<()> {
        stream.write_all(data)?;
        stream.flush()?;
        Ok(())
    }

    /// Receive a raw (unframed) response.
    fn receive_raw(stream: &mut TcpStream) -> Result<Value> {
        let mut buf = vec![0u8; CONFIG.buffer_size];
        let n = stream.read(&mut buf)?;
        buf.truncate(n);

        let value: Value = serde_json::from_slice(&buf)?;
        Ok(value)
    }
}

impl Drop for UnityConnection {
    fn drop(&mut self) {
        self.disconnect();
    }
}

/// Pool of connections to Unity instances.
pub struct UnityConnectionPool {
    connections: Mutex<HashMap<String, UnityConnection>>,
    instances: Mutex<Vec<UnityInstanceInfo>>,
    port_discovery: PortDiscovery,
    default_instance: Option<String>,
}

impl UnityConnectionPool {
    /// Create a new connection pool.
    pub fn new() -> Self {
        Self {
            connections: Mutex::new(HashMap::new()),
            instances: Mutex::new(Vec::new()),
            port_discovery: PortDiscovery::new(),
            default_instance: std::env::var("UNITY_MCP_DEFAULT_INSTANCE").ok(),
        }
    }

    /// Discover all available Unity instances.
    pub fn discover_all_instances(&self) -> Vec<UnityInstanceInfo> {
        let instances = self.port_discovery.discover_instances();
        let mut guard = self.instances.lock();
        *guard = instances.clone();
        instances
    }

    /// Get a connection to a specific instance.
    pub fn get_connection_for(&self, instance_id: &str) -> Result<()> {
        let instances = self.instances.lock();
        let instance = instances
            .iter()
            .find(|i| i.matches(instance_id))
            .ok_or_else(|| Error::InstanceNotFound(instance_id.to_string()))?
            .clone();
        drop(instances);

        let mut connections = self.connections.lock();
        if !connections.contains_key(&instance.id) {
            let mut conn = UnityConnection::new(instance.clone());
            conn.connect()?;
            connections.insert(instance.id.clone(), conn);
        }

        Ok(())
    }

    /// Get the default connection.
    pub fn get_connection(&self) -> Result<String> {
        // Try default instance first
        if let Some(ref default) = self.default_instance {
            if self.get_connection_for(default).is_ok() {
                let instances = self.instances.lock();
                if let Some(inst) = instances.iter().find(|i| i.matches(default)) {
                    return Ok(inst.id.clone());
                }
            }
        }

        // Otherwise, use first available instance
        let instances = self.instances.lock();
        if instances.is_empty() {
            return Err(Error::NoUnitySessions);
        }

        let instance = instances[0].clone();
        drop(instances);

        self.get_connection_for(&instance.id)?;
        Ok(instance.id)
    }

    /// Send a command to a specific instance.
    pub fn send_command(
        &self,
        instance_id: &str,
        command: &str,
        params: &HashMap<String, Value>,
    ) -> Result<Value> {
        let mut connections = self.connections.lock();
        let conn = connections
            .get_mut(instance_id)
            .ok_or_else(|| Error::InstanceNotFound(instance_id.to_string()))?;

        conn.send_command(command, params)
    }

    /// Disconnect from all instances.
    pub fn disconnect_all(&self) {
        let mut connections = self.connections.lock();
        for (_, mut conn) in connections.drain() {
            conn.disconnect();
        }
    }
}

impl Default for UnityConnectionPool {
    fn default() -> Self {
        Self::new()
    }
}

/// Global connection pool instance.
static CONNECTION_POOL: once_cell::sync::Lazy<Arc<Mutex<UnityConnectionPool>>> =
    once_cell::sync::Lazy::new(|| Arc::new(Mutex::new(UnityConnectionPool::new())));

/// Get the global connection pool.
pub fn get_unity_connection_pool() -> Arc<Mutex<UnityConnectionPool>> {
    CONNECTION_POOL.clone()
}

/// Send a command via STDIO transport.
pub async fn send_command_stdio(
    unity_instance: Option<&str>,
    command_type: &str,
    params: HashMap<String, Value>,
) -> Result<McpResponse> {
    // Run blocking IO in a separate thread
    let command_type = command_type.to_string();
    let unity_instance = unity_instance.map(String::from);

    let result = tokio::task::spawn_blocking(move || {
        let pool = CONNECTION_POOL.lock();

        // Resolve instance
        let instance_id = if let Some(ref inst) = unity_instance {
            pool.get_connection_for(inst)?;
            let instances = pool.instances.lock();
            instances
                .iter()
                .find(|i| i.matches(inst))
                .map(|i| i.id.clone())
                .ok_or_else(|| Error::InstanceNotFound(inst.clone()))?
        } else {
            pool.get_connection()?
        };

        // Send command
        pool.send_command(&instance_id, &command_type, &params)
    })
    .await
    .map_err(|e| Error::Other(e.to_string()))??;

    Ok(normalize_unity_response(result))
}
