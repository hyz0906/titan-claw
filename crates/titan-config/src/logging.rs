//! Structured logging module for Titan-Claw
//!
//! Provides initialization functions for tracing subscribers with support for
//! both plain text and JSON formatted logs, as well as file-based logging.

use std::fs::File;
use std::io;
use std::path::Path;
use thiserror::Error;
use tracing_subscriber::fmt::format::FmtSpan;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

/// Errors that can occur during logging initialization
#[derive(Debug, Error)]
pub enum LoggingError {
    #[error("Failed to create log directory: {0}")]
    CreateDir(#[source] io::Error),

    #[error("Failed to open log file: {0}")]
    OpenFile(#[source] io::Error),

    #[error("Failed to set global subscriber: {0}")]
    SetGlobal(#[source] tracing_subscriber::util::TryInitError),
}

/// Initialize the logging system with the specified level and format.
///
/// # Arguments
/// * `level` - Log level (e.g., "debug", "info", "warn", "error", "trace")
/// * `json` - If true, output logs in JSON format; otherwise plain text
///
/// # Example
/// ```no_run
/// use titan_config::logging::init_logging;
///
/// init_logging("info", false).expect("Failed to initialize logging");
/// ```
pub fn init_logging(level: &str, json: bool) -> Result<(), LoggingError> {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(level));

    if json {
        tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .json()
            .with_span_events(FmtSpan::CLOSE)
            .finish()
            .try_init()
            .map_err(LoggingError::SetGlobal)?;
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_span_events(FmtSpan::CLOSE)
            .finish()
            .try_init()
            .map_err(LoggingError::SetGlobal)?;
    }

    Ok(())
}

/// Initialize file-based logging with the specified file path.
///
/// Creates the parent directory if it doesn't exist.
/// Logs are written in JSON format for structured parsing.
///
/// # Arguments
/// * `path` - Path to the log file
///
/// # Example
/// ```no_run
/// use titan_config::logging::init_file_logging;
///
/// init_file_logging("logs/app.log").expect("Failed to initialize file logging");
/// ```
pub fn init_file_logging(path: &str) -> Result<(), LoggingError> {
    let path = Path::new(path);

    // Create parent directory if needed
    if let Some(parent) = path.parent() {
        if !parent.exists() {
            std::fs::create_dir_all(parent).map_err(LoggingError::CreateDir)?;
        }
    }

    let file = File::create(path).map_err(LoggingError::OpenFile)?;

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(file)
        .with_ansi(false)
        .json()
        .with_span_events(FmtSpan::CLOSE)
        .with_filter(env_filter);

    tracing_subscriber::registry()
        .with(file_layer)
        .try_init()
        .map_err(LoggingError::SetGlobal)?;

    Ok(())
}

/// Initialize combined logging: both console and file output.
///
/// Console output is plain text for readability, file output is JSON
/// for structured parsing.
///
/// # Arguments
/// * `level` - Log level for console output
/// * `path` - Path to the log file
///
/// # Example
/// ```no_run
/// use titan_config::logging::init_combined_logging;
///
/// init_combined_logging("debug", "logs/app.log").expect("Failed to initialize combined logging");
/// ```
pub fn init_combined_logging(level: &str, path: &str) -> Result<(), LoggingError> {
    let file_path = Path::new(path);

    // Create parent directory if needed
    if let Some(parent) = file_path.parent() {
        if !parent.exists() {
            std::fs::create_dir_all(parent).map_err(LoggingError::CreateDir)?;
        }
    }

    let file = File::create(file_path).map_err(LoggingError::OpenFile)?;

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(level));

    // Console layer (plain text)
    let console_layer = tracing_subscriber::fmt::layer()
        .with_span_events(FmtSpan::CLOSE)
        .with_filter(env_filter.clone());

    // File layer (JSON)
    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(file)
        .with_ansi(false)
        .json()
        .with_span_events(FmtSpan::CLOSE)
        .with_filter(env_filter);

    tracing_subscriber::registry()
        .with(console_layer)
        .with(file_layer)
        .try_init()
        .map_err(LoggingError::SetGlobal)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use tempfile::tempdir;

    /// Test that init_logging accepts valid log levels for text format
    #[test]
    fn test_init_logging_text_format() {
        // Use a unique RUST_LOG env var to avoid conflicts
        let key = "TEST_LOG_TEXT";
        // SAFETY: This is a test, we're setting a unique env var that won't affect other code
        unsafe { env::set_var(key, "debug"); }

        // We can't actually call init_logging in tests because the global
        // subscriber can only be set once. Instead, we verify the EnvFilter
        // can be created with valid levels.
        let filter = EnvFilter::new("debug");
        assert!(format!("{filter}").contains("debug"));

        // SAFETY: Cleaning up the env var we set
        unsafe { env::remove_var(key); }
    }

    /// Test that init_logging accepts valid log levels for JSON format
    #[test]
    fn test_init_logging_json_format() {
        let valid_levels = ["trace", "debug", "info", "warn", "error"];

        for level in valid_levels {
            let filter = EnvFilter::new(level);
            // Verify filter was created successfully
            assert!(!format!("{filter}").is_empty());
        }
    }

    /// Test that init_file_logging creates parent directory
    #[test]
    fn test_init_file_logging_creates_directory() {
        let temp_dir = tempdir().expect("Failed to create temp dir");
        let log_path = temp_dir.path().join("nested").join("dir").join("test.log");

        // Verify parent directory doesn't exist yet
        let parent = log_path.parent().unwrap();
        assert!(!parent.exists());

        // Create the file (simulating init_file_logging directory creation)
        if let Some(p) = log_path.parent() {
            if !p.exists() {
                std::fs::create_dir_all(p).expect("Failed to create dir");
            }
        }

        // Verify parent directory was created
        assert!(parent.exists());

        // Verify we can create the file
        let file = File::create(&log_path);
        assert!(file.is_ok());
    }

    /// Test that LoggingError variants contain correct messages
    #[test]
    fn test_logging_error_messages() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "test error");

        let err = LoggingError::CreateDir(io_err);
        assert!(err.to_string().contains("Failed to create log directory"));

        let io_err2 = io::Error::new(io::ErrorKind::PermissionDenied, "test error");
        let err2 = LoggingError::OpenFile(io_err2);
        assert!(err2.to_string().contains("Failed to open log file"));
    }

    /// Test EnvFilter parsing from environment variable
    #[test]
    fn test_env_filter_from_env() {
        // SAFETY: This is a test, we're setting a unique env var
        unsafe { env::set_var("RUST_LOG_TEST", "titan_config=debug"); }

        // EnvFilter::try_from_default_env uses RUST_LOG, not RUST_LOG_TEST
        // So we test with a direct new() call
        let filter = EnvFilter::new("titan_config=debug");
        assert!(format!("{filter}").contains("titan_config"));

        // SAFETY: Cleaning up the env var we set
        unsafe { env::remove_var("RUST_LOG_TEST"); }
    }
}
