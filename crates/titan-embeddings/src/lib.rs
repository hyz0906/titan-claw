//! Vector embeddings and similarity search for Titan-Claw
//!
//! Provides in-memory vector storage with cosine similarity search.
//! Pure Rust implementation with no external vector database dependencies.

mod vector;

pub use vector::{VectorStore, SearchResult, VectorRecord};

use thiserror::Error;

/// Error type for embedding operations
#[derive(Error, Debug)]
pub enum TitanError {
    #[error("Embedding generation failed: {0}")]
    GenerationFailed(String),

    #[error("Invalid embedding dimension: expected {expected}, got {actual}")]
    InvalidDimension { expected: usize, actual: usize },

    #[error("Vector store error: {0}")]
    StoreError(String),
}

/// Result type for embedding operations
pub type Result<T> = std::result::Result<T, TitanError>;

/// Trait for embedding generators
#[async_trait::async_trait]
pub trait EmbeddingGenerator: Send + Sync {
    /// Generate an embedding vector for the given text
    async fn generate(&self, text: &str) -> Result<Vec<f64>>;
}

/// Mock embedding generator that produces deterministic pseudo-embeddings
/// based on text hash (fixed dimension of 128)
pub struct MockEmbeddingGenerator {
    dimension: usize,
}

impl Default for MockEmbeddingGenerator {
    fn default() -> Self {
        Self::new(128)
    }
}

impl MockEmbeddingGenerator {
    /// Create a new mock generator with specified dimension
    pub fn new(dimension: usize) -> Self {
        Self { dimension }
    }

    /// Simple hash function for deterministic pseudo-embeddings
    fn hash_text(text: &str) -> u64 {
        let mut hash: u64 = 5381;
        for byte in text.bytes() {
            hash = hash.wrapping_mul(33).wrapping_add(byte as u64);
        }
        hash
    }
}

#[async_trait::async_trait]
impl EmbeddingGenerator for MockEmbeddingGenerator {
    async fn generate(&self, text: &str) -> Result<Vec<f64>> {
        let hash = Self::hash_text(text);
        let mut embedding = Vec::with_capacity(self.dimension);

        // Generate deterministic pseudo-embedding based on hash
        for i in 0..self.dimension {
            let seed = hash.wrapping_add(i as u64);
            let value = (seed % 1000) as f64 / 500.0 - 1.0; // Range [-1.0, 1.0]
            embedding.push(value);
        }

        Ok(embedding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_generator_deterministic() {
        let generator = MockEmbeddingGenerator::default();

        let embedding1 = generator.generate("hello world").await.unwrap();
        let embedding2 = generator.generate("hello world").await.unwrap();

        assert_eq!(embedding1, embedding2);
        assert_eq!(embedding1.len(), 128);
    }

    #[tokio::test]
    async fn test_mock_generator_different_texts() {
        let generator = MockEmbeddingGenerator::default();

        let embedding1 = generator.generate("hello world").await.unwrap();
        let embedding2 = generator.generate("goodbye world").await.unwrap();

        assert_ne!(embedding1, embedding2);
    }

    #[tokio::test]
    async fn test_mock_generator_custom_dimension() {
        let generator = MockEmbeddingGenerator::new(256);
        let embedding = generator.generate("test").await.unwrap();

        assert_eq!(embedding.len(), 256);
    }
}
