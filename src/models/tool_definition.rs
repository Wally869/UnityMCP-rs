//! Tool definition models for custom Unity tools.

use serde::{Deserialize, Serialize};

/// Parameter definition for a custom tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolParameterModel {
    pub name: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    #[serde(rename = "type", default = "default_param_type")]
    pub param_type: String,

    #[serde(default = "default_true")]
    pub required: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
}

fn default_param_type() -> String {
    "string".to_string()
}

fn default_true() -> bool {
    true
}

/// Definition of a custom tool registered by Unity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinitionModel {
    pub name: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    #[serde(default = "default_true")]
    pub structured_output: bool,

    #[serde(default)]
    pub requires_polling: bool,

    #[serde(default = "default_poll_action")]
    pub poll_action: String,

    #[serde(default)]
    pub parameters: Vec<ToolParameterModel>,
}

fn default_poll_action() -> String {
    "status".to_string()
}

impl ToolDefinitionModel {
    /// Create a new tool definition.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            structured_output: true,
            requires_polling: false,
            poll_action: "status".to_string(),
            parameters: Vec::new(),
        }
    }

    /// Set the description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Add a parameter.
    pub fn with_parameter(mut self, param: ToolParameterModel) -> Self {
        self.parameters.push(param);
        self
    }

    /// Set whether this tool requires polling.
    pub fn with_polling(mut self, requires: bool, action: impl Into<String>) -> Self {
        self.requires_polling = requires;
        self.poll_action = action.into();
        self
    }
}

impl ToolParameterModel {
    /// Create a new required string parameter.
    pub fn string(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            param_type: "string".to_string(),
            required: true,
            default_value: None,
        }
    }

    /// Create a new optional string parameter.
    pub fn optional_string(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            param_type: "string".to_string(),
            required: false,
            default_value: None,
        }
    }

    /// Create a new required integer parameter.
    pub fn integer(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            param_type: "integer".to_string(),
            required: true,
            default_value: None,
        }
    }

    /// Create a new required boolean parameter.
    pub fn boolean(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            param_type: "boolean".to_string(),
            required: true,
            default_value: None,
        }
    }

    /// Set the description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set a default value.
    pub fn with_default(mut self, default: impl Into<String>) -> Self {
        self.default_value = Some(default.into());
        self.required = false;
        self
    }
}
