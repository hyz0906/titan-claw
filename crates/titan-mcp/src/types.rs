//! MCP (Model Context Protocol) protocol types
//!
//! Reference: https://modelcontextprotocol.io/

use serde::{Deserialize, Serialize};
use super::jsonrpc::{JsonRpcError, JsonRpcRequest, RequestId};

/// MCP Protocol version
pub const PROTOCOL_VERSION: &str = "2024-11-05";

/// JSON-RPC method names for MCP
pub mod method {
    // Initialization
    pub const INITIALIZE: &str = "initialize";
    pub const INITIALIZED: &str = "initialized";

    // Tools
    pub const TOOLS_LIST: &str = "tools/list";
    pub const TOOLS_CALL: &str = "tools/call";

    // Resources
    pub const RESOURCES_LIST: &str = "resources/list";
    pub const RESOURCES_READ: &str = "resources/read";
    pub const RESOURCES_SUBSCRIBE: &str = "resources/subscribe";
    pub const RESOURCES_UNSUBSCRIBE: &str = "resources/unsubscribe";

    // Prompts
    pub const PROMPTS_LIST: &str = "prompts/list";
    pub const PROMPTS_GET: &str = "prompts/get";

    // Logging
    pub const LOGGING_SET_LEVEL: &str = "logging/setLevel";

    // Ping
    pub const PING: &str = "ping";
}

// =============================================================================
// Initialize Request/Response
// =============================================================================

/// Initialize request parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeParams {
    /// Protocol version the client supports
    pub protocol_version: Option<String>,
    /// Client capabilities
    pub capabilities: ClientCapabilities,
    /// Client information
    pub client_info: ClientInfo,
}

/// Client capabilities
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientCapabilities {
    /// Support for tools
    #[serde(default)]
    pub tools: Option<ToolsCapability>,
    /// Support for resources
    #[serde(default)]
    pub resources: Option<ResourcesCapability>,
    /// Support for prompts
    #[serde(default)]
    pub prompts: Option<PromptsCapability>,
    /// Support for logging
    #[serde(default)]
    pub logging: Option<LoggingCapability>,
}

/// Tools capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsCapability {
    /// Whether the client supports tool calls
    #[serde(default)]
    pub list_changed: Option<bool>,
}

/// Resources capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesCapability {
    /// Whether the client supports resource subscriptions
    #[serde(default)]
    pub subscribe: Option<bool>,
    /// Whether the client supports resource list changed events
    #[serde(default)]
    pub list_changed: Option<bool>,
}

/// Prompts capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptsCapability {
    /// Whether the client supports prompt list changed events
    #[serde(default)]
    pub list_changed: Option<bool>,
}

/// Logging capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggingCapability {
    /// Whether the client supports logging
    #[serde(default)]
    pub llms: Option<bool>,
}

/// Client information
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientInfo {
    /// Name of the client
    pub name: String,
    /// Version of the client
    pub version: String,
}

/// Initialize result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    /// Protocol version the server supports
    pub protocol_version: String,
    /// Server capabilities
    pub capabilities: ServerCapabilities,
    /// Server information
    pub server_info: ServerInfo,
}

/// Server capabilities
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerCapabilities {
    /// Support for tools
    #[serde(default)]
    pub tools: Option<ToolsServerCapability>,
    /// Support for resources
    #[serde(default)]
    pub resources: Option<ResourcesServerCapability>,
    /// Support for prompts
    #[serde(default)]
    pub prompts: Option<PromptsServerCapability>,
    /// Support for logging
    #[serde(default)]
    pub logging: Option<LoggingServerCapability>,
}

/// Tools server capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsServerCapability {
    /// Whether the server supports tool list changed events
    #[serde(default)]
    pub list_changed: Option<bool>,
}

/// Resources server capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesServerCapability {
    /// Whether the server supports resource subscriptions
    #[serde(default)]
    pub subscribe: Option<bool>,
    /// Whether the server supports resource list changed events
    #[serde(default)]
    pub list_changed: Option<bool>,
}

/// Prompts server capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptsServerCapability {
    /// Whether the server supports prompt list changed events
    #[serde(default)]
    pub list_changed: Option<bool>,
}

/// Logging server capability
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggingServerCapability {
    /// Log levels the server supports
    #[serde(default)]
    pub log_levels: Option<Vec<String>>,
}

/// Server information
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    /// Name of the server
    pub name: String,
    /// Version of the server
    pub version: String,
}

// =============================================================================
// Tools
// =============================================================================

/// Tool definition (compatible with MCP tool schema)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// Unique identifier for the tool
    pub name: String,
    /// Human-readable description of the tool
    pub description: String,
    /// JSON schema for the input parameters
    pub input_schema: ToolInputSchema,
}

/// Tool input schema (JSON Schema)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInputSchema {
    /// Type of the input (always "object" for tools)
    #[serde(rename = "type")]
    pub type_: String,
    /// Required properties
    #[serde(default)]
    pub required: Vec<String>,
    /// Properties schema
    #[serde(default)]
    pub properties: std::collections::HashMap<String, PropertySchema>,
}

