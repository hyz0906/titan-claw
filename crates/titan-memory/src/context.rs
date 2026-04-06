//! Context manager for assembling short-term and long-term memory.

use crate::memory::{Memory, MemoryEntry, MemoryQuery};
use crate::token::estimate_tokens;

/// A message in the conversation history.
#[derive(Debug, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::new("user", content)
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new("assistant", content)
    }
}

/// Configuration for the context manager.
#[derive(Debug, Clone)]
pub struct ContextConfig {
    /// Maximum tokens for the context window.
    pub max_tokens: usize,
    /// Maximum tokens for short-term (conversation) memory.
    pub max_short_term_tokens: usize,
    /// Maximum tokens for long-term (retrieved) memory.
    pub max_long_term_tokens: usize,
    /// Number of memory results to retrieve.
    pub memory_retrieval_limit: usize,
}

impl Default for ContextConfig {
    fn default() -> Self {
        Self {
            max_tokens: 8000,
            max_short_term_tokens: 4000,
            max_long_term_tokens: 2000,
            memory_retrieval_limit: 10,
        }
    }
}

/// Context manager that assembles short-term and long-term memory.
pub struct ContextManager<M: Memory> {
    memory: M,
    config: ContextConfig,
    conversation: Vec<Message>,
}

impl<M: Memory> ContextManager<M> {
    pub fn new(memory: M, config: ContextConfig) -> Self {
        Self {
            memory,
            config,
            conversation: Vec::new(),
        }
    }

    /// Add a message to the conversation history.
    pub fn add_message(&mut self, message: Message) {
        self.conversation.push(message);
    }

    /// Clear the conversation history.
    pub fn clear_conversation(&mut self) {
        self.conversation.clear();
    }

    /// Get the conversation history.
    pub fn conversation(&self) -> &[Message] {
        &self.conversation
    }

    /// Build the context for the LLM.
    /// Returns (context_string, token_count).
    pub async fn build_context(&self, query: &str) -> crate::memory::MemoryResult<(String, usize)> {
        let mut context_parts = Vec::new();
        let mut total_tokens = 0;

        // 1. Add long-term memory (retrieved from memory store)
        let memory_query = MemoryQuery::new(query)
            .with_limit(self.config.memory_retrieval_limit);
        
        let memories = self.memory.search(&memory_query).await?;
        
        if !memories.is_empty() {
            let mut memory_text = String::from("[Long-term Memory]\n");
            for mem in &memories {
                memory_text.push_str(&format!("- {}\n", mem.content));
            }
            let tokens = estimate_tokens(&memory_text);
            if tokens <= self.config.max_long_term_tokens {
                context_parts.push(memory_text.clone());
                total_tokens += tokens;
            }
        }

        // 2. Add short-term memory (conversation history)
        if !self.conversation.is_empty() {
            let mut conv_text = String::from("\n[Conversation History]\n");
            for msg in &self.conversation {
                conv_text.push_str(&format!("{}: {}\n", msg.role, msg.content));
            }
            let tokens = estimate_tokens(&conv_text);
            if tokens <= self.config.max_short_term_tokens {
                context_parts.push(conv_text);
                total_tokens += tokens;
            }
        }

        // 3. Add the current query
        context_parts.push(format!("\n[Current Query]\n{}", query));
        total_tokens += estimate_tokens(query);

        let context = context_parts.join("\n");
        Ok((context, total_tokens))
    }

    /// Save a memory entry.
    pub async fn save_memory(&self, entry: MemoryEntry) -> crate::memory::MemoryResult<MemoryEntry> {
        self.memory.add(entry).await
    }

    /// Get the underlying memory store.
    pub fn memory(&self) -> &M {
        &self.memory
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::InMemoryStore;

    #[tokio::test]
    async fn test_context_manager_basic() {
        let store = InMemoryStore::new();
        let config = ContextConfig::default();
        let mut cm = ContextManager::new(store, config);

        cm.add_message(Message::user("Hello"));
        cm.add_message(Message::assistant("Hi there!"));

        let (context, tokens) = cm.build_context("How are you?").await.unwrap();
        assert!(context.contains("Hello"));
        assert!(tokens > 0);
    }

    #[tokio::test]
    async fn test_context_with_memory() {
        let store = InMemoryStore::new();
        store.add(MemoryEntry::new("User likes Rust programming")).await.unwrap();

        let config = ContextConfig::default();
        let cm = ContextManager::new(store, config);

        let (context, _) = cm.build_context("What programming language?").await.unwrap();
        assert!(context.contains("Long-term Memory"));
    }

    #[test]
    fn test_message_helpers() {
        let user = Message::user("Hello");
        assert_eq!(user.role, "user");
        
        let assistant = Message::assistant("Hi");
        assert_eq!(assistant.role, "assistant");
    }

    #[test]
    fn test_default_config() {
        let config = ContextConfig::default();
        assert_eq!(config.max_tokens, 8000);
        assert_eq!(config.max_short_term_tokens, 4000);
    }
}