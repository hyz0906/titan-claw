//! Agent Loop: The core execution loop for an AI agent.
//!
//! This module implements the main agent loop that:
//! 1. Builds context from history + memory + current task
//! 2. Calls the LLM
//! 3. Executes tool calls if present
//! 4. Returns the final response
//!
//! The loop handles:
//! - Multiple iterations for tool calls
//! - Maximum iteration limits
//! - Memory integration for context

use std::sync::Arc;

use titan_core::tool::{Tool, ToolInput, ToolRegistry};
use titan_llm::{CompletionOptions, LlmClient, Message, ToolCall};
use titan_memory::context::ContextConfig;
use titan_memory::memory::{Memory, MemoryEntry};
use titan_memory::ContextManager;

use crate::types::{AgentId, Response, Task};

/// Maximum number of iterations in the agent loop.
pub const DEFAULT_MAX_ITERATIONS: usize = 10;

/// The agent loop that processes tasks through an LLM with tool support.
pub struct AgentLoop<L, M>
where
    L: LlmClient,
    M: Memory,
{
    /// The LLM client.
    llm: Arc<L>,
    /// Tool registry for executing tool calls.
    tools: ToolRegistry,
    /// Memory store for context and persistence.
    memory: Arc<M>,
    /// Maximum number of iterations before timeout.
    max_iterations: usize,
    /// Agent ID for responses.
    agent_id: AgentId,
    /// Context manager for building LLM context.
    context_manager: ContextManager<Arc<M>>,
}

/// Configuration for the agent loop.
#[derive(Debug, Clone)]
pub struct AgentLoopConfig {
    /// Maximum iterations (default: 10).
    pub max_iterations: usize,
    /// Maximum context tokens.
    pub max_context_tokens: usize,
}

impl Default for AgentLoopConfig {
    fn default() -> Self {
        Self {
            max_iterations: DEFAULT_MAX_ITERATIONS,
            max_context_tokens: 8000,
        }
    }
}

