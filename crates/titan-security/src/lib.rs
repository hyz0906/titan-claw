//! Titan-Security: Security utilities for Titan-Claw.
//!
//! This crate provides security features including:
//! - Prompt injection detection
//! - Data sanitization (PII redaction)
//! - Audit logging for tool calls

pub mod audit;
pub mod injection;
pub mod sanitizer;

/// Re-export commonly used items.
pub use audit::{AuditEntry, AuditLogger, RiskLevel};
pub use injection::{InjectionResult, PromptInjectionDetector};
pub use sanitizer::DataSanitizer;
