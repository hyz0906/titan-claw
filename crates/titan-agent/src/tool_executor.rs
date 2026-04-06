//! Tool execution orchestration for Titan-Claw.
//!
//! Converts LLM ToolCall to ToolInput, executes via ToolRegistry,
//! and converts results back to Message format.

use titan_core::tool::{ToolInput, ToolOutput, ToolRegistry};
use titan_llm::{FunctionCall, Message, Role, ToolCall};
use tokio::task::JoinSet;
use std::sync::Arc;

/// Error type for tool execution
#[derive(Debug, thiserror::Error)]
pub enum ToolExecutorError {
    #[error("Tool not found: {0}")]
    ToolNotFound(String),
    #[error("Failed to parse arguments: {0}")]
    ParseError(#[from] serde_json::Error),
    #[error("Tool execution failed: {0}")]
    ExecutionFailed(String),
}

impl From<ToolExecutorError> for String {
    fn from(e: ToolExecutorError) -> Self {
        e.to_string()
    }
}

/// Tool executor that orchestrates tool calls from LLM responses.
pub struct ToolExecutor {
    registry: Arc<ToolRegistry>,
}

impl ToolExecutor {
    /// Create a new ToolExecutor with the given registry.
    pub fn new(registry: Arc<ToolRegistry>) -> Self {
        Self { registry }
    }

    /// Create from an owned registry (will be wrapped in Arc).
    pub fn from_registry(registry: ToolRegistry) -> Self {
        Self::new(Arc::new(registry))
    }

    /// Execute a single tool by name with arguments.
    pub async fn execute(&self, tool_name: &str, args: serde_json::Value) -> ToolOutput {
        // Try to get the tool from registry
        let tool = match self.registry.get(tool_name) {
            Some(t) => t,
            None => {
                return ToolOutput::err(format!("Tool not found: {}", tool_name));
            }
        };

        // Create input
        let input = ToolInput::new(args);

        // Execute and handle errors
        match tool.execute(&input).await {
            Ok(output) => output,
            Err(e) => ToolOutput::err(format!("Tool execution failed: {}", e)),
        }
    }

    /// Execute a batch of tool calls concurrently.
    pub async fn execute_batch(&self, tool_calls: Vec<ToolCall>) -> Vec<ToolOutput> {
        if tool_calls.is_empty() {
            return vec![];
        }

        let mut join_set = JoinSet::new();

        for call in tool_calls {
            let registry = Arc::clone(&self.registry);
            let tool_name = call.function.name.clone();
            let arguments = call.function.arguments.clone();

            join_set.spawn(async move {
                Self::execute_single(&registry, &tool_name, &arguments).await
            });
        }

        let mut outputs = Vec::with_capacity(join_set.len());
        while let Some(result) = join_set.join_next().await {
            match result {
                Ok(output) => outputs.push(output),
                Err(e) => outputs.push(ToolOutput::err(format!("Task join error: {}", e))),
            }
        }

        outputs
    }

    /// Internal: execute a single tool call (used in batch).
    async fn execute_single(
        registry: &Arc<ToolRegistry>,
        tool_name: &str,
        arguments: &str,
    ) -> ToolOutput {
        // Try to get the tool
        let tool = match registry.get(tool_name) {
            Some(t) => t,
            None => {
                return ToolOutput::err(format!("Tool not found: {}", tool_name));
            }
        };

        // Parse arguments
        let args: serde_json::Value = match serde_json::from_str(arguments) {
            Ok(v) => v,
            Err(e) => {
                return ToolOutput::err(format!("Failed to parse arguments: {}", e));
            }
        };

        // Create input
        let input = ToolInput::new(args);

        // Execute and handle errors
        match tool.execute(&input).await {
            Ok(output) => output,
            Err(e) => ToolOutput::err(format!("Tool execution failed: {}", e)),
        }
    }

    /// Convert a LLM ToolCall to a Message (tool role).
    pub fn output_to_message(
        &self,
        output: &ToolOutput,
        tool_call_id: &str,
        tool_name: &str,
    ) -> Message {
        output_to_message(output, tool_call_id, tool_name)
    }