/// Error type for agent loop operations.
#[derive(Debug, thiserror::Error)]
pub enum AgentLoopError {
    /// LLM error.
    #[error("LLM error: {0}")]
    Llm(#[from] titan_llm::LlmError),
    
    /// Memory error.
    #[error("Memory error: {0}")]
    Memory(String),
    
    /// Tool execution error.
    #[error("Tool error: {0}")]
    Tool(String),
    
    /// Maximum iterations exceeded.
    #[error("Maximum iterations ({0}) exceeded")]
    MaxIterationsExceeded(usize),
    
    /// No response from LLM.
    #[error("No response from LLM")]
    NoResponse,
}

/// Result type for agent loop operations.
pub type AgentLoopResult<T> = Result<T, AgentLoopError>;

impl<L, M> AgentLoop<L, M>
where
    L: LlmClient,
    M: Memory + 'static,
{
    /// Create a new agent loop.
    pub fn new(
        agent_id: impl Into<AgentId>,
        llm: Arc<L>,
        memory: Arc<M>,
    ) -> Self {
        let config = ContextConfig::default();
        let context_manager = ContextManager::new(memory.clone(), config);
        
        Self {
            llm,
            tools: ToolRegistry::new(),
            memory,
            max_iterations: DEFAULT_MAX_ITERATIONS,
            agent_id: agent_id.into(),
            context_manager,
        }
    }

    /// Create an agent loop with custom configuration.
    pub fn with_config(
        agent_id: impl Into<AgentId>,
        llm: Arc<L>,
        memory: Arc<M>,
        config: AgentLoopConfig,
    ) -> Self {
        let context_config = ContextConfig {
            max_tokens: config.max_context_tokens,
            ..Default::default()
        };
        let context_manager = ContextManager::new(memory.clone(), context_config);
        
        Self {
            llm,
            tools: ToolRegistry::new(),
            memory,
            max_iterations: config.max_iterations,
            agent_id: agent_id.into(),
            context_manager,
        }
    }

    /// Register a tool.
    pub fn register_tool(&mut self, tool: Box<dyn Tool>) {
        self.tools.register(tool);
    }

    /// Set the maximum iterations.
    pub fn with_max_iterations(mut self, max: usize) -> Self {
        self.max_iterations = max;
        self
    }

    /// Run the agent loop on a task.
    pub async fn run(&mut self, task: Task) -> AgentLoopResult<Response> {
        let task_id = task.id.clone();
        let mut messages = vec![Message::user(&task.content)];
        let mut tool_outputs = Vec::new();
        let mut iterations = 0;

        // Build initial context from memory
        let context = self.build_context(&task.content).await?;
        if !context.is_empty() {
            messages.insert(0, Message::system(&context));
        }

        loop {
            iterations += 1;
            
            if iterations > self.max_iterations {
                return Ok(Response::err(
                    task_id.clone(),
                    self.agent_id.clone(),
                    format!("Maximum iterations ({}) exceeded", self.max_iterations),
                ).with_metadata("iterations", iterations as u64)
                 .with_metadata("tool_outputs", tool_outputs.clone()));
            }

            // Build completion options
            let options = CompletionOptions::chat(messages.clone())
                .with_tools(self.build_tool_definitions());

            // Call LLM
            let response = self.llm.complete(options).await?;
            
            // Extract the choice
            let choice = response.choices.first()
                .ok_or(AgentLoopError::NoResponse)?;
            
            let assistant_message = &choice.message;

            // Check if we have tool calls
            if let Some(ref tool_calls) = choice.tool_calls {
                // Add the assistant message with tool calls to history
                messages.push(assistant_message.clone());

                // Execute each tool call
                for tool_call in tool_calls {
                    let result = self.execute_tool_call(tool_call).await?;
                    tool_outputs.push(result.clone());
                    
                    // Add tool result to messages
                    messages.push(Message::tool(
                        &serde_json::to_string(&result).unwrap_or_else(|_| result.to_string()),
                        &tool_call.id,
                    ).with_name(&tool_call.function.name));
                }

                // Continue the loop
                continue;
            }

            // No tool calls - we have a final response
            // Save conversation to memory
            self.save_to_memory(&task.content, &assistant_message.content).await?;

            return Ok(Response::ok(
                task_id.clone(),
                self.agent_id.clone(),
                assistant_message.content.clone(),
            )
            .with_metadata("iterations", iterations as u64)
            .with_metadata("tool_outputs", tool_outputs));
        }
    }

    /// Execute a tool call.
    async fn execute_tool_call(&self, tool_call: &ToolCall) -> AgentLoopResult<serde_json::Value> {
        let tool_name = &tool_call.function.name;
        
        // Get the tool from registry
        let tool = self.tools.get(tool_name)
            .ok_or_else(|| AgentLoopError::Tool(format!("Tool not found: {}", tool_name)))?;

        // Parse arguments
        let params: serde_json::Value = serde_json::from_str(&tool_call.function.arguments)
            .map_err(|e| AgentLoopError::Tool(format!("Invalid arguments: {}", e)))?;

        // Create input
        let input = ToolInput::new(params);

        // Execute tool
        let output = tool.execute(&input).await
            .map_err(|e| AgentLoopError::Tool(e.to_string()))?;

        if output.success {
            Ok(output.result)
        } else {
            Ok(serde_json::json!({
                "error": output.error.unwrap_or_else(|| "Unknown error".to_string()),
                "success": false
            }))
        }
    }

    /// Build context from memory.
    async fn build_context(&self, query: &str) -> AgentLoopResult<String> {
        let (context, _) = self.context_manager.build_context(query).await
            .map_err(|e| AgentLoopError::Memory(e.to_string()))?;
        Ok(context)
    }

    /// Build tool definitions for LLM.
    fn build_tool_definitions(&self) -> Vec<titan_llm::Tool> {
        self.tools.list().into_iter().map(|name| {
            // Get tool metadata
            if let Some(tool) = self.tools.get(name) {
                let meta = tool.metadata();
                titan_llm::Tool::function(titan_llm::FunctionDefinition {
                    name: meta.name.clone(),
                    description: meta.description.clone(),
                    parameters: meta.input_schema.clone(),
                })
            } else {
                titan_llm::Tool::simple(name, "No description")
            }
        }).collect()
    }

    /// Save conversation to memory.
    async fn save_to_memory(&self, user_input: &str, assistant_response: &str) -> AgentLoopResult<()> {
        // Save user input
        let user_entry = MemoryEntry::new(format!("User: {}", user_input))
            .with_metadata("role", "user")
            .with_importance(0.5);
        self.memory.add(user_entry).await
            .map_err(|e| AgentLoopError::Memory(e.to_string()))?;

        // Save assistant response
        let assistant_entry = MemoryEntry::new(format!("Assistant: {}", assistant_response))
            .with_metadata("role", "assistant")
            .with_importance(0.5);
        self.memory.add(assistant_entry).await
            .map_err(|e| AgentLoopError::Memory(e.to_string()))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use titan_llm::MockLlmClient;
    use titan_memory::InMemoryStore;
    use async_trait::async_trait;
    use titan_core::TitanResult;
    use titan_core::tool::{ToolMetadata, ToolInput, ToolOutput};
    use std::sync::OnceLock;

    // Shared mock tool for testing
    struct MockFunctionTool;

    static MOCK_FUNCTION_METADATA: OnceLock<ToolMetadata> = OnceLock::new();
    
    #[async_trait]
    impl Tool for MockFunctionTool {
        fn metadata(&self) -> &ToolMetadata {
            MOCK_FUNCTION_METADATA.get_or_init(|| ToolMetadata {
                name: "mock_function".to_string(),
                description: "Mock function for testing".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {},
                    "required": []
                }),
            })
        }

        async fn execute(&self, input: &ToolInput) -> TitanResult<ToolOutput> {
            Ok(ToolOutput::ok(serde_json::json!({
                "echoed": input.params
            })))
        }
    }

