//! MCP response types.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Standard response format for MCP operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpResponse {
    pub success: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,

    /// Optional hint for clients about how to handle the response.
    /// Supported values:
    ///   - "retry": Unity is temporarily reloading; call should be retried politely.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl McpResponse {
    /// Create a successful response.
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: Some(message.into()),
            error: None,
            data: None,
            hint: None,
        }
    }

    /// Create a successful response with data.
    pub fn success_with_data(message: impl Into<String>, data: Value) -> Self {
        Self {
            success: true,
            message: Some(message.into()),
            error: None,
            data: Some(data),
            hint: None,
        }
    }

    /// Create an error response.
    pub fn error(error: impl Into<String>) -> Self {
        Self {
            success: false,
            message: None,
            error: Some(error.into()),
            data: None,
            hint: None,
        }
    }

    /// Create an error response with retry hint.
    pub fn error_with_retry(error: impl Into<String>) -> Self {
        Self {
            success: false,
            message: None,
            error: Some(error.into()),
            data: None,
            hint: Some("retry".to_string()),
        }
    }

    /// Create a response with a retry hint and additional data.
    pub fn retry_with_data(error: impl Into<String>, data: Value) -> Self {
        Self {
            success: false,
            message: None,
            error: Some(error.into()),
            data: Some(data),
            hint: Some("retry".to_string()),
        }
    }

    /// Add a hint to the response.
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Add data to the response.
    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

impl Default for McpResponse {
    fn default() -> Self {
        Self {
            success: false,
            message: None,
            error: None,
            data: None,
            hint: None,
        }
    }
}

impl From<crate::Error> for McpResponse {
    fn from(err: crate::Error) -> Self {
        let hint = err.hint().map(String::from);
        Self {
            success: false,
            message: None,
            error: Some(err.to_string()),
            data: None,
            hint,
        }
    }
}

/// Normalize a Unity response to the standard MCP format.
///
/// Unity responses may come in various formats:
/// - `{status: "success", result: {...}}`
/// - `{success: true, data: {...}}`
/// - Raw data
pub fn normalize_unity_response(raw: Value) -> McpResponse {
    if let Some(obj) = raw.as_object() {
        // Check for Unity's {status, result} format
        if let Some(status) = obj.get("status") {
            let is_success = status == "success" || status == "ok";
            let result = obj.get("result").cloned();

            if is_success {
                return McpResponse {
                    success: true,
                    message: Some("Operation successful".to_string()),
                    error: None,
                    data: result,
                    hint: None,
                };
            } else {
                let error_msg = result
                    .as_ref()
                    .and_then(|r| r.get("error"))
                    .and_then(|e| e.as_str())
                    .or_else(|| obj.get("error").and_then(|e| e.as_str()))
                    .unwrap_or("Unknown error")
                    .to_string();

                let hint = obj
                    .get("hint")
                    .and_then(|h| h.as_str())
                    .map(String::from);

                return McpResponse {
                    success: false,
                    message: None,
                    error: Some(error_msg),
                    data: result,
                    hint,
                };
            }
        }

        // Check for {success, data/error} format
        if let Some(success) = obj.get("success") {
            let is_success = success.as_bool().unwrap_or(false);

            return McpResponse {
                success: is_success,
                message: obj.get("message").and_then(|m| m.as_str()).map(String::from),
                error: obj.get("error").and_then(|e| e.as_str()).map(String::from),
                data: obj.get("data").cloned(),
                hint: obj.get("hint").and_then(|h| h.as_str()).map(String::from),
            };
        }
    }

    // Treat raw data as successful response
    McpResponse {
        success: true,
        message: Some("Operation completed".to_string()),
        error: None,
        data: Some(raw),
        hint: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_normalize_unity_status_success() {
        let raw = json!({
            "status": "success",
            "result": {"foo": "bar"}
        });
        let response = normalize_unity_response(raw);
        assert!(response.success);
        assert_eq!(response.data, Some(json!({"foo": "bar"})));
    }

    #[test]
    fn test_normalize_unity_status_error() {
        let raw = json!({
            "status": "error",
            "result": {"error": "Something went wrong"}
        });
        let response = normalize_unity_response(raw);
        assert!(!response.success);
        assert_eq!(response.error, Some("Something went wrong".to_string()));
    }

    #[test]
    fn test_normalize_mcp_format() {
        let raw = json!({
            "success": true,
            "message": "Done",
            "data": {"value": 42}
        });
        let response = normalize_unity_response(raw);
        assert!(response.success);
        assert_eq!(response.message, Some("Done".to_string()));
        assert_eq!(response.data, Some(json!({"value": 42})));
    }
}