/// Property schema for tool input
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertySchema {
    /// Type of the property
    #[serde(rename = "type")]
    pub type_: String,
    /// Description of the property
    #[serde(default)]
    pub description: Option<String>,
    /// Enum values (optional)
    #[serde(default)]
    pub enum_: Option<Vec<serde_json::Value>>,
    /// Default value (optional)
    #[serde(default)]
    pub default: Option<serde_json::Value>,
}

impl Tool {
    /// Create a new tool
    pub fn new(name: impl Into<String>, description: impl Into<String>, input_schema: ToolInputSchema) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            input_schema,
        }
    }

    /// Create a simple tool with no required parameters
    pub fn simple(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(
            name,
            description,
            ToolInputSchema {
                type_: "object".to_string(),
                required: vec![],
                properties: std::collections::HashMap::new(),
            },
        )
    }
}

/// Tools list request parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsListParams {
    /// Cursor for pagination (optional)
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Tools list result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsListResult {
    /// List of tools
    pub tools: Vec<Tool>,
    /// Cursor for next page (optional)
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// Tool call request parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsCallParams {
    /// Name of the tool to call
    pub name: String,
    /// Arguments for the tool
    #[serde(default)]
    pub arguments: std::collections::HashMap<String, serde_json::Value>,
}

/// Tool call result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsCallResult {
    /// Content returned by the tool
    pub content: Vec<ContentBlock>,
    /// Whether the tool execution was successful
    #[serde(default = "default_true")]
    pub is_error: bool,
}

fn default_true() -> bool {
    true
}

/// Content block in a tool result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentBlock {
    /// Type of the content
    #[serde(rename = "type")]
    pub type_: String,
    /// Text content (for text type)
    #[serde(default)]
    pub text: Option<String>,
    /// Resource URI (for resource type)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<ResourceContent>,
}

/// Resource content
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceContent {
    /// URI of the resource
    pub uri: String,
    /// MIME type of the resource
    #[serde(default)]
    pub mime_type: Option<String>,
    /// Text content (for text resources)
    #[serde(default)]
    pub text: Option<String>,
    /// Base64-encoded blob content (for binary resources)
    #[serde(default)]
    pub blob: Option<String>,
}

impl ContentBlock {
    /// Create a text content block
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            type_: "text".to_string(),
            text: Some(text.into()),
            resource: None,
        }
    }

    /// Create a resource content block
    pub fn resource(uri: impl Into<String>, mime_type: Option<&str>) -> Self {
        Self {
            type_: "resource".to_string(),
            text: None,
            resource: Some(ResourceContent {
                uri: uri.into(),
                mime_type: mime_type.map(|s| s.to_string()),
                text: None,
                blob: None,
            }),
        }
    }
}

// =============================================================================
// Resources
// =============================================================================

/// Resource definition
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    /// URI of the resource
    pub uri: String,
    /// Human-readable name
    pub name: String,
    /// Description of the resource
    #[serde(default)]
    pub description: Option<String>,
    /// MIME type
    #[serde(default)]
    pub mime_type: Option<String>,
}

/// Resources list request parameters
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesListParams {
    /// Cursor for pagination
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Resources list result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesListResult {
    /// List of resources
    pub resources: Vec<Resource>,
    /// Cursor for next page
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// Resources read request parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesReadParams {
    /// URI of the resource to read
    pub uri: String,
}

/// Resources read result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesReadResult {
    /// Content items returned for the resource
    pub contents: Vec<ResourceContent>,
}

// =============================================================================
// MCP Messages
// =============================================================================

/// MCP Request wrapper
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "method", content = "params")]
pub enum McpRequest {
    /// Initialize the connection
    #[serde(rename = "initialize")]
    Initialize(InitializeParams),
    /// Notification that client is initialized
    #[serde(rename = "initialized")]
    Initialized(()),
    /// List available tools
    #[serde(rename = "tools/list")]
    ToolsList(ToolsListParams),
    /// Call a tool
    #[serde(rename = "tools/call")]
    ToolsCall(ToolsCallParams),
    /// List available resources
    #[serde(rename = "resources/list")]
    ResourcesList(()),
    /// Read a resource
    #[serde(rename = "resources/read")]
    ResourcesRead(()),
    /// List available prompts
    #[serde(rename = "prompts/list")]
    PromptsList(()),
    /// Get a prompt
    #[serde(rename = "prompts/get")]
    PromptsGet(()),
    /// Set logging level
    #[serde(rename = "logging/setLevel")]
    LoggingSetLevel(()),
    /// Ping
    #[serde(rename = "ping")]
    Ping(()),
}

