//! Titan-Memory: Memory engine with semantic search and context management.
//!
//! Provides a `Memory` trait for CRUD operations on memory entries,
//! an in-memory implementation with text-similarity search (MVP),
//! and a `ContextManager` that assembles short-term (conversation window)
//! and long-term (memory-retrieved) context with token budgeting.

pub mod context;
pub mod memory;
pub mod similarity;
pub mod token;

pub use context::ContextManager;
pub use memory::{Memory, MemoryEntry, MemoryQuery, MemoryResult, InMemoryStore};
