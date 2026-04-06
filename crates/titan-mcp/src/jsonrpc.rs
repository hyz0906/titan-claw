//! JSON-RPC 2.0 protocol types
//!
//! Reference: https://www.jsonrpc.org/specification

use serde::{Deserialize, Serialize};

/// JSON-RPC 2.0 Request object
///
/// # Example
/// ```json
/// {
///   "jsonrpc": "2.0",
///   "id": 1,
///   "method": "tools/list",
///   "params": {}
/// }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcRequest {
    /// JSON-RPC version (must be "2.0")
    pub jsonrpc: String,
    /// Request identifier (null for notifications)
    pub id: RequestId,
    /// Method name to invoke
    pub method: String,
    /// Optional parameters for the method
    #[serde(default)]
    pub params: serde_json::Value,
}

/// JSON-RPC 2.0 Response object (success case)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcResponse {
    /// JSON-RPC version (must be "2.0")
    pub jsonrpc: String,
    /// Request identifier matching the request
    pub id: RequestId,
    /// Result value (absent for errors and notifications)
    #[serde(default)]
    pub result: Option<serde_json::Value>,
}

/// JSON-RPC 2.0 Response object (error case)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcErrorResponse {
    /// JSON-RPC version (must be "2.0")
    pub jsonrpc: String,
    /// Request identifier matching the request
    pub id: RequestId,
    /// Error object
    pub error: JsonRpcError,
}

/// JSON-RPC 2.0 Error object
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcError {
    /// Error code
    pub code: i32,
    /// Error message
    pub message: String,
    /// Optional additional data
    #[serde(default)]
    pub data: Option<serde_json::Value>,
}

/// Standard JSON-RPC 2.0 error codes
pub mod error_code {
    /// Invalid JSON was received
    pub const PARSE_ERROR: i32 = -32700;
    /// The request doesn't match the server's schema
    pub const INVALID_REQUEST: i32 = -32600;
    /// The method doesn't exist or is unavailable
    pub const METHOD_NOT_FOUND: i32 = -32601;
    /// Invalid method parameters
    pub const INVALID_PARAMS: i32 = -32602;
    /// Internal JSON-RPC error
    pub const INTERNAL_ERROR: i32 = -32603;

    /// Server-side error (range -32000 to -32099)
    pub const SERVER_ERROR: i32 = -32000;
}

/// JSON-RPC Request identifier
///
/// Can be a string, number, or null
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum RequestId {
    /// Numeric identifier
    Number(i64),
    /// String identifier
    String(String),
    /// Null (for notifications without id)
    Null,
}

impl Default for RequestId {
    fn default() -> Self {
        RequestId::Null
    }
}

impl From<i64> for RequestId {
    fn from(n: i64) -> Self {
        RequestId::Number(n)
    }
}

impl From<String> for RequestId {
    fn from(s: String) -> Self {
        RequestId::String(s)
    }
}

impl From<&str> for RequestId {
    fn from(s: &str) -> Self {
        RequestId::String(s.to_string())
    }
}

impl JsonRpcRequest {
    /// Create a new JSON-RPC 2.0 request
    pub fn new(method: impl Into<String>, id: RequestId) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            method: method.into(),
            params: serde_json::Value::Null,
        }
    }

    /// Create a new request with parameters
    pub fn with_params(method: impl Into<String>, id: RequestId, params: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            method: method.into(),
            params,
        }
    }

    /// Check if this is a notification (no id expected in response)
    pub fn is_notification(&self) -> bool {
        matches!(self.id, RequestId::Null)
    }
}

impl JsonRpcResponse {
    /// Create a successful response
    pub fn success(id: RequestId, result: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
        }
    }

    /// Create an error response
    pub fn error(id: RequestId, error: JsonRpcError) -> JsonRpcErrorResponse {
        JsonRpcErrorResponse {
            jsonrpc: "2.0".to_string(),
            id,
            error,
        }
    }

    /// Create an error response with standard error code
    pub fn error_with_code(id: RequestId, code: i32, message: impl Into<String>) -> JsonRpcErrorResponse {
        Self::error(
            id,
            JsonRpcError {
                code,
                message: message.into(),
                data: None,
            },
        )
    }
}

impl JsonRpcError {
    /// Create a new error
    pub fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    /// Create a new error with additional data
    pub fn with_data(code: i32, message: impl Into<String>, data: serde_json::Value) -> Self {
        Self {
            code,
            message: message.into(),
            data: Some(data),
        }
    }

    /// Helper for parse error
    pub fn parse_error(msg: impl Into<String>) -> Self {
        Self::new(error_code::PARSE_ERROR, msg)
    }

    /// Helper for invalid request error
    pub fn invalid_request(msg: impl Into<String>) -> Self {
        Self::new(error_code::INVALID_REQUEST, msg)
    }

    /// Helper for method not found error
    pub fn method_not_found(method: &str) -> Self {
        Self::new(
            error_code::METHOD_NOT_FOUND,
            format!("Method '{}' not found", method),
        )
    }

    /// Helper for invalid params error
    pub fn invalid_params(msg: impl Into<String>) -> Self {
        Self::new(error_code::INVALID_PARAMS, msg)
    }

    /// Helper for internal error
    pub fn internal_error(msg: impl Into<String>) -> Self {
        Self::new(error_code::INTERNAL_ERROR, msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_serialization() {
        let req = JsonRpcRequest::new("tools/list", RequestId::Number(1));
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains(r#""jsonrpc":"2.0""#));
        assert!(json.contains(r#""method":"tools/list""#));
        assert!(json.contains(r#""id":1"#));
    }

    #[test]
    fn test_request_deserialization() {
        let json = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let req: JsonRpcRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.jsonrpc, "2.0");
        assert_eq!(req.method, "tools/list");
        assert_eq!(req.id, RequestId::Number(1));
    }

    #[test]
    fn test_response_success() {
        let resp = JsonRpcResponse::success(RequestId::Number(1), serde_json::json!({"tools": []}));
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains(r#""jsonrpc":"2.0""#));
        assert!(json.contains(r#""result":{"tools":[]}"#));
    }

    #[test]
    fn test_response_error() {
        let resp = JsonRpcResponse::error(
            RequestId::Number(1),
            JsonRpcError::method_not_found("unknown"),
        );
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains(r#""error":{"code":-32601"#));
    }

    #[test]
    fn test_notification() {
        let req = JsonRpcRequest::new("initialized", RequestId::Null);
        assert!(req.is_notification());
    }

    #[test]
    fn test_error_helpers() {
        let err = JsonRpcError::method_not_found("test");
        assert_eq!(err.code, -32601);

        let err = JsonRpcError::parse_error("invalid json");
        assert_eq!(err.code, -32700);
    }
}