    /// Convert a LLM ToolCall to ToolInput.
    pub fn tool_call_to_input(call: &ToolCall) -> Result<ToolInput, ToolExecutorError> {
        let args: serde_json::Value = serde_json::from_str(&call.function.arguments)?;
        Ok(ToolInput::new(args))
    }

    /// Check if a tool exists in the registry.
    pub fn has_tool(&self, name: &str) -> bool {
        self.registry.get(name).is_some()
    }

    /// List all available tools.
    pub fn list_tools(&self) -> Vec<&str> {
        self.registry.list()
    }
}

// =============================================================================
// Conversion Utilities
// =============================================================================

/// Convert ToolOutput to Message (tool role)
pub fn output_to_message(
    output: &ToolOutput,
    tool_call_id: impl Into<String>,
    tool_name: impl Into<String>,
) -> Message {
    let tool_call_id = tool_call_id.into();
    let tool_name = tool_name.into();

    let content = if output.success {
        serde_json::to_string(&output.result).unwrap_or_else(|_| "{}".to_string())
    } else {
        format!(
            "{{\"error\": {}, \"success\": false}}",
            serde_json::to_string(output.error.as_deref().unwrap_or("Unknown error"))
                .unwrap_or_else(|_| "\"Unknown error\"".to_string())
        )
    };

    Message::tool(content, tool_call_id).with_name(tool_name)
}

/// Convert a LLM ToolCall to ToolInput.
pub fn tool_call_to_input(call: &ToolCall) -> Result<ToolInput, ToolExecutorError> {
    let args: serde_json::Value = serde_json::from_str(&call.function.arguments)?;
    Ok(ToolInput::new(args))
}

/// Convert a batch of ToolCalls to ToolInputs
pub fn tool_calls_to_inputs(
    calls: &[ToolCall],
) -> Result<Vec<(String, ToolInput)>, ToolExecutorError> {
    calls
        .iter()
        .map(|call| {
            let input = tool_call_to_input(call)?;
            Ok((call.id.clone(), input))
        })
        .collect()
}

/// Execute a batch and convert outputs to messages
pub async fn execute_and_convert(
    executor: &ToolExecutor,
    tool_calls: Vec<ToolCall>,
) -> Vec<Message> {
    let outputs = executor.execute_batch(tool_calls.clone()).await;

    outputs
        .iter()
        .zip(tool_calls.iter())
        .map(|(output, call)| {
            output_to_message(output, &call.id, &call.function.name)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use titan_core::tool::{Tool, ToolMetadata};
    use std::sync::OnceLock;

    // Mock tool for testing that uses the configured name
    struct MockTool {
        should_fail: bool,
    }

    impl MockTool {
        fn new() -> Self {
            Self { should_fail: false }
        }

        fn failing() -> Self {
            Self { should_fail: true }
        }
    }

    #[async_trait]
    impl Tool for MockTool {
        fn metadata(&self) -> &ToolMetadata {
            static META: OnceLock<ToolMetadata> = OnceLock::new();
            META.get_or_init(|| ToolMetadata {
                name: "mock".to_string(),
                description: "Mock tool for testing".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {},
                    "required": []
                }),
            })
        }

        async fn execute(&self, _input: &ToolInput) -> titan_core::TitanResult<ToolOutput> {
            if self.should_fail {
                Err(titan_core::error::TitanError::tool("Mock failure"))
            } else {
                Ok(ToolOutput::ok(serde_json::json!({"status": "ok"})))
            }
        }
    }

    #[test]
    fn test_tool_executor_creation() {
        let registry = ToolRegistry::new();
        let executor = ToolExecutor::from_registry(registry);
        assert!(executor.list_tools().is_empty());
    }

    #[test]
    fn test_tool_executor_with_tools() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(MockTool::new()));

