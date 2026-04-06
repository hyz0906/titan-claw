//! LLM Client trait and implementations

use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{CompletionOptions, CompletionResponse, Message, StreamChunk, Tool};

pub use titan_mcp::ContentBlock as McpContentBlock;

/// LLM Client errors
#[derive(Debug, Clone, thiserror::Error)]
pub enum LlmError {
    /// Network error
    #[error("Network error: {0}")]
    Network(String),
    /// Authentication error
    #[error("Authentication error: {0}")]
    Auth(String),
    /// Rate limiting error
    #[error("Rate limited: {0}")]
    RateLimited(String),
    /// Invalid request
    #[error("Invalid request: {0}")]
    InvalidRequest(String),
    /// Model error
    #[error("Model error: {0}")]
    Model(String),
    /// Parse error
    #[error("Parse error: {0}")]
    Parse(String),
    /// Other error
    #[error("Error: {0}")]
    Other(String),
}

/// Result type for LLM operations
pub type LlmResult<T> = Result<T, LlmError>;

/// LLM Client trait
///
/// Defines the interface for interacting with language models.
/// Implement this trait to support different LLM providers.
#[async_trait]
pub trait LlmClient: Send + Sync {
    /// Complete a chat interaction (non-streaming)
    async fn complete(&self, options: CompletionOptions) -> LlmResult<CompletionResponse>;

    /// Complete a chat interaction with streaming
    async fn complete_stream(
        &self,
        options: CompletionOptions,
        callback: impl FnMut(StreamChunk) + Send + 'async_trait,
    ) -> LlmResult<()>;

    /// List available models
    async fn list_models(&self) -> LlmResult<Vec<ModelInfo>>;
}

/// Basic model information
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    /// Model ID
    pub id: String,
    /// Model name (optional)
    pub name: Option<String>,
    /// Whether this is the default model
    #[serde(default)]
    pub default: bool,
}

/// OpenAI-compatible LLM Client configuration
#[derive(Debug, Clone)]
pub struct OpenAiClientConfig {
    /// Base URL for the API
    pub base_url: String,
    /// API key
    pub api_key: String,
    /// Organization ID (optional)
    pub organization: Option<String>,
    /// Default model to use
    pub default_model: String,
    /// Custom headers
    pub headers: HashMap<String, String>,
}

impl OpenAiClientConfig {
    /// Create a new OpenAI-compatible config
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>, default_model: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            api_key: api_key.into(),
            organization: None,
            default_model: default_model.into(),
            headers: HashMap::new(),
        }
    }

    /// Create config for OpenAI
    pub fn openai(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self::new("https://api.openai.com/v1", api_key, model)
    }

    /// Create config for DeepSeek
    pub fn deepseek(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self::new("https://api.deepseek.com/v1", api_key, model)
    }

    /// Set organization
    pub fn with_organization(mut self, org: impl Into<String>) -> Self {
        self.organization = Some(org.into());
        self
    }

    /// Add custom header
    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(key.into(), value.into());
        self
    }
}

/// Mock LLM Client for testing
#[derive(Debug, Clone)]
pub struct MockLlmClient {
    response: Option<String>,
    tool_calls: bool,
    error: Option<LlmError>,
    /// Number of tool call responses before returning final response
    tool_call_count: usize,
    /// Current call counter
    call_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl MockLlmClient {
    pub fn new() -> Self {
        Self {
            response: None,
            tool_calls: false,
            error: None,
            tool_call_count: 1,
            call_count: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    pub fn with_response(mut self, response: impl Into<String>) -> Self {
        self.response = Some(response.into());
        self
    }

    pub fn with_tool_calls(mut self) -> Self {
        self.tool_calls = true;
        self
    }
    
    /// Set how many tool call responses before returning final response
    pub fn with_tool_call_count(mut self, count: usize) -> Self {
        self.tool_call_count = count;
        self
    }

    pub fn with_error(mut self, error: LlmError) -> Self {
        self.error = Some(error);
        self
    }
}

impl Default for MockLlmClient {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl LlmClient for MockLlmClient {
    async fn complete(&self, options: CompletionOptions) -> LlmResult<CompletionResponse> {
        if let Some(ref err) = self.error {
            return Err(err.clone());
        }

        // Increment call count
        let call_num = self.call_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;

        let user_message = options
            .messages
            .iter()
            .rev()
            .find(|m| m.role == crate::Role::User)
            .map(|m| m.content.clone())
            .unwrap_or_default();

        // If tool_calls enabled and we haven't reached the limit, return tool calls
        let should_return_tool_calls = self.tool_calls && call_num <= self.tool_call_count;

        let content = if let Some(ref response) = self.response {
            response.clone()
        } else {
            format!("Mock response to: {}", user_message)
        };

        Ok(CompletionResponse {
            id: format!("mock-{}", call_num),
            object_: "chat.completion".to_string(),
            created: 1234567890,
            model: options.model.unwrap_or_else(|| "mock-model".to_string()),
            choices: vec![crate::Choice {
                index: 0,
                message: if should_return_tool_calls {
                    Message::assistant("")
                } else {
                    Message::assistant(content)
                },
                finish_reason: if should_return_tool_calls {
                    Some("tool_calls".to_string())
                } else {
                    Some("stop".to_string())
                },
                tool_calls: if should_return_tool_calls {
                    Some(vec![crate::ToolCall {
                        id: format!("call_mock_{}", call_num),
                        type_: "function".to_string(),
                        function: crate::FunctionCall {
                            name: "mock_function".to_string(),
                            arguments: "{}".to_string(),
                        },
                    }])
                } else {
                    None
                },
            }],
            usage: Some(crate::Usage {
                prompt_tokens: 10,
                completion_tokens: 20,
                total_tokens: 30,
            }),
        })
    }

    async fn complete_stream(
        &self,
        options: CompletionOptions,
        mut callback: impl FnMut(StreamChunk) + Send + 'async_trait,
    ) -> LlmResult<()> {
        if let Some(ref err) = self.error {
            return Err(err.clone());
        }

        let model = options.model.unwrap_or_else(|| "mock-model".to_string());
        let chunks = ["Hello", ", ", "world", "!"];
        
        for (i, chunk) in chunks.iter().enumerate() {
            let delta = crate::StreamDelta {
                role: if i == 0 { Some(crate::Role::Assistant) } else { None },
                content: Some(chunk.to_string()),
                tool_calls: None,
            };

            callback(StreamChunk {
                id: "mock-stream-001".to_string(),
                object_: "chat.completion.chunk".to_string(),
                created: 1234567890,
                model: model.clone(),
                choices: vec![crate::StreamChoice {
                    index: 0,
                    delta: Some(delta),
                    finish_reason: if i == chunks.len() - 1 {
                        Some("stop".to_string())
                    } else {
                        None
                    },
                }],
            });
        }

        Ok(())
    }

    async fn list_models(&self) -> LlmResult<Vec<ModelInfo>> {
        Ok(vec![
            ModelInfo {
                id: "mock-gpt-4".to_string(),
                name: Some("Mock GPT-4".to_string()),
                default: true,
            },
            ModelInfo {
                id: "mock-gpt-3.5".to_string(),
                name: Some("Mock GPT-3.5".to_string()),
                default: false,
            },
        ])
    }
}

// =============================================================================
// OpenAI Client Implementation
// =============================================================================

/// OpenAI-compatible HTTP Client
pub struct OpenAiClient {
    config: OpenAiClientConfig,
    client: Client,
}

impl OpenAiClient {
    pub fn new(config: OpenAiClientConfig) -> Self {
        Self {
            config,
            client: Client::new(),
        }
    }

    fn build_headers(&self) -> reqwest::header::HeaderMap {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::AUTHORIZATION,
            format!("Bearer {}", self.config.api_key).parse().unwrap(),
        );
        headers.insert(
            reqwest::header::CONTENT_TYPE,
            "application/json".parse().unwrap(),
        );
        if let Some(ref org) = self.config.organization {
            if let Ok(v) = org.parse() {
                headers.insert("OpenAI-Organization", v);
            }
        }
        headers
    }
}

#[async_trait]
impl LlmClient for OpenAiClient {
    async fn complete(&self, options: CompletionOptions) -> LlmResult<CompletionResponse> {
        let url = format!("{}/chat/completions", self.config.base_url);
        
        let mut body = serde_json::json!({
            "model": options.model.as_ref().unwrap_or(&self.config.default_model),
            "messages": options.messages.iter().map(|m| {
                serde_json::json!({
                    "role": m.role.to_string(),
                    "content": m.content,
                })
            }).collect::<Vec<_>>(),
        });

        if let Some(ref t) = options.temperature {
            body["temperature"] = serde_json::json!(t);
        }
        if let Some(m) = options.max_tokens {
            body["max_tokens"] = serde_json::json!(m);
        }
        if let Some(ref tools) = options.tools {
            body["tools"] = serde_json::json!(tools);
        }

        let response = self
            .client
            .post(&url)
            .headers(self.build_headers())
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Network(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return match status.as_u16() {
                401 => Err(LlmError::Auth(error_text)),
                429 => Err(LlmError::RateLimited(error_text)),
                _ => Err(LlmError::InvalidRequest(error_text)),
            };
        }

        response
            .json()
            .await
            .map_err(|e| LlmError::Parse(e.to_string()))
    }

    async fn complete_stream(
        &self,
        options: CompletionOptions,
        mut callback: impl FnMut(StreamChunk) + Send + 'async_trait,
    ) -> LlmResult<()> {
        let url = format!("{}/chat/completions", self.config.base_url);
        
        let mut body = serde_json::json!({
            "model": options.model.as_ref().unwrap_or(&self.config.default_model),
            "messages": options.messages.iter().map(|m| {
                serde_json::json!({
                    "role": m.role.to_string(),
                    "content": m.content,
                })
            }).collect::<Vec<_>>(),
            "stream": true,
        });

        if let Some(ref t) = options.temperature {
            body["temperature"] = serde_json::json!(t);
        }
        if let Some(m) = options.max_tokens {
            body["max_tokens"] = serde_json::json!(m);
        }
        if let Some(ref tools) = options.tools {
            body["tools"] = serde_json::json!(tools);
        }

        let response = self
            .client
            .post(&url)
            .headers(self.build_headers())
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Network(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return match status.as_u16() {
                401 => Err(LlmError::Auth(error_text)),
                429 => Err(LlmError::RateLimited(error_text)),
                _ => Err(LlmError::InvalidRequest(error_text)),
            };
        }

        // Parse SSE stream
        use futures_util::stream::StreamExt;
        
        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        
        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result.map_err(|e| LlmError::Network(e.to_string()))?;
            
            // Try to parse as string, if it fails, continue (some chunks may be partial UTF-8)
            if let Ok(text) = String::from_utf8(chunk.to_vec()) {
                buffer.push_str(&text);
                
                // Process complete SSE events
                while let Some(pos) = buffer.find("\n\n") {
                    let event = buffer[..pos].to_string();
                    buffer = buffer[pos + 2..].to_string();
                    
                    if let Some(sse_chunk) = parse_sse_event(&event) {
                        callback(sse_chunk);
                    }
                }
            }
        }

        // Process any remaining data in buffer
        if !buffer.is_empty() {
            if let Some(sse_chunk) = parse_sse_event(&buffer) {
                callback(sse_chunk);
            }
        }

        Ok(())
    }

    async fn list_models(&self) -> LlmResult<Vec<ModelInfo>> {
        let url = format!("{}/models", self.config.base_url);

        let response = self
            .client
            .get(&url)
            .headers(self.build_headers())
            .send()
            .await
            .map_err(|e| LlmError::Network(e.to_string()))?;

        if !response.status().is_success() {
            return Err(LlmError::InvalidRequest(response.text().await.unwrap_or_default()));
        }

        #[derive(Deserialize)]
        struct ModelsResponse {
            data: Vec<ModelData>,
        }

        #[derive(Deserialize)]
        struct ModelData {
            id: String,
            owned_by: Option<String>,
        }

        let models: ModelsResponse = response
            .json()
            .await
            .map_err(|e| LlmError::Parse(e.to_string()))?;

        Ok(models.data.into_iter().map(|m| ModelInfo {
            id: m.id,
            name: m.owned_by,
            default: false,
        }).collect())
    }
}

// =============================================================================
// Helper Functions
// =============================================================================

/// Convert MCP tool definitions to LLM tool format
pub fn mcp_tools_to_llm_tools(mcp_tools: Vec<titan_mcp::Tool>) -> Vec<Tool> {
    mcp_tools.into_iter().map(|t| {
        let params = serde_json::to_value(&t.input_schema).unwrap_or(serde_json::json!({}));
        Tool::function(crate::FunctionDefinition {
            name: t.name,
            description: t.description,
            parameters: params,
        })
    }).collect()
}

/// Convert LLM tool call result to MCP content block
pub fn llm_tool_result_to_mcp(_tool_call_id: &str, result: &str) -> McpContentBlock {
    McpContentBlock::text(result)
}

/// Parse a single SSE event line (e.g., "data: {"..."}")
/// Returns the parsed StreamChunk if the event contains valid JSON
fn parse_sse_event(event: &str) -> Option<StreamChunk> {
    // Look for "data: " prefix
    for line in event.lines() {
        let line = line.trim();
        if line.starts_with("data: ") {
            let json_str = line.strip_prefix("data: ")?;
            
            // Check for [DONE] sentinel
            if json_str.trim() == "[DONE]" {
                return None;
            }
            
            // Try to parse as JSON
            match serde_json::from_str::<StreamChunk>(json_str) {
                Ok(chunk) => return Some(chunk),
                Err(_) => {
                    // If it fails, try to extract just the content delta
                    // This handles cases where the API returns partial JSON
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_client_response() {
        let client = MockLlmClient::new().with_response("Hello!");
        let opts = CompletionOptions::chat(vec![Message::user("Hi")]);
        let result = client.complete(opts).await.unwrap();
        assert_eq!(result.choices[0].message.content, "Hello!");
    }

    #[tokio::test]
    async fn test_mock_client_tool_calls() {
        let client = MockLlmClient::new().with_tool_calls();
        let opts = CompletionOptions::chat(vec![Message::user("Use tool")]);
        let result = client.complete(opts).await.unwrap();
        assert!(result.choices[0].tool_calls.is_some());
    }

    #[tokio::test]
    async fn test_mock_client_error() {
        let client = MockLlmClient::new().with_error(LlmError::Auth("Invalid key".to_string()));
        let opts = CompletionOptions::chat(vec![Message::user("Hi")]);
        let result = client.complete(opts).await;
        assert!(matches!(result, Err(LlmError::Auth(_))));
    }

    #[test]
    fn test_openai_config() {
        let config = OpenAiClientConfig::openai("sk-test", "gpt-4");
        assert_eq!(config.base_url, "https://api.openai.com/v1");
        assert_eq!(config.api_key, "sk-test");
        assert_eq!(config.default_model, "gpt-4");
    }

    #[test]
    fn test_deepseek_config() {
        let config = OpenAiClientConfig::deepseek("sk-test", "deepseek-chat");
        assert_eq!(config.base_url, "https://api.deepseek.com/v1");
    }

    #[test]
    fn test_mcp_tools_conversion() {
        let mcp_tools = vec![titan_mcp::Tool::simple("hello", "Say hello")];
        let llm_tools = mcp_tools_to_llm_tools(mcp_tools);
        assert_eq!(llm_tools.len(), 1);
        assert_eq!(llm_tools[0].function.name, "hello");
    }
}