//! LLM message types and utilities
//!
//! Supports OpenAI-compatible message format

use serde::{Deserialize, Serialize};

/// Role in a conversation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// System message (instructions)
    System,
    /// User message (human input)
    User,
    /// Assistant message (AI response)
    Assistant,
    /// Tool message (function result)
    Tool,
    /// Developer message (similar to system, for developer instructions)
    Developer,
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Role::System => write!(f, "system"),
            Role::User => write!(f, "user"),
            Role::Assistant => write!(f, "assistant"),
            Role::Tool => write!(f, "tool"),
            Role::Developer => write!(f, "developer"),
        }
    }
}

/// A message in the conversation
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// Role of the message sender
    pub role: Role,
    /// Content of the message
    pub content: String,
    /// Optional name for tool messages
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Optional tool call ID for tool messages
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl Message {
    /// Create a new message
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            name: None,
            tool_call_id: None,
        }
    }

    /// Create a system message
    pub fn system(content: impl Into<String>) -> Self {
        Self::new(Role::System, content)
    }

    /// Create a user message
    pub fn user(content: impl Into<String>) -> Self {
        Self::new(Role::User, content)
    }

    /// Create an assistant message
    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(Role::Assistant, content)
    }

    /// Create a tool message
    pub fn tool(content: impl Into<String>, tool_call_id: impl Into<String>) -> Self {
        Self {
            role: Role::Tool,
            content: content.into(),
            name: None,
            tool_call_id: Some(tool_call_id.into()),
        }
    }

    /// Create a developer message
    pub fn developer(content: impl Into<String>) -> Self {
        Self::new(Role::Developer, content)
    }

    /// Set the name for a tool message
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Tool call request from the model
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCall {
    /// ID of the tool call
    pub id: String,
    /// Type of tool call (currently only "function")
    #[serde(rename = "type")]
    pub type_: String,
    /// The function to call
    pub function: FunctionCall,
}

/// Function call details
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FunctionCall {
    /// Name of the function
    pub name: String,
    /// Arguments as a JSON string
    pub arguments: String,
}

/// Function definition for tools
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FunctionDefinition {
    /// Name of the function
    pub name: String,
    /// Description of what the function does
    pub description: String,
    /// JSON schema for the parameters
    #[serde(default)]
    pub parameters: serde_json::Value,
}

/// Tool definition (compatible with OpenAI function calling)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// Type of tool (currently only "function")
    #[serde(rename = "type")]
    pub type_: String,
    /// Function definition
    pub function: FunctionDefinition,
}

impl Tool {
    /// Create a new tool from a function definition
    pub fn function(function: FunctionDefinition) -> Self {
        Self {
            type_: "function".to_string(),
            function,
        }
    }

    /// Create a simple tool with no parameters
    pub fn simple(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::function(FunctionDefinition {
            name: name.into(),
            description: description.into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
        })
    }
}

/// Tool choice (which tool to use)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolChoice {
    /// Type (currently only "function")
    #[serde(rename = "type")]
    pub type_: String,
    /// Name of the function to call (if specific) or "auto"
    pub function: Option<String>,
}

impl ToolChoice {
    /// Let the model decide which tool to use
    pub fn auto() -> Self {
        Self {
            type_: "function".to_string(),
            function: None,
        }
    }

    /// Force no tool to be called
    pub fn none() -> Self {
        Self {
            type_: "function".to_string(),
            function: Some("none".to_string()),
        }
    }

    /// Force a specific tool to be called
    pub fn function(name: impl Into<String>) -> Self {
        Self {
            type_: "function".to_string(),
            function: Some(name.into()),
        }
    }
}

/// Completion request options
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionOptions {
    /// Model to use
    #[serde(default)]
    pub model: Option<String>,
    /// Messages to send
    pub messages: Vec<Message>,
    /// Maximum tokens to generate
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// Temperature (0.0 to 2.0)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    /// Top p (nucleus sampling)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    /// Stop sequences
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Vec<String>>,
    /// Tools to use
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Tool>>,
    /// Tool choice
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,
    /// Whether to enable streaming
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
}

impl CompletionOptions {
    /// Create a new completion request
    pub fn new(messages: Vec<Message>) -> Self {
        Self {
            model: None,
            messages,
            max_tokens: None,
            temperature: None,
            top_p: None,
            stop: None,
            tools: None,
            tool_choice: None,
            stream: None,
        }
    }

    /// Create a simple chat request
    pub fn chat(messages: Vec<Message>) -> Self {
        Self::new(messages)
    }

