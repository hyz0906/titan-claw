//! Memory entry types and the Memory trait.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Unique identifier for a memory entry.
pub type MemoryId = String;

/// A single memory entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    /// Unique ID.
    pub id: MemoryId,
    /// The memory content (text).
    pub content: String,
    /// Metadata (e.g., user_id, session_id, timestamp).
    pub metadata: HashMap<String, String>,
    /// Importance score (0.0 - 1.0), used for retrieval ranking.
    pub importance: f32,
}

impl MemoryEntry {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.into(),
            metadata: HashMap::new(),
            importance: 0.5,
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    pub fn with_importance(mut self, importance: f32) -> Self {
        self.importance = importance.clamp(0.0, 1.0);
        self
    }
}

/// Query for searching memories.
#[derive(Debug, Clone, Default)]
pub struct MemoryQuery {
    /// Search query text.
    pub query: String,
    /// Maximum results to return.
    pub limit: usize,
    /// Filter by metadata key-value.
    pub filter: Option<HashMap<String, String>>,
    /// Minimum similarity threshold (0.0 - 1.0).
    pub min_similarity: Option<f32>,
}

impl MemoryQuery {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            limit: 10,
            filter: None,
            min_similarity: None,
        }
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
}

/// Result type for memory operations.
pub type MemoryResult<T> = Result<T, MemoryError>;

/// Memory operation errors.
#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("Memory not found: {0}")]
    NotFound(String),
    #[error("Storage error: {0}")]
    Storage(String),
    #[error("Invalid query: {0}")]
    InvalidQuery(String),
}

/// The Memory trait for CRUD operations.
#[async_trait]
pub trait Memory: Send + Sync {
    /// Add a new memory entry. Returns the entry with its assigned ID.
    async fn add(&self, entry: MemoryEntry) -> MemoryResult<MemoryEntry>;

    /// Search memories by query.
    async fn search(&self, query: &MemoryQuery) -> MemoryResult<Vec<MemoryEntry>>;

    /// Get a memory by ID.
    async fn get(&self, id: &str) -> MemoryResult<MemoryEntry>;

    /// Update a memory entry.
    async fn update(&self, entry: MemoryEntry) -> MemoryResult<MemoryEntry>;

    /// Delete a memory by ID.
    async fn delete(&self, id: &str) -> MemoryResult<()>;

    /// Get all memories (optionally filtered).
    async fn get_all(&self, filter: Option<&HashMap<String, String>>) -> MemoryResult<Vec<MemoryEntry>>;
}

/// In-memory storage with simple text similarity.
pub struct InMemoryStore {
    memories: std::sync::RwLock<HashMap<MemoryId, MemoryEntry>>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self {
            memories: std::sync::RwLock::new(HashMap::new()),
        }
    }
}

impl Default for InMemoryStore {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Memory for InMemoryStore {
    async fn add(&self, entry: MemoryEntry) -> MemoryResult<MemoryEntry> {
        let mut memories = self.memories.write().map_err(|e| MemoryError::Storage(e.to_string()))?;
        let id = entry.id.clone();
        memories.insert(id.clone(), entry.clone());
        Ok(entry)
    }

