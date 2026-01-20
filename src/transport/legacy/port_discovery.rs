//! Port discovery for Unity Editor instances.
//!
//! Discovers Unity instances by scanning for listening TCP ports.

use std::time::{Duration, Instant};
use parking_lot::Mutex;
use tracing::debug;

use crate::config::CONFIG;
use crate::models::UnityInstanceInfo;

/// Port range for Unity MCP plugin.
const PORT_RANGE_START: u16 = 6400;
const PORT_RANGE_END: u16 = 6500;

/// Cache entry for discovered ports.
struct CacheEntry {
    instances: Vec<UnityInstanceInfo>,
    timestamp: Instant,
}

/// Discovers Unity Editor instances by scanning TCP ports.
pub struct PortDiscovery {
    cache: Mutex<Option<CacheEntry>>,
}

impl PortDiscovery {
    /// Create a new port discovery instance.
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(None),
        }
    }

    /// Discover all available Unity instances.
    pub fn discover_instances(&self) -> Vec<UnityInstanceInfo> {
        // Check cache
        {
            let cache = self.cache.lock();
            if let Some(ref entry) = *cache {
                if entry.timestamp.elapsed() < CONFIG.port_registry_ttl {
                    debug!("Returning cached instances");
                    return entry.instances.clone();
                }
            }
        }

        // Scan ports
        let instances = self.scan_ports();

        // Update cache
        {
            let mut cache = self.cache.lock();
            *cache = Some(CacheEntry {
                instances: instances.clone(),
                timestamp: Instant::now(),
            });
        }

        instances
    }

    /// Scan ports for Unity instances.
    fn scan_ports(&self) -> Vec<UnityInstanceInfo> {
        let mut instances = Vec::new();

        for port in PORT_RANGE_START..=PORT_RANGE_END {
            if let Some(instance) = self.probe_port(port) {
                instances.push(instance);
            }
        }

        debug!("Discovered {} Unity instances", instances.len());
        instances
    }

    /// Probe a specific port to see if a Unity instance is listening.
    fn probe_port(&self, port: u16) -> Option<UnityInstanceInfo> {
        use std::net::TcpStream;

        let addr = format!("{}:{}", CONFIG.unity_host, port);

        // Try to connect with a short timeout
        let stream = TcpStream::connect_timeout(
            &addr.parse().ok()?,
            Duration::from_millis(100),
        ).ok()?;

        // Successfully connected - there's something listening
        drop(stream);

        // For now, create a placeholder instance
        // In a real implementation, we'd query the port for project info
        Some(UnityInstanceInfo {
            id: format!("Unity@{:08x}", port as u32),
            name: format!("Unity (port {})", port),
            path: String::new(),
            hash: format!("{:08x}", port as u32),
            port,
            status: "running".to_string(),
            last_heartbeat: Some(chrono::Utc::now()),
            unity_version: None,
        })
    }

    /// Clear the discovery cache.
    pub fn clear_cache(&self) {
        let mut cache = self.cache.lock();
        *cache = None;
    }
}

impl Default for PortDiscovery {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_discovery_caching() {
        let discovery = PortDiscovery::new();

        // First call should scan
        let _instances1 = discovery.discover_instances();

        // Second call should use cache (same result)
        let _instances2 = discovery.discover_instances();

        // Clear cache
        discovery.clear_cache();

        // Should scan again
        let _instances3 = discovery.discover_instances();
    }
}