    /// Set the model
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Set max tokens
    pub fn with_max_tokens(mut self, max_tokens: u32) -> Self {
        self.max_tokens = Some(max_tokens);
        self
    }

    /// Set temperature
    pub fn with_temperature(mut self, temperature: f32) -> Self {
        self.temperature = Some(temperature);
        self
    }

    /// Set tools
    pub fn with_tools(mut self, tools: Vec<Tool>) -> Self {
        self.tools = Some(tools);
        self
    }

    /// Enable streaming
    pub fn with_stream(mut self) -> Self {
        self.stream = Some(true);
        self
    }
}

/// Completion response
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionResponse {
    /// ID of the completion
    pub id: String,
    /// Type of response (e.g., "chat.completion")
    #[serde(rename = "object")]
    pub object_: String,
    /// Timestamp (Unix)
    pub created: u64,
    /// Model used
    pub model: String,
    /// Choices (usually just one)
    pub choices: Vec<Choice>,
    /// Usage statistics
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
}

/// A choice in the completion response
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// Index of the choice
    pub index: u32,
    /// Message from the assistant
    pub message: Message,
    /// Finish reason (e.g., "stop", "length", "tool_calls")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    /// Tool calls (if any)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
}

/// Usage statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Prompt tokens
    pub prompt_tokens: u32,
    /// Completion tokens
    pub completion_tokens: u32,
    /// Total tokens
    pub total_tokens: u32,
}

/// Streaming chunk for responses
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamChunk {
    /// ID of the completion
    pub id: String,
    /// Type of chunk
    #[serde(rename = "object")]
    pub object_: String,
    /// Timestamp (Unix)
    pub created: u64,
    /// Model used
    pub model: String,
    /// Chunks
    pub choices: Vec<StreamChoice>,
}

/// A streaming choice
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamChoice {
    /// Index
    pub index: u32,
    /// Delta content
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<StreamDelta>,
    /// Finish reason
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
}

/// Delta content in streaming
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamDelta {
    /// Role (for first chunk)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// Content
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Tool calls
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
}

// =============================================================================
// Message Format Conversion
// =============================================================================

/// Convert messages to a format suitable for MCP tool calls
pub fn messages_to_mcp_content(messages: &[Message]) -> Vec<titan_mcp::ContentBlock> {
    messages
        .iter()
        .map(|msg| {
            titan_mcp::ContentBlock::text(&msg.content)
        })
        .collect()
}

/// Convert MCP tool result to assistant message
pub fn tool_result_to_message(
    tool_call_id: &str,
    tool_name: &str,
    result: &str,
) -> Message {
    Message::tool(result, tool_call_id).with_name(tool_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_creation() {
        let msg = Message::user("Hello");
        assert_eq!(msg.role, Role::User);
        assert_eq!(msg.content, "Hello");
    }

    #[test]
    fn test_message_helpers() {
        let system = Message::system("You are helpful");
        assert_eq!(system.role, Role::System);

        let user = Message::user("Hi");
        assert_eq!(user.role, Role::User);

        let assistant = Message::assistant("Hi there!");
        assert_eq!(assistant.role, Role::Assistant);

        let tool = Message::tool("result", "call_123");
        assert_eq!(tool.role, Role::Tool);
        assert_eq!(tool.tool_call_id.as_deref(), Some("call_123"));
    }

    #[test]
    fn test_tool_definition() {
        let tool = Tool::simple("hello", "Say hello");
        assert_eq!(tool.type_, "function");
        assert_eq!(tool.function.name, "hello");
    }

    #[test]
    fn test_tool_choice() {
        let auto = ToolChoice::auto();
        assert!(auto.function.is_none());

        let none = ToolChoice::none();
        assert_eq!(none.function.as_deref(), Some("none"));

        let specific = ToolChoice::function("my_tool");
        assert_eq!(specific.function.as_deref(), Some("my_tool"));
    }

    #[test]
    fn test_completion_options() {
        let opts = CompletionOptions::chat(vec![Message::user("Hi")])
            .with_model("gpt-4")
            .with_temperature(0.7);

        assert_eq!(opts.model.as_deref(), Some("gpt-4"));
        assert_eq!(opts.temperature, Some(0.7));
        assert_eq!(opts.messages.len(), 1);
    }

    #[test]
    fn test_message_serialization() {
        let msg = Message::user("Hello, world!");
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("\"role\":\"user\""));
        assert!(json.contains("\"content\":\"Hello, world!\""));
    }
}
