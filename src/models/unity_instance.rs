//! Unity instance information.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Information about a Unity Editor instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnityInstanceInfo {
    /// Instance ID in "ProjectName@hash" format or fallback to hash.
    pub id: String,

    /// Project name extracted from path.
    pub name: String,

    /// Full project path (Assets folder).
    pub path: String,

    /// 8-char hash of project path.
    pub hash: String,

    /// TCP port.
    pub port: u16,

    /// Status: "running", "reloading", "offline".
    pub status: String,

    /// Last heartbeat timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_heartbeat: Option<DateTime<Utc>>,

    /// Unity version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unity_version: Option<String>,
}

impl UnityInstanceInfo {
    /// Create a new Unity instance info.
    pub fn new(
        name: impl Into<String>,
        path: impl Into<String>,
        port: u16,
    ) -> Self {
        let name = name.into();
        let path = path.into();
        let hash = Self::compute_hash(&path);
        let id = format!("{}@{}", name, hash);

        Self {
            id,
            name,
            path,
            hash,
            port,
            status: "running".to_string(),
            last_heartbeat: Some(Utc::now()),
            unity_version: None,
        }
    }

    /// Compute the 8-character hash of a path.
    pub fn compute_hash(path: &str) -> String {
        use sha1::{Sha1, Digest};
        let mut hasher = Sha1::new();
        hasher.update(path.as_bytes());
        let result = hasher.finalize();
        hex::encode(&result[..4]) // 8 hex chars = 4 bytes
    }

    /// Update the status.
    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    /// Update the last heartbeat to now.
    pub fn touch(&mut self) {
        self.last_heartbeat = Some(Utc::now());
    }

    /// Check if this instance matches a given identifier.
    ///
    /// Accepts:
    /// - Full ID ("ProjectName@abc12345")
    /// - Just the hash ("abc12345")
    /// - Project name ("ProjectName")
    pub fn matches(&self, identifier: &str) -> bool {
        if identifier == self.id {
            return true;
        }
        if identifier == self.hash {
            return true;
        }
        // Check if identifier is "Name@hash" format and extract hash
        if let Some((_name, hash)) = identifier.rsplit_once('@') {
            if hash == self.hash {
                return true;
            }
        }
        // Check by name (case-insensitive)
        if identifier.eq_ignore_ascii_case(&self.name) {
            return true;
        }
        false
    }

    /// Parse an instance identifier to extract the hash.
    ///
    /// Returns the hash portion if the identifier contains '@', otherwise returns the whole string.
    pub fn parse_hash(identifier: &str) -> &str {
        identifier.rsplit_once('@').map(|(_, h)| h).unwrap_or(identifier)
    }
}

impl std::fmt::Display for UnityInstanceInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (port: {}, status: {})",
            self.id, self.port, self.status
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_hash() {
        let hash = UnityInstanceInfo::compute_hash("/path/to/project");
        assert_eq!(hash.len(), 8);

        // Same path should produce same hash
        let hash2 = UnityInstanceInfo::compute_hash("/path/to/project");
        assert_eq!(hash, hash2);

        // Different path should produce different hash
        let hash3 = UnityInstanceInfo::compute_hash("/different/path");
        assert_ne!(hash, hash3);
    }

    #[test]
    fn test_matches() {
        let instance = UnityInstanceInfo::new("MyProject", "/path/to/MyProject", 6400);

        // Match by full ID
        assert!(instance.matches(&instance.id));

        // Match by hash
        assert!(instance.matches(&instance.hash));

        // Match by name
        assert!(instance.matches("MyProject"));
        assert!(instance.matches("myproject")); // case-insensitive

        // No match
        assert!(!instance.matches("OtherProject"));
        assert!(!instance.matches("wronghash"));
    }

    #[test]
    fn test_parse_hash() {
        assert_eq!(UnityInstanceInfo::parse_hash("MyProject@abc123"), "abc123");
        assert_eq!(UnityInstanceInfo::parse_hash("abc123"), "abc123");
    }
}
