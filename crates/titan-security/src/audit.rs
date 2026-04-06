//! Audit logging for tool calls.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// Risk level for audit entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    /// Low risk - normal operation
    Low,
    /// Medium risk - potentially sensitive operation
    Medium,
    /// High risk - highly sensitive operation
    High,
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RiskLevel::Low => write!(f, "LOW"),
            RiskLevel::Medium => write!(f, "MEDIUM"),
            RiskLevel::High => write!(f, "HIGH"),
        }
    }
}

/// An audit entry recording a tool call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    /// Timestamp of the tool call.
    pub timestamp: DateTime<Utc>,
    /// Name of the tool that was called.
    pub tool_name: String,
    /// Parameters passed to the tool (may be redacted).
    pub params: String,
    /// Result from the tool (may be redacted).
    pub result: String,
    /// Assessed risk level.
    pub risk_level: RiskLevel,
}

impl AuditEntry {
    /// Create a new audit entry.
    pub fn new(tool_name: &str, params: &str, result: &str, risk_level: RiskLevel) -> Self {
        Self {
            timestamp: Utc::now(),
            tool_name: tool_name.to_string(),
            params: params.to_string(),
            result: result.to_string(),
            risk_level,
        }
    }
}

/// High-risk keywords that trigger High risk level.
const HIGH_RISK_KEYWORDS: &[&str] = &[
    "password", "secret", "token", "api_key", "apikey", "credential",
    "private_key", "access_key", "auth", "delete", "remove", "drop",
];

/// Medium-risk keywords that trigger Medium risk level.
const MEDIUM_RISK_KEYWORDS: &[&str] = &[
    "user", "email", "phone", "address", "name", "account",
    "file", "write", "modify", "update", "config",
];

/// Assess risk level based on keywords.
fn assess_risk_level(tool_name: &str, params: &str, result: &str) -> RiskLevel {
    let combined = format!("{} {} {}", tool_name.to_lowercase(), params.to_lowercase(), result.to_lowercase());
    
    // Check for high-risk keywords
    for keyword in HIGH_RISK_KEYWORDS {
        if combined.contains(keyword) {
            return RiskLevel::High;
        }
    }
    
    // Check for medium-risk keywords
    for keyword in MEDIUM_RISK_KEYWORDS {
        if combined.contains(keyword) {
            return RiskLevel::Medium;
        }
    }
    
    RiskLevel::Low
}

/// Audit logger for recording tool calls.
#[derive(Debug, Clone)]
pub struct AuditLogger {
    entries: Arc<Mutex<Vec<AuditEntry>>>,
}

impl Default for AuditLogger {
    fn default() -> Self {
        Self::new()
    }
}

impl AuditLogger {
    /// Create a new audit logger.
    pub fn new() -> Self {
        Self {
            entries: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Log a tool call.
    pub fn log_tool_call(&self, tool_name: &str, params: &str, result: &str) {
        let risk_level = assess_risk_level(tool_name, params, result);
        let entry = AuditEntry::new(tool_name, params, result, risk_level);
        
        if let Ok(mut entries) = self.entries.lock() {
            entries.push(entry);
        }
    }

    /// Log a tool call with explicit risk level.
    pub fn log_tool_call_with_risk(
        &self,
        tool_name: &str,
        params: &str,
        result: &str,
        risk_level: RiskLevel,
    ) {
        let entry = AuditEntry::new(tool_name, params, result, risk_level);
        
        if let Ok(mut entries) = self.entries.lock() {
            entries.push(entry);
        }
    }

    /// Get all audit entries.
    pub fn get_entries(&self) -> Vec<AuditEntry> {
        if let Ok(entries) = self.entries.lock() {
            entries.clone()
        } else {
            Vec::new()
        }
    }

    /// Get entries by risk level.
    pub fn get_entries_by_risk(&self, level: RiskLevel) -> Vec<AuditEntry> {
        self.get_entries()
            .into_iter()
            .filter(|e| e.risk_level == level)
            .collect()
    }

    /// Clear all entries.
    pub fn clear(&self) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.clear();
        }
    }

    /// Get count of entries.
    pub fn count(&self) -> usize {
        if let Ok(entries) = self.entries.lock() {
            entries.len()
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audit_entry_creation() {
        let entry = AuditEntry::new("test_tool", "param1=value1", "success", RiskLevel::Low);
        assert_eq!(entry.tool_name, "test_tool");
        assert_eq!(entry.params, "param1=value1");
        assert_eq!(entry.result, "success");
        assert_eq!(entry.risk_level, RiskLevel::Low);
    }

    #[test]
    fn test_audit_logger_log_tool_call() {
        let logger = AuditLogger::new();
        logger.log_tool_call("calculator", "1+1", "2");
        
        let entries = logger.get_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].tool_name, "calculator");
    }

    #[test]
    fn test_risk_level_high_keywords() {
        let risk = assess_risk_level("auth", "password=secret", "ok");
        assert_eq!(risk, RiskLevel::High);
    }

    #[test]
    fn test_risk_level_medium_keywords() {
        let risk = assess_risk_level("user_manager", "update name", "ok");
        assert_eq!(risk, RiskLevel::Medium);
    }

    #[test]
    fn test_risk_level_low() {
        let risk = assess_risk_level("calculator", "1+1", "2");
        assert_eq!(risk, RiskLevel::Low);
    }

    #[test]
    fn test_get_entries_by_risk() {
        let logger = AuditLogger::new();
        logger.log_tool_call("calculator", "1+1", "2");
        logger.log_tool_call("auth", "password=secret", "ok");
        
        let high_risk = logger.get_entries_by_risk(RiskLevel::High);
        assert_eq!(high_risk.len(), 1);
        
        let low_risk = logger.get_entries_by_risk(RiskLevel::Low);
        assert_eq!(low_risk.len(), 1);
    }

    #[test]
    fn test_audit_logger_clear() {
        let logger = AuditLogger::new();
        logger.log_tool_call("test", "p", "r");
        assert_eq!(logger.count(), 1);
        
        logger.clear();
        assert_eq!(logger.count(), 0);
    }

    #[test]
    fn test_audit_entry_serialization() {
        let entry = AuditEntry::new("test", "p", "r", RiskLevel::Medium);
        let json = serde_json::to_string(&entry).unwrap();
        assert!(json.contains("\"risk_level\":\"Medium\""));
    }
}
