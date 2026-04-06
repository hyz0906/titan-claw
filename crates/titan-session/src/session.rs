//! Session and Message types.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Unique identifier for a session.
pub type SessionId = String;

/// A single message in a conversation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    /// Role of the message sender.
    pub role: MessageRole,
    /// Message content.
    pub content: String,
    /// Timestamp (Unix epoch milliseconds).
    pub timestamp: u64,
    /// Optional metadata (e.g., model used, tokens, etc.).
    pub metadata: HashMap<String, String>,
}

impl Message {
    /// Create a new message.
    pub fn new(role: MessageRole, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            timestamp: current_timestamp(),
            metadata: HashMap::new(),
        }
    }

    /// Add metadata to the message.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Create a user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self::new(MessageRole::User, content)
    }

    /// Create an assistant message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(MessageRole::Assistant, content)
    }

    /// Create a system message.
    pub fn system(content: impl Into<String>) -> Self {
        Self::new(MessageRole::System, content)
    }
}

/// Role of a message sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
    System,
    Tool,
}

/// A session representing a conversation context.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// Unique session identifier.
    pub session_id: SessionId,
    /// Optional user identifier for multi-user scenarios.
    pub user_id: Option<String>,
    /// Message history.
    pub messages: Vec<Message>,
    /// Creation timestamp (Unix epoch milliseconds).
    pub created_at: u64,
    /// Last update timestamp (Unix epoch milliseconds).
    pub updated_at: u64,
    /// Session metadata (e.g., model config, agent settings).
    pub metadata: HashMap<String, String>,
}

impl Session {
    /// Create a new session with an optional user ID.
    pub fn new(user_id: Option<String>) -> Self {
        let now = current_timestamp();
        Self {
            session_id: uuid::Uuid::new_v4().to_string(),
            user_id,
            messages: Vec::new(),
            created_at: now,
            updated_at: now,
            metadata: HashMap::new(),
        }
    }

    /// Create a session for a specific user.
    pub fn for_user(user_id: impl Into<String>) -> Self {
        Self::new(Some(user_id.into()))
    }

    /// Create an anonymous session.
    pub fn anonymous() -> Self {
        Self::new(None)
    }

    /// Add a message to the session.
    pub fn add_message(&mut self, message: Message) {
        self.messages.push(message);
        self.updated_at = current_timestamp();
    }

    /// Get all messages in the session.
    pub fn get_messages(&self) -> &[Message] {
        &self.messages
    }

    /// Add metadata to the session.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Clear all messages in the session.
    pub fn clear_messages(&mut self) {
        self.messages.clear();
        self.updated_at = current_timestamp();
    }
}

/// Result type for session operations.
pub type SessionResult<T> = Result<T, SessionError>;

/// Session operation errors.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Session not found: {0}")]
    NotFound(String),
    
    #[error("Session storage error: {0}")]
    Storage(String),
    
    #[error("Invalid session operation: {0}")]
    InvalidOperation(String),
}

/// Get current timestamp in milliseconds.
fn current_timestamp() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_creation() {
        let session = Session::for_user("user123");
        assert_eq!(session.user_id, Some("user123".to_string()));
        assert!(session.messages.is_empty());
        assert!(!session.session_id.is_empty());
    }

    #[test]
    fn test_anonymous_session() {
        let session = Session::anonymous();
        assert!(session.user_id.is_none());
    }

    #[test]
    fn test_add_message() {
        let mut session = Session::anonymous();
        session.add_message(Message::user("Hello"));
        session.add_message(Message::assistant("Hi there!"));
        
        assert_eq!(session.messages.len(), 2);
        assert_eq!(session.messages[0].role, MessageRole::User);
        assert_eq!(session.messages[1].role, MessageRole::Assistant);
    }

    #[test]
    fn test_message_metadata() {
        let msg = Message::assistant("Response")
            .with_metadata("model", "gpt-4")
            .with_metadata("tokens", "150");
        
        assert_eq!(msg.metadata.get("model"), Some(&"gpt-4".to_string()));
        assert_eq!(msg.metadata.get("tokens"), Some(&"150".to_string()));
    }

    #[test]
    fn test_session_metadata() {
        let session = Session::anonymous()
            .with_metadata("model", "gpt-4")
            .with_metadata("temperature", "0.7");
        
        assert_eq!(session.metadata.get("model"), Some(&"gpt-4".to_string()));
    }

    #[test]
    fn test_clear_messages() {
        let mut session = Session::anonymous();
        session.add_message(Message::user("Test"));
        assert!(!session.messages.is_empty());
        
        session.clear_messages();
        assert!(session.messages.is_empty());
    }
}