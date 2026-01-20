//! Type coercion utilities for handling loosely-typed parameters.
//!
//! LLMs often generate parameters as strings even when numbers or booleans
//! are expected. These utilities handle the conversion gracefully.

use serde_json::Value;

/// Coerce a value to a boolean.
///
/// Accepts:
/// - Boolean values directly
/// - Strings: "true", "false", "1", "0", "yes", "no", "on", "off"
/// - Numbers: 0 = false, non-zero = true
pub fn coerce_bool(value: Option<&Value>, default: Option<bool>) -> Option<bool> {
    match value {
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::String(s)) => match s.to_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            "" => default,
            _ => default,
        },
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                Some(i != 0)
            } else if let Some(f) = n.as_f64() {
                Some(f != 0.0)
            } else {
                default
            }
        }
        Some(Value::Null) | None => default,
        _ => default,
    }
}

/// Coerce a value to an integer.
///
/// Accepts:
/// - Integer numbers directly
/// - Float numbers (truncated)
/// - Strings containing numbers
pub fn coerce_int(value: Option<&Value>, default: Option<i64>) -> Option<i64> {
    match value {
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                Some(i)
            } else if let Some(f) = n.as_f64() {
                Some(f as i64)
            } else {
                default
            }
        }
        Some(Value::String(s)) => {
            if s.is_empty() {
                default
            } else {
                s.trim().parse().ok().or(default)
            }
        }
        Some(Value::Bool(b)) => Some(if *b { 1 } else { 0 }),
        Some(Value::Null) | None => default,
        _ => default,
    }
}

/// Coerce a value to an unsigned integer.
pub fn coerce_uint(value: Option<&Value>, default: Option<u64>) -> Option<u64> {
    coerce_int(value, default.map(|d| d as i64)).map(|i| i.max(0) as u64)
}

/// Coerce a value to a float.
///
/// Accepts:
/// - Numbers directly
/// - Strings containing numbers
pub fn coerce_float(value: Option<&Value>, default: Option<f64>) -> Option<f64> {
    match value {
        Some(Value::Number(n)) => n.as_f64().or(default),
        Some(Value::String(s)) => {
            if s.is_empty() {
                default
            } else {
                s.trim().parse().ok().or(default)
            }
        }
        Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        Some(Value::Null) | None => default,
        _ => default,
    }
}

/// Coerce a value to a string.
pub fn coerce_string(value: Option<&Value>, default: Option<&str>) -> Option<String> {
    match value {
        Some(Value::String(s)) => {
            if s.is_empty() {
                default.map(String::from)
            } else {
                Some(s.clone())
            }
        }
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        Some(Value::Null) | None => default.map(String::from),
        Some(v) => Some(v.to_string()),
    }
}

/// Parse a JSON payload from a value that might be a string.
///
/// Handles the case where a JSON object was passed as a string.
pub fn parse_json_payload(value: &Value) -> Value {
    if let Value::String(s) = value {
        // Try to parse as JSON
        if let Ok(parsed) = serde_json::from_str::<Value>(s) {
            return parsed;
        }
    }
    value.clone()
}

/// Normalize properties from various input formats.
///
/// Accepts:
/// - A JSON object directly
/// - A JSON string containing an object
/// - A key=value string
pub fn normalize_properties(value: Option<&Value>) -> (Option<serde_json::Map<String, Value>>, Option<String>) {
    let Some(value) = value else {
        return (None, None);
    };

    match value {
        Value::Object(map) => (Some(map.clone()), None),
        Value::String(s) => {
            // Try to parse as JSON
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(s) {
                return (Some(map), None);
            }
            // Otherwise return as error
            (None, Some(format!("Could not parse properties from string: {}", s)))
        }
        Value::Null => (None, None),
        _ => (None, Some(format!("Expected object for properties, got {:?}", value))),
    }
}

/// Extract a value from params with optional coercion.
pub struct ParamExtractor<'a> {
    params: &'a serde_json::Map<String, Value>,
}

impl<'a> ParamExtractor<'a> {
    pub fn new(params: &'a serde_json::Map<String, Value>) -> Self {
        Self { params }
    }

    pub fn get_bool(&self, key: &str, default: Option<bool>) -> Option<bool> {
        coerce_bool(self.params.get(key), default)
    }

    pub fn get_int(&self, key: &str, default: Option<i64>) -> Option<i64> {
        coerce_int(self.params.get(key), default)
    }

    pub fn get_uint(&self, key: &str, default: Option<u64>) -> Option<u64> {
        coerce_uint(self.params.get(key), default)
    }

    pub fn get_float(&self, key: &str, default: Option<f64>) -> Option<f64> {
        coerce_float(self.params.get(key), default)
    }

    pub fn get_string(&self, key: &str, default: Option<&str>) -> Option<String> {
        coerce_string(self.params.get(key), default)
    }

    pub fn get_required_string(&self, key: &str) -> Result<String, String> {
        self.get_string(key, None)
            .ok_or_else(|| format!("Missing required parameter: {}", key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_coerce_bool() {
        assert_eq!(coerce_bool(Some(&json!(true)), None), Some(true));
        assert_eq!(coerce_bool(Some(&json!(false)), None), Some(false));
        assert_eq!(coerce_bool(Some(&json!("true")), None), Some(true));
        assert_eq!(coerce_bool(Some(&json!("false")), None), Some(false));
        assert_eq!(coerce_bool(Some(&json!("1")), None), Some(true));
        assert_eq!(coerce_bool(Some(&json!("0")), None), Some(false));
        assert_eq!(coerce_bool(Some(&json!(1)), None), Some(true));
        assert_eq!(coerce_bool(Some(&json!(0)), None), Some(false));
        assert_eq!(coerce_bool(None, Some(true)), Some(true));
        assert_eq!(coerce_bool(None, None), None);
    }

    #[test]
    fn test_coerce_int() {
        assert_eq!(coerce_int(Some(&json!(42)), None), Some(42));
        assert_eq!(coerce_int(Some(&json!(3.14)), None), Some(3));
        assert_eq!(coerce_int(Some(&json!("42")), None), Some(42));
        assert_eq!(coerce_int(Some(&json!(" 42 ")), None), Some(42));
        assert_eq!(coerce_int(None, Some(10)), Some(10));
        assert_eq!(coerce_int(None, None), None);
    }

    #[test]
    fn test_coerce_float() {
        assert_eq!(coerce_float(Some(&json!(3.14)), None), Some(3.14));
        assert_eq!(coerce_float(Some(&json!(42)), None), Some(42.0));
        assert_eq!(coerce_float(Some(&json!("3.14")), None), Some(3.14));
        assert_eq!(coerce_float(None, Some(1.0)), Some(1.0));
    }

    #[test]
    fn test_parse_json_payload() {
        let obj = json!({"foo": "bar"});
        assert_eq!(parse_json_payload(&obj), obj);

        let str_obj = json!(r#"{"foo": "bar"}"#);
        assert_eq!(parse_json_payload(&str_obj), json!({"foo": "bar"}));

        let plain_str = json!("hello");
        assert_eq!(parse_json_payload(&plain_str), plain_str);
    }

    #[test]
    fn test_param_extractor() {
        let params = serde_json::from_str::<serde_json::Map<String, Value>>(
            r#"{"count": "42", "enabled": "true", "name": "test"}"#
        ).unwrap();

        let extractor = ParamExtractor::new(&params);

        assert_eq!(extractor.get_int("count", None), Some(42));
        assert_eq!(extractor.get_bool("enabled", None), Some(true));
        assert_eq!(extractor.get_string("name", None), Some("test".to_string()));
        assert_eq!(extractor.get_int("missing", Some(0)), Some(0));
    }
}
