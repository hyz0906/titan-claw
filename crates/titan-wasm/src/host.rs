//! Host functions for Wasm sandbox execution.
//!
//! Provides a minimal, security-focused host API. The principle is:
//! **deny by default, grant nothing**. The initial Titan-Claw sandbox only
//! exposes logging and time — no filesystem, no network, no environment.
//!
//! Extensions can be added in later phases via capability flags.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::WasmSandboxError;

/// Maximum log entries per execution (prevents log spam attacks).
const MAX_LOG_ENTRIES: usize = 1000;

/// Maximum bytes per log message.
const MAX_LOG_MESSAGE_BYTES: usize = 4096;

/// Log levels exposed to Wasm modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogLevel::Trace => write!(f, "TRACE"),
            LogLevel::Debug => write!(f, "DEBUG"),
            LogLevel::Info => write!(f, "INFO"),
            LogLevel::Warn => write!(f, "WARN"),
            LogLevel::Error => write!(f, "ERROR"),
        }
    }
}

/// A single log entry from Wasm execution.
#[derive(Debug, Clone)]
pub struct LogEntry {
    /// Log level.
    pub level: LogLevel,
    /// Log message.
    pub message: String,
    /// Timestamp in milliseconds since Unix epoch.
    pub timestamp_millis: u64,
}

/// Host state maintained during Wasm execution.
///
/// Tracks all side effects (logs) and enforces limits.
/// Fresh instance created per execution.
pub struct HostState {
    /// Collected log entries.
    logs: Vec<LogEntry>,
    /// Whether logging is still allowed.
    logging_enabled: bool,
    /// Count of dropped log entries.
    logs_dropped: usize,
}

/// Thread-safe wrapper for HostState using Arc.
#[derive(Clone)]
pub struct SharedHostState(pub Arc<Mutex<HostState>>);

impl SharedHostState {
    pub fn new() -> Self {
        Self(Arc::new(std::sync::Mutex::new(HostState::new())))
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, HostState> {
        self.0.lock().unwrap()
    }
}

impl Default for SharedHostState {
    fn default() -> Self { Self::new() }
}

impl std::fmt::Debug for HostState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostState")
            .field("logs_count", &self.logs.len())
            .field("logging_enabled", &self.logging_enabled)
            .field("logs_dropped", &self.logs_dropped)
            .finish()
    }
}

impl HostState {
    /// Create a new, empty host state.
    pub fn new() -> Self {
        Self {
            logs: Vec::new(),
            logging_enabled: true,
            logs_dropped: 0,
        }
    }

    /// Log a message from Wasm.
    ///
    /// Returns `Ok(())` if logged or silently dropped.
    /// Rate-limits after `MAX_LOG_ENTRIES` and truncates long messages.
    pub fn log(&mut self, level: LogLevel, message: String) -> Result<(), WasmSandboxError> {
        if !self.logging_enabled {
            self.logs_dropped += 1;
            return Ok(());
        }

        if self.logs.len() >= MAX_LOG_ENTRIES {
            self.logging_enabled = false;
            self.logs_dropped += 1;
            return Ok(());
        }

        let message = if message.len() > MAX_LOG_MESSAGE_BYTES {
            let mut truncated = message[..MAX_LOG_MESSAGE_BYTES].to_string();
            truncated.push_str("... (truncated)");
            truncated
        } else {
            message
        };

        let timestamp_millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        self.logs.push(LogEntry {
            level,
            message,
            timestamp_millis,
        });

        Ok(())
    }

    /// Get current timestamp in milliseconds since Unix epoch.
    pub fn now_millis(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    /// Take all collected logs, leaving the buffer empty.
    pub fn take_logs(&mut self) -> Vec<LogEntry> {
        std::mem::take(&mut self.logs)
    }

    /// Get number of logs dropped due to rate limiting.
    pub fn logs_dropped(&self) -> usize {
        self.logs_dropped
    }

    /// Get number of logs collected.
    pub fn log_count(&self) -> usize {
        self.logs.len()
    }
}

impl Default for HostState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logging_basic() {
        let mut state = HostState::new();
        state
            .log(LogLevel::Info, "test message".into())
            .unwrap();

        let logs = state.take_logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].level, LogLevel::Info);
        assert_eq!(logs[0].message, "test message");
    }

    #[test]
    fn test_logging_rate_limit() {
        let mut state = HostState::new();

        for i in 0..MAX_LOG_ENTRIES {
            state
                .log(LogLevel::Debug, format!("message {}", i))
                .unwrap();
        }

        // This should be dropped silently
        state.log(LogLevel::Info, "should be dropped".into()).unwrap();

        assert_eq!(state.take_logs().len(), MAX_LOG_ENTRIES);
        assert_eq!(state.logs_dropped(), 1);
    }

    #[test]
    fn test_logging_truncation() {
        let mut state = HostState::new();

        let long_message = "x".repeat(MAX_LOG_MESSAGE_BYTES + 1000);
        state.log(LogLevel::Info, long_message).unwrap();

        let logs = state.take_logs();
        assert!(logs[0].message.len() <= MAX_LOG_MESSAGE_BYTES + 20);
        assert!(logs[0].message.ends_with("... (truncated)"));
    }

    #[test]
    fn test_now_millis_reasonable() {
        let state = HostState::new();
        let now = state.now_millis();
        // Should be after year 2020
        assert!(now > 1577836800000);
    }

    #[test]
    fn test_default_host_state() {
        let state = HostState::default();
        assert!(state.log_count() == 0);
        assert!(state.logs_dropped() == 0);
    }

    #[test]
    fn test_log_level_display() {
        assert_eq!(format!("{}", LogLevel::Trace), "TRACE");
        assert_eq!(format!("{}", LogLevel::Error), "ERROR");
    }
}
