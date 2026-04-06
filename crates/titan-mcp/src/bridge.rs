//! MCP ↔ Agent Bridge: Adapt MCP tools as Titan Tool trait implementations.
//!
//! This module provides:
//! - `McpToolInfo`: Describes an MCP tool
//! - `McpClient` trait: Minimal interface for MCP server interaction
//! - `McpToolAdapter`: Wraps an MCP tool as a `titan_core::tool::Tool`
//! - `McpToolBridge`: Discovers and registers all MCP tools into a `ToolRegistry`
//! - `MockMcpClient`: Test double for the McpClient trait

use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use titan_core::error::{TitanError, TitanResult};
use titan_core::tool::{Tool, ToolInput, ToolMetadata, ToolOutput, ToolRegistry};

// =============================================================================
// McpToolInfo
// =============================================================================

/// Information about a tool provided by an MCP server.
#[derive(Debug, Clone)]
pub struct McpToolInfo {
    /// Tool name.
    pub name: String,
    /// Tool description.
    pub description: String,
    /// JSON Schema for tool input parameters.
    pub input_schema: Value,
}

// =============================================================================
// McpClient trait
// =============================================================================

/// Minimal trait for interacting with an MCP server.
#[async_trait]
pub trait McpClient: Send + Sync {
    /// List all available tools from the MCP server.
    async fn list_tools(&self) -> TitanResult<Vec<McpToolInfo>>;
    /// Call a tool on the MCP server.
    async fn call_tool(&self, name: &str, arguments: Value) -> TitanResult<ToolOutput>;
}

// =============================================================================
// McpToolAdapter
// =============================================================================

/// Adapts a single MCP tool to implement the `Tool` trait.
pub struct McpToolAdapter<C: McpClient> {
    metadata: ToolMetadata,
    client: Arc<C>,
}

impl<C: McpClient + 'static> McpToolAdapter<C> {
    /// Create a new adapter wrapping an MCP tool.
    pub fn new(client: Arc<C>, info: McpToolInfo) -> Self {
        Self {
            metadata: ToolMetadata {
                name: info.name,
                description: info.description,
                input_schema: info.input_schema,
            },
            client,
        }
    }
}

#[async_trait]
impl<C: McpClient + 'static> Tool for McpToolAdapter<C> {
    fn metadata(&self) -> &ToolMetadata {
        &self.metadata
    }

    async fn execute(&self, input: &ToolInput) -> TitanResult<ToolOutput> {
        self.client.call_tool(&self.metadata.name, input.params.clone()).await
    }
}

// =============================================================================
// McpToolBridge
// =============================================================================

/// Discovers MCP tools and registers them into a `ToolRegistry`.
pub struct McpToolBridge<C: McpClient> {
    client: Arc<C>,
    tools: Vec<McpToolInfo>,
}

impl<C: McpClient + 'static> McpToolBridge<C> {
    /// Create a new bridge and discover available tools.
    pub async fn new(client: Arc<C>) -> TitanResult<Self> {
        let tools = client.list_tools().await?;
        Ok(Self { client, tools })
    }

    /// Get the list of discovered tools.
    pub fn tools(&self) -> &[McpToolInfo] {
        &self.tools
    }

    /// Create adapters and register all MCP tools into a `ToolRegistry`.
    pub fn register_to(&self, registry: &mut ToolRegistry) {
        for info in &self.tools {
            let adapter = McpToolAdapter::new(self.client.clone(), info.clone());
            registry.register(Box::new(adapter));
        }
    }
}

// =============================================================================
// MockMcpClient
// =============================================================================

/// Mock MCP client for testing.
pub struct MockMcpClient {
    tools: Vec<McpToolInfo>,
    responses: HashMap<String, ToolOutput>,
}

impl MockMcpClient {
    /// Create a new mock client with the given tools and responses.
    pub fn new(
        tools: Vec<McpToolInfo>,
        responses: HashMap<String, ToolOutput>,
    ) -> Self {
        Self { tools, responses }
    }
}

#[async_trait]
impl McpClient for MockMcpClient {
    async fn list_tools(&self) -> TitanResult<Vec<McpToolInfo>> {
        Ok(self.tools.clone())
    }

    async fn call_tool(&self, name: &str, arguments: Value) -> TitanResult<ToolOutput> {
        self.responses
            .get(name)
            .cloned()
            .ok_or_else(|| TitanError::tool(format!("MCP tool not found: {}", name)))
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tools() -> Vec<McpToolInfo> {
        vec![
            McpToolInfo {
                name: "calculator".to_string(),
                description: "Calculate math expressions".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": { "expr": { "type": "string" } },
                    "required": ["expr"]
                }),
            },
            McpToolInfo {
                name: "weather".to_string(),
                description: "Get weather for a location".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": { "city": { "type": "string" } },
                    "required": ["city"]
                }),
            },
        ]
    }

    fn sample_responses() -> HashMap<String, ToolOutput> {
        let mut m = HashMap::new();
        m.insert("calculator".to_string(), ToolOutput::ok(serde_json::json!({"result": 42})));
        m.insert("weather".to_string(), ToolOutput::ok(serde_json::json!({"temp": "25C"})));
        m
    }

    #[tokio::test]
    async fn test_mock_client_list_tools() {
        let mock = MockMcpClient::new(sample_tools(), sample_responses());
        let tools = mock.list_tools().await.unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].name, "calculator");
    }

    #[tokio::test]
    async fn test_mock_client_call_tool() {
        let mock = MockMcpClient::new(sample_tools(), sample_responses());
        let output = mock.call_tool("calculator", serde_json::json!({"expr": "6*7"})).await.unwrap();
        assert!(output.success);
        assert_eq!(output.result["result"], 42);
    }

    #[tokio::test]
    async fn test_mock_client_call_unknown_tool() {
        let mock = MockMcpClient::new(sample_tools(), sample_responses());
        let result = mock.call_tool("nonexistent", serde_json::json!({})).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_bridge_discovers_tools() {
        let mock = Arc::new(MockMcpClient::new(sample_tools(), sample_responses()));
        let bridge = McpToolBridge::new(mock).await.unwrap();
        assert_eq!(bridge.tools().len(), 2);
    }

    #[tokio::test]
    async fn test_bridge_registers_to_registry() {
        let mock = Arc::new(MockMcpClient::new(sample_tools(), sample_responses()));
        let bridge = McpToolBridge::new(mock).await.unwrap();

        let mut registry = ToolRegistry::new();
        bridge.register_to(&mut registry);

        assert_eq!(registry.len(), 2);
        assert!(registry.get("calculator").is_some());
        assert!(registry.get("weather").is_some());
    }

    #[tokio::test]
    async fn test_adapter_execute() {
        let mock = Arc::new(MockMcpClient::new(sample_tools(), sample_responses()));
        let info = McpToolInfo {
            name: "calculator".to_string(),
            description: "Calculate".to_string(),
            input_schema: serde_json::json!({"type": "object"}),
        };
        let adapter = McpToolAdapter::new(mock, info);

        let input = ToolInput::new(serde_json::json!({"expr": "6*7"}));
        let output = adapter.execute(&input).await.unwrap();
        assert!(output.success);
        assert_eq!(adapter.name(), "calculator");
    }

    #[tokio::test]
    async fn test_empty_mcp_server() {
        let mock = Arc::new(MockMcpClient::new(vec![], HashMap::new()));
        let bridge = McpToolBridge::new(mock).await.unwrap();
        assert!(bridge.tools().is_empty());

        let mut registry = ToolRegistry::new();
        bridge.register_to(&mut registry);
        assert!(registry.is_empty());
    }
}