        let executor = ToolExecutor::from_registry(registry);
        assert!(executor.has_tool("mock"));
        assert!(!executor.has_tool("nonexistent"));
    }

    #[tokio::test]
    async fn test_execute_single_success() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(MockTool::new()));

        let executor = ToolExecutor::from_registry(registry);
        let output = executor.execute("mock", serde_json::json!({"msg": "hello"})).await;

        assert!(output.success);
        assert!(output.error.is_none());
    }

    #[tokio::test]
    async fn test_execute_single_not_found() {
        let registry = ToolRegistry::new();
        let executor = ToolExecutor::from_registry(registry);

        let output = executor.execute("nonexistent", serde_json::json!({})).await;

        assert!(!output.success);
        assert!(output.error.is_some());
        assert!(output.error.unwrap().contains("not found"));
    }

    #[tokio::test]
    async fn test_execute_single_failure() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(MockTool::failing()));

        let executor = ToolExecutor::from_registry(registry);
        let output = executor.execute("mock", serde_json::json!({})).await;

        assert!(!output.success);
        assert!(output.error.is_some());
    }

    #[tokio::test]
    async fn test_execute_batch() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(MockTool::new()));

        let executor = ToolExecutor::from_registry(registry);

        let tool_calls = vec![
            ToolCall {
                id: "call_1".into(),
                type_: "function".into(),
                function: FunctionCall {
                    name: "mock".into(),
                    arguments: "{}".into(),
                },
            },
            ToolCall {
                id: "call_2".into(),
                type_: "function".into(),
                function: FunctionCall {
                    name: "mock".into(),
                    arguments: "{}".into(),
                },
            },
        ];

        let outputs = executor.execute_batch(tool_calls).await;
        assert_eq!(outputs.len(), 2);
        assert!(outputs[0].success);
        assert!(outputs[1].success);
    }

    #[tokio::test]
    async fn test_execute_batch_with_errors() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(MockTool::new()));

        let executor = ToolExecutor::from_registry(registry);

        let tool_calls = vec![
            ToolCall {
                id: "call_1".into(),
                type_: "function".into(),
                function: FunctionCall {
                    name: "mock".into(),
                    arguments: "{}".into(),
                },
            },
            ToolCall {
                id: "call_2".into(),
                type_: "function".into(),
                function: FunctionCall {
                    name: "nonexistent".into(),
                    arguments: "{}".into(),
                },
            },
        ];

        let outputs = executor.execute_batch(tool_calls).await;
        assert_eq!(outputs.len(), 2);
        assert!(outputs[0].success);
        assert!(!outputs[1].success); // nonexistent
    }

    #[test]
    fn test_tool_call_to_input() {
        let call = ToolCall {
            id: "call_123".into(),
            type_: "function".into(),
            function: FunctionCall {
                name: "test".into(),
                arguments: r#"{"key": "value"}"#.into(),
            },
        };

        let input = ToolExecutor::tool_call_to_input(&call).unwrap();
        assert_eq!(input.params["key"], "value");
    }

    #[test]
    fn test_tool_call_to_input_parse_error() {
        let call = ToolCall {
            id: "call_123".into(),
            type_: "function".into(),
            function: FunctionCall {
                name: "test".into(),
                arguments: "invalid json".into(),
            },
        };

        let result = ToolExecutor::tool_call_to_input(&call);
        assert!(result.is_err());
    }

    #[test]
    fn test_output_to_message_success() {
        let output = ToolOutput::ok(serde_json::json!({"result": 42}));
        let msg = output_to_message(&output, "call_123", "my_tool");

        assert_eq!(msg.role, Role::Tool);
        assert_eq!(msg.tool_call_id.as_deref(), Some("call_123"));
        assert_eq!(msg.name.as_deref(), Some("my_tool"));
        assert!(msg.content.contains("result"));
    }

    #[test]
    fn test_output_to_message_error() {
        let output = ToolOutput::err("Something went wrong");
        let msg = output_to_message(&output, "call_123", "my_tool");

        assert_eq!(msg.role, Role::Tool);
        assert!(msg.content.contains("error"));
    }

    #[tokio::test]
    async fn test_empty_batch() {
        let registry = ToolRegistry::new();
        let executor = ToolExecutor::from_registry(registry);

        let outputs = executor.execute_batch(vec![]).await;
        assert!(outputs.is_empty());
    }
}