impl McpRequest {
    /// Get the JSON-RPC method name
    pub fn method_name(&self) -> &'static str {
        match self {
            McpRequest::Initialize(_) => method::INITIALIZE,
            McpRequest::Initialized(_) => method::INITIALIZED,
            McpRequest::ToolsList(_) => method::TOOLS_LIST,
            McpRequest::ToolsCall(_) => method::TOOLS_CALL,
            McpRequest::ResourcesList(_) => method::RESOURCES_LIST,
            McpRequest::ResourcesRead(_) => method::RESOURCES_READ,
            McpRequest::PromptsList(_) => method::PROMPTS_LIST,
            McpRequest::PromptsGet(_) => method::PROMPTS_GET,
            McpRequest::LoggingSetLevel(_) => method::LOGGING_SET_LEVEL,
            McpRequest::Ping(_) => method::PING,
        }
    }

    /// Convert to JSON-RPC request
    pub fn to_jsonrpc(self, id: RequestId) -> JsonRpcRequest {
        JsonRpcRequest::with_params(self.method_name(), id, serde_json::to_value(self).unwrap())
    }
}

/// MCP Response wrapper (for successful responses)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum McpResponse {
    /// Initialize result
    Initialize(InitializeResult),
    /// Tools list result
    ToolsList(ToolsListResult),
    /// Tool call result
    ToolsCall(ToolsCallResult),
    /// Empty result (for notifications)
    Empty(serde_json::Value),
}

// =============================================================================
// Helper Functions
// =============================================================================

/// Parse a JSON-RPC request into an MCP request
pub fn parse_mcp_request(req: &JsonRpcRequest) -> Result<McpRequest, JsonRpcError> {
    // Parse the method and params
    let method = req.method.as_str();
    let params = &req.params;

    match method {
        method::INITIALIZE => {
            let params: InitializeParams = serde_json::from_value(params.clone())
                .map_err(|e| JsonRpcError::invalid_params(format!("Invalid initialize params: {}", e)))?;
            Ok(McpRequest::Initialize(params))
        }
        method::INITIALIZED => Ok(McpRequest::Initialized(())),
        method::TOOLS_LIST => {
            let params = if params.is_null() {
                ToolsListParams { cursor: None }
            } else {
                serde_json::from_value(params.clone())
                    .map_err(|e| JsonRpcError::invalid_params(format!("Invalid tools/list params: {}", e)))?
            };
            Ok(McpRequest::ToolsList(params))
        }
        method::TOOLS_CALL => {
            let params: ToolsCallParams = serde_json::from_value(params.clone())
                .map_err(|e| JsonRpcError::invalid_params(format!("Invalid tools/call params: {}", e)))?;
            Ok(McpRequest::ToolsCall(params))
        }
        method::PING => Ok(McpRequest::Ping(())),
        _ => Err(JsonRpcError::method_not_found(method)),
    }
}

/// Create a tools/list response from a list of tools
pub fn create_tools_list_response(tools: Vec<Tool>, cursor: Option<String>) -> serde_json::Value {
    serde_json::to_value(ToolsListResult {
        tools,
        next_cursor: cursor,
    })
    .unwrap()
}

/// Create a tools/call response from a result
pub fn create_tools_call_response(content: Vec<ContentBlock>, is_error: bool) -> serde_json::Value {
    serde_json::to_value(ToolsCallResult { content, is_error }).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_definition() {
        let tool = Tool::simple("hello", "A simple hello world tool");
        assert_eq!(tool.name, "hello");
        assert_eq!(tool.description, "A simple hello world tool");
        assert!(tool.input_schema.required.is_empty());
    }

    #[test]
    fn test_tool_with_params() {
        let mut properties = std::collections::HashMap::new();
        properties.insert(
            "name".to_string(),
            PropertySchema {
                type_: "string".to_string(),
                description: Some("Name to greet".to_string()),
                enum_: None,
                default: None,
            },
        );

        let tool = Tool::new(
            "greet",
            "Greet someone by name",
            ToolInputSchema {
                type_: "object".to_string(),
                required: vec!["name".to_string()],
                properties,
            },
        );

        assert_eq!(tool.input_schema.required, vec!["name"]);
    }

    #[test]
    fn test_content_block() {
        let text = ContentBlock::text("Hello, world!");
        assert_eq!(text.type_, "text");
        assert_eq!(text.text.as_deref(), Some("Hello, world!"));

        let resource = ContentBlock::resource("file:///test.txt", Some("text/plain"));
        assert_eq!(resource.type_, "resource");
        assert!(resource.resource.is_some());
    }

    #[test]
    fn test_initialize_params() {
        let params = InitializeParams {
            protocol_version: Some("2024-11-05".to_string()),
            capabilities: ClientCapabilities::default(),
            client_info: ClientInfo {
                name: "test-client".to_string(),
                version: "1.0.0".to_string(),
            },
        };

        let json = serde_json::to_string(&params).unwrap();
        assert!(json.contains("test-client"));
    }

    #[test]
    fn test_mcp_request_method_name() {
        let req = McpRequest::Initialize(InitializeParams {
            protocol_version: None,
            capabilities: ClientCapabilities::default(),
            client_info: ClientInfo {
                name: "test".to_string(),
                version: "1.0.0".to_string(),
            },
        });
        assert_eq!(req.method_name(), "initialize");
    }
}