    async fn search(&self, query: &MemoryQuery) -> MemoryResult<Vec<MemoryEntry>> {
        let memories = self.memories.read().map_err(|e| MemoryError::Storage(e.to_string()))?;
        
        let mut results: Vec<MemoryEntry> = memories
            .values()
            .filter(|m| {
                // Apply metadata filter if present
                if let Some(filter) = &query.filter {
                    filter.iter().all(|(k, v)| m.metadata.get(k).map_or(false, |mv| mv == v))
                } else {
                    true
                }
            })
            .filter(|m| {
                // Simple text similarity: check if query words appear in content
                let query_lower = query.query.to_lowercase();
                let content_lower = m.content.to_lowercase();
                
                // Simple word overlap similarity
                let query_words: std::collections::HashSet<&str> = query_lower
                    .split_whitespace()
                    .collect();
                let content_words: std::collections::HashSet<&str> = content_lower
                    .split_whitespace()
                    .collect();
                
                let overlap = query_words.intersection(&content_words).count();
                let similarity = if query_words.is_empty() {
                    0.0
                } else {
                    overlap as f32 / query_words.len() as f32
                };

                // Apply minimum similarity threshold
                if let Some(min) = query.min_similarity {
                    similarity >= min
                } else {
                    overlap > 0 || query.query.is_empty()
                }
            })
            .cloned()
            .collect();

        // Sort by importance (descending)
        results.sort_by(|a, b| b.importance.partial_cmp(&a.importance).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(query.limit);

        Ok(results)
    }

    async fn get(&self, id: &str) -> MemoryResult<MemoryEntry> {
        let memories = self.memories.read().map_err(|e| MemoryError::Storage(e.to_string()))?;
        memories.get(id).cloned().ok_or_else(|| MemoryError::NotFound(id.to_string()))
    }

    async fn update(&self, entry: MemoryEntry) -> MemoryResult<MemoryEntry> {
        let mut memories = self.memories.write().map_err(|e| MemoryError::Storage(e.to_string()))?;
        if !memories.contains_key(&entry.id) {
            return Err(MemoryError::NotFound(entry.id.clone()));
        }
        memories.insert(entry.id.clone(), entry.clone());
        Ok(entry)
    }

    async fn delete(&self, id: &str) -> MemoryResult<()> {
        let mut memories = self.memories.write().map_err(|e| MemoryError::Storage(e.to_string()))?;
        memories.remove(id).ok_or_else(|| MemoryError::NotFound(id.to_string()))?;
        Ok(())
    }

    async fn get_all(&self, filter: Option<&HashMap<String, String>>) -> MemoryResult<Vec<MemoryEntry>> {
        let memories = self.memories.read().map_err(|e| MemoryError::Storage(e.to_string()))?;
        let results: Vec<MemoryEntry> = memories
            .values()
            .filter(|m| {
                if let Some(f) = filter {
                    f.iter().all(|(k, v)| m.metadata.get(k).map_or(false, |mv| mv == v))
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_add_and_get() {
        let store = InMemoryStore::new();
        let entry = MemoryEntry::new("Test memory content");
        let added = store.add(entry).await.unwrap();
        let retrieved = store.get(&added.id).await.unwrap();
        assert_eq!(retrieved.content, "Test memory content");
    }

    #[tokio::test]
    async fn test_search() {
        let store = InMemoryStore::new();
        store.add(MemoryEntry::new("The quick brown fox")).await.unwrap();
        store.add(MemoryEntry::new("Lazy dog sleeps")).await.unwrap();
        store.add(MemoryEntry::new("Quick thinking helps")).await.unwrap();

        let results = store.search(&MemoryQuery::new("quick").with_limit(10)).await.unwrap();
        assert!(!results.is_empty());
    }

    #[tokio::test]
    async fn test_delete() {
        let store = InMemoryStore::new();
        let entry = store.add(MemoryEntry::new("To be deleted")).await.unwrap();
        store.delete(&entry.id).await.unwrap();
        assert!(store.get(&entry.id).await.is_err());
    }

    #[tokio::test]
    async fn test_metadata_filter() {
        let store = InMemoryStore::new();
        let mut entry = MemoryEntry::new("User memory");
        entry.metadata.insert("user_id".to_string(), "u123".to_string());
        store.add(entry).await.unwrap();

        let filter = HashMap::from([("user_id".to_string(), "u123".to_string())]);
        let results = store.get_all(Some(&filter)).await.unwrap();
        assert_eq!(results.len(), 1);
    }
}

// =============================================================================
// Arc<M> implementation for Memory trait
// =============================================================================

use std::sync::Arc;

#[async_trait]
impl<M: Memory + ?Sized> Memory for Arc<M> {
    async fn add(&self, entry: MemoryEntry) -> MemoryResult<MemoryEntry> {
        (**self).add(entry).await
    }

    async fn search(&self, query: &MemoryQuery) -> MemoryResult<Vec<MemoryEntry>> {
        (**self).search(query).await
    }

    async fn get(&self, id: &str) -> MemoryResult<MemoryEntry> {
        (**self).get(id).await
    }

    async fn update(&self, entry: MemoryEntry) -> MemoryResult<MemoryEntry> {
        (**self).update(entry).await
    }

    async fn delete(&self, id: &str) -> MemoryResult<()> {
        (**self).delete(id).await
    }

    async fn get_all(&self, filter: Option<&HashMap<String, String>>) -> MemoryResult<Vec<MemoryEntry>> {
        (**self).get_all(filter).await
    }
}