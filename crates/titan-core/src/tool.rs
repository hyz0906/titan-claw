//! Core Tool trait and related types.

use crate::error::TitanResult;
use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashMap;

/// Input for a tool invocation.
#[derive(Debug, Clone)]
pub struct ToolInput {
    pub params: Value,
    pub context: HashMap<String, String>,
}

impl ToolInput {
    pub fn new(params: Value) -> Self {
        Self { params, context: HashMap::new() }
    }

    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }
}

/// Output from a tool invocation.
#[derive(Debug, Clone)]
pub struct ToolOutput {
    pub result: Value,
    pub success: bool,
    pub error: Option<String>,
}

impl ToolOutput {
    pub fn ok(result: Value) -> Self {
        Self { result, success: true, error: None }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self { result: Value::Null, success: false, error: Some(msg.into()) }
    }
}

/// Metadata describing a tool's capabilities.
#[derive(Debug, Clone)]
pub struct ToolMetadata {
    pub description: String,
    pub input_schema: Value,
    pub name: String,
}

/// The core Tool trait.
#[async_trait]
pub trait Tool: Send + Sync {
    fn metadata(&self) -> &ToolMetadata;
    async fn execute(&self, input: &ToolInput) -> TitanResult<ToolOutput>;
    fn name(&self) -> &str { &self.metadata().name }
}

/// A simple in-memory tool registry.
pub struct ToolRegistry {
    tools: HashMap<String, Box<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self { Self { tools: HashMap::new() } }
    pub fn register(&mut self, tool: Box<dyn Tool>) {
        let name = tool.name().to_string();
        self.tools.insert(name, tool);
    }
    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(|t| t.as_ref())
    }
    pub fn list(&self) -> Vec<&str> {
        self.tools.keys().map(|s| s.as_str()).collect()
    }
    pub fn len(&self) -> usize { self.tools.len() }
    pub fn is_empty(&self) -> bool { self.tools.is_empty() }
}

impl Default for ToolRegistry {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EchoTool;

    fn echo_metadata() -> ToolMetadata {
        ToolMetadata {
            name: "echo".into(),
            description: "Echoes back the input".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": { "message": { "type": "string" } },
                "required": ["message"]
            }),
        }
    }

    #[async_trait]
    impl Tool for EchoTool {
        fn metadata(&self) -> &ToolMetadata {
            use std::sync::OnceLock;
            static META: OnceLock<ToolMetadata> = OnceLock::new();
            META.get_or_init(echo_metadata)
        }

        async fn execute(&self, input: &ToolInput) -> TitanResult<ToolOutput> {
            Ok(ToolOutput::ok(input.params.clone()))
        }
    }

    #[test]
    fn test_tool_output_ok() {
        let output = ToolOutput::ok(serde_json::json!({"result": 42}));
        assert!(output.success);
    }

    #[tokio::test]
    async fn test_echo_tool() {
        let tool = EchoTool;
        let input = ToolInput::new(serde_json::json!({"message": "hello"}));
        let output = tool.execute(&input).await.unwrap();
        assert!(output.success);
        assert_eq!(output.result["message"], "hello");
    }

    #[test]
    fn test_registry() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(EchoTool));
        assert_eq!(registry.len(), 1);
        assert!(registry.get("echo").is_some());
    }
}
