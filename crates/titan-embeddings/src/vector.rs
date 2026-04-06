//! Vector store with cosine similarity search

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Result of a similarity search
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    /// Unique identifier for the record
    pub id: String,
    /// Original text content
    pub text: String,
    /// Similarity score (cosine similarity, range [-1, 1])
    pub score: f64,
}

/// Internal record stored in the vector store
#[derive(Debug, Clone)]
pub struct VectorRecord {
    /// Unique identifier
    pub id: String,
    /// Original text content
    pub text: String,
    /// Embedding vector
    pub embedding: Vec<f64>,
}

/// In-memory vector store with cosine similarity search
#[derive(Debug)]
pub struct VectorStore {
    records: HashMap<String, VectorRecord>,
}

impl Default for VectorStore {
    fn default() -> Self {
        Self::new()
    }
}

impl VectorStore {
    /// Create a new empty vector store
    pub fn new() -> Self {
        Self {
            records: HashMap::new(),
        }
    }

    /// Add a record to the store
    ///
    /// If a record with the same ID already exists, it will be replaced.
    pub fn add(&mut self, id: &str, text: &str, embedding: Vec<f64>) {
        let record = VectorRecord {
            id: id.to_string(),
            text: text.to_string(),
            embedding,
        };
        self.records.insert(id.to_string(), record);
    }

    /// Remove a record from the store
    ///
    /// Returns true if the record was removed, false if it didn't exist.
    pub fn remove(&mut self, id: &str) -> bool {
        self.records.remove(id).is_some()
    }

    /// Get a record by ID
    pub fn get(&self, id: &str) -> Option<&VectorRecord> {
        self.records.get(id)
    }

    /// Search for similar vectors using cosine similarity
    ///
    /// Returns up to `top_k` results sorted by similarity score (descending).
    pub fn search(&self, query_embedding: &[f64], top_k: usize) -> Vec<SearchResult> {
        let mut results: Vec<SearchResult> = self
            .records
            .values()
            .filter_map(|record| {
                let score = cosine_similarity(query_embedding, &record.embedding);
                if score.is_nan() {
                    None
                } else {
                    Some(SearchResult {
                        id: record.id.clone(),
                        text: record.text.clone(),
                        score,
                    })
                }
            })
            .collect();

        // Sort by score descending
        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Return top_k results
        results.truncate(top_k);
        results
    }

    /// Search with a minimum score threshold
    pub fn search_with_threshold(
        &self,
        query_embedding: &[f64],
        top_k: usize,
        min_score: f64,
    ) -> Vec<SearchResult> {
        self.search(query_embedding, top_k)
            .into_iter()
            .filter(|r| r.score >= min_score)
            .collect()
    }

    /// Batch search for multiple queries
    pub fn batch_search(
        &self,
        query_embeddings: &[Vec<f64>],
        top_k: usize,
    ) -> Vec<Vec<SearchResult>> {
        query_embeddings
            .iter()
            .map(|embedding| self.search(embedding, top_k))
            .collect()
    }

    /// Get the number of records in the store
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Check if the store is empty
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Clear all records from the store
    pub fn clear(&mut self) {
        self.records.clear();
    }

    /// Get all record IDs
    pub fn ids(&self) -> Vec<&String> {
        self.records.keys().collect()
    }
}

