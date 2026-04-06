//! Titan-Core: Foundation types, error handling, and traits for Titan-Claw.
//!
//! This crate provides the shared error hierarchy, core traits, and common
//! types used across all Titan-Claw crates.

pub mod error;
pub mod tool;

/// Re-export commonly used items.
pub use error::{TitanError, TitanResult};