    fn create_test_agent() -> AgentLoop<MockLlmClient, InMemoryStore> {
        let llm = Arc::new(MockLlmClient::new());
        let memory = Arc::new(InMemoryStore::new());
        AgentLoop::new("test-agent", llm, memory)
    }

    #[tokio::test]
    async fn test_no_tool_call_direct_return() {
        let mut agent = create_test_agent();
        let task = Task::new("Hello, world!");
        
        let response = agent.run(task).await.unwrap();
        
        assert!(response.success);
        assert!(response.content.contains("Mock response"));
        assert!(response.tool_outputs.is_empty());
    }

    #[tokio::test]
    async fn test_single_tool_call_execution() {
        let llm = Arc::new(MockLlmClient::new().with_tool_calls());
        let memory = Arc::new(InMemoryStore::new());
        let mut agent = AgentLoop::new("test-agent", llm, memory);
        agent.register_tool(Box::new(MockFunctionTool));

        let task = Task::new("Use the mock_function tool");
        let response = agent.run(task).await.unwrap();

        assert!(response.success);
    }

    #[tokio::test]
    async fn test_max_iterations_reached() {
        let llm = Arc::new(MockLlmClient::new().with_tool_calls().with_tool_call_count(100));
        let memory = Arc::new(InMemoryStore::new());
        let mut agent = AgentLoop::new("test-agent", llm, memory)
            .with_max_iterations(2);
        
        agent.register_tool(Box::new(MockFunctionTool));

        let task = Task::new("Keep using tools");
        let response = agent.run(task).await.unwrap();

        assert!(!response.success);
        assert!(response.error.unwrap().contains("Maximum iterations"));
    }

    #[tokio::test]
    async fn test_custom_config() {
        let config = AgentLoopConfig {
            max_iterations: 5,
            max_context_tokens: 4000,
        };
        
        let llm = Arc::new(MockLlmClient::new());
        let memory = Arc::new(InMemoryStore::new());
        let agent = AgentLoop::with_config("test-agent", llm, memory, config);
        
        assert_eq!(agent.max_iterations, 5);
    }

    #[tokio::test]
    async fn test_memory_saved_on_response() {
        let llm = Arc::new(MockLlmClient::new().with_response("Final answer"));
        let memory = Arc::new(InMemoryStore::new());
        let mut agent = AgentLoop::new("test-agent", llm, memory.clone());

        let task = Task::new("Remember this");
        let _response = agent.run(task).await.unwrap();

        // Check that memory was saved
        let all_memories = memory.get_all(None).await.unwrap();
        assert!(all_memories.len() >= 2); // User + assistant messages
    }

    #[tokio::test]
    async fn test_tool_not_found() {
        // Create a mock that returns a tool call for a non-existent tool
        let llm = Arc::new(MockLlmClient::new().with_tool_calls().with_tool_call_count(1));
        let memory = Arc::new(InMemoryStore::new());
        let mut agent = AgentLoop::new("test-agent", llm, memory)
            .with_max_iterations(2);

        let task = Task::new("Use non-existent tool");
        let result = agent.run(task).await;
        
        // Tool not found returns an error
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("Tool not found"));
    }
}