/// Calculate cosine similarity between two vectors
///
/// Returns a value in the range [-1, 1], where:
/// - 1.0 means identical direction (most similar)
/// - 0.0 means orthogonal (no correlation)
/// - -1.0 means opposite direction (most dissimilar)
///
/// Returns 0.0 if either vector has zero magnitude.
pub fn cosine_similarity(a: &[f64], b: &[f64]) -> f64 {
    if a.len() != b.len() {
        return f64::NAN;
    }

    if a.is_empty() {
        return 0.0;
    }

    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm_a: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let norm_b: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a * norm_b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cosine_similarity_identical() {
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![1.0, 2.0, 3.0];
        let sim = cosine_similarity(&a, &b);
        assert!((sim - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_cosine_similarity_orthogonal() {
        let a = vec![1.0, 0.0];
        let b = vec![0.0, 1.0];
        let sim = cosine_similarity(&a, &b);
        assert!(sim.abs() < 1e-10);
    }

    #[test]
    fn test_cosine_similarity_opposite() {
        let a = vec![1.0, 0.0];
        let b = vec![-1.0, 0.0];
        let sim = cosine_similarity(&a, &b);
        assert!((sim - (-1.0)).abs() < 1e-10);
    }

    #[test]
    fn test_cosine_similarity_zero_vector() {
        let a = vec![0.0, 0.0, 0.0];
        let b = vec![1.0, 2.0, 3.0];
        let sim = cosine_similarity(&a, &b);
        assert_eq!(sim, 0.0);
    }

    #[test]
    fn test_cosine_similarity_different_lengths() {
        let a = vec![1.0, 2.0];
        let b = vec![1.0, 2.0, 3.0];
        let sim = cosine_similarity(&a, &b);
        assert!(sim.is_nan());
    }

    #[test]
    fn test_vector_store_new() {
        let store = VectorStore::new();
        assert_eq!(store.len(), 0);
        assert!(store.is_empty());
    }

    #[test]
    fn test_vector_store_add() {
        let mut store = VectorStore::new();
        store.add("id1", "hello world", vec![1.0, 2.0, 3.0]);
        assert_eq!(store.len(), 1);
        assert!(!store.is_empty());

        let record = store.get("id1").unwrap();
        assert_eq!(record.id, "id1");
        assert_eq!(record.text, "hello world");
        assert_eq!(record.embedding, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_vector_store_add_replace() {
        let mut store = VectorStore::new();
        store.add("id1", "old text", vec![1.0, 2.0, 3.0]);
        store.add("id1", "new text", vec![4.0, 5.0, 6.0]);

        assert_eq!(store.len(), 1);
        let record = store.get("id1").unwrap();
        assert_eq!(record.text, "new text");
        assert_eq!(record.embedding, vec![4.0, 5.0, 6.0]);
    }

    #[test]
    fn test_vector_store_remove() {
        let mut store = VectorStore::new();
        store.add("id1", "text", vec![1.0, 2.0]);
        store.add("id2", "text", vec![3.0, 4.0]);

        assert_eq!(store.len(), 2);
        assert!(store.remove("id1"));
        assert_eq!(store.len(), 1);
        assert!(!store.remove("id1")); // Already removed
        assert!(!store.remove("nonexistent"));
    }

    #[test]
    fn test_vector_store_search() {
        let mut store = VectorStore::new();

        // Add some vectors
        store.add("id1", "cat", vec![1.0, 0.0, 0.0]);
        store.add("id2", "dog", vec![0.0, 1.0, 0.0]);
        store.add("id3", "bird", vec![0.0, 0.0, 1.0]);

        // Search with a vector similar to "cat"
        let query = vec![0.9, 0.1, 0.0];
        let results = store.search(&query, 2);

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "id1"); // Most similar
        assert_eq!(results[1].id, "id2"); // Second most similar
        assert!(results[0].score > results[1].score);
    }

    #[test]
    fn test_vector_store_search_top_k_limit() {
        let mut store = VectorStore::new();
        store.add("id1", "text1", vec![1.0, 0.0]);
        store.add("id2", "text2", vec![0.9, 0.1]);
        store.add("id3", "text3", vec![0.8, 0.2]);
        store.add("id4", "text4", vec![0.7, 0.3]);
        store.add("id5", "text5", vec![0.6, 0.4]);

        let query = vec![1.0, 0.0];
        let results = store.search(&query, 3);

        assert_eq!(results.len(), 3); // Limited to top_k
    }

    #[test]
    fn test_vector_store_search_empty_store() {
        let store = VectorStore::new();
        let query = vec![1.0, 2.0, 3.0];
        let results = store.search(&query, 5);

        assert!(results.is_empty());
    }

    #[test]
    fn test_vector_store_batch_search() {
        let mut store = VectorStore::new();
        store.add("id1", "cat", vec![1.0, 0.0, 0.0]);
        store.add("id2", "dog", vec![0.0, 1.0, 0.0]);
        store.add("id3", "bird", vec![0.0, 0.0, 1.0]);

        let queries = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];

        let results = store.batch_search(&queries, 1);

        assert_eq!(results.len(), 3);
        assert_eq!(results[0][0].id, "id1");
        assert_eq!(results[1][0].id, "id2");
        assert_eq!(results[2][0].id, "id3");
    }

    #[test]
    fn test_vector_store_search_with_threshold() {
        let mut store = VectorStore::new();
        store.add("id1", "cat", vec![1.0, 0.0, 0.0]);
        store.add("id2", "dog", vec![0.0, 1.0, 0.0]);
        store.add("id3", "bird", vec![0.5, 0.5, 0.0]);

        let query = vec![1.0, 0.0, 0.0];
        let results = store.search_with_threshold(&query, 10, 0.9);

        // Only "cat" should have score >= 0.9
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "id1");
    }

    #[test]
    fn test_vector_store_clear() {
        let mut store = VectorStore::new();
        store.add("id1", "text", vec![1.0, 2.0]);
        store.add("id2", "text", vec![3.0, 4.0]);

        assert_eq!(store.len(), 2);
        store.clear();
        assert_eq!(store.len(), 0);
        assert!(store.is_empty());
    }

    #[test]
    fn test_vector_store_ids() {
        let mut store = VectorStore::new();
        store.add("id1", "text", vec![1.0]);
        store.add("id2", "text", vec![2.0]);
        store.add("id3", "text", vec![3.0]);

        let ids: Vec<&String> = store.ids();
        assert_eq!(ids.len(), 3);
        assert!(ids.contains(&&"id1".to_string()));
        assert!(ids.contains(&&"id2".to_string()));
        assert!(ids.contains(&&"id3".to_string()));
    }

    #[test]
    fn test_search_result_serialization() {
        let result = SearchResult {
            id: "test_id".to_string(),
            text: "test text".to_string(),
            score: 0.95,
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: SearchResult = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.id, "test_id");
        assert_eq!(deserialized.text, "test text");
        assert!((deserialized.score - 0.95).abs() < 1e-10);
    }
}
