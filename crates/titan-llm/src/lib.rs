//! Titan-LLM: LLM Client traits and implementations
//!
//! This crate provides:
//! - LlmClient trait for async LLM interactions
//! - OpenAI-compatible client (works with OpenAI, Anthropic, DeepSeek, etc.)
//! - Message format conversion utilities

mod client;
mod messages;

pub use client::*;
pub use messages::*;
