use std::env;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// LLM-related configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    /// API key for the LLM provider.
    #[serde(default)]
    pub api_key: String,
    /// Base URL of the LLM API endpoint.
    #[serde(default = "default_llm_base_url")]
    pub base_url: String,
    /// Model identifier (e.g. "gpt-4o", "claude-3-opus").
    #[serde(default = "default_llm_model")]
    pub model: String,
    /// Sampling temperature (0.0 – 2.0).
    #[serde(default = "default_temperature")]
    pub temperature: f64,
    /// Maximum tokens in the completion response.
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}

fn default_llm_base_url() -> String {
    "https://api.openai.com/v1".to_owned()
}

fn default_llm_model() -> String {
    "gpt-4o".to_owned()
}

fn default_temperature() -> f64 {
    0.7
}

fn default_max_tokens() -> u32 {
    4096
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: default_llm_base_url(),
            model: default_llm_model(),
            temperature: default_temperature(),
            max_tokens: default_max_tokens(),
        }
    }
}

/// HTTP server configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Bind address.
    #[serde(default = "default_host")]
    pub host: String,
    /// Bind port.
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_host() -> String {
    "127.0.0.1".to_owned()
}

fn default_port() -> u16 {
    3000
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
        }
    }
}

/// Database (SQLite) configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    /// File-system path to the SQLite database.
    #[serde(default = "default_db_path")]
    pub path: String,
}

fn default_db_path() -> String {
    "./data/titan.db".to_owned()
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            path: default_db_path(),
        }
    }
}

/// Root application configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub llm: LlmConfig,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub database: DatabaseConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            llm: LlmConfig::default(),
            server: ServerConfig::default(),
            database: DatabaseConfig::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Environment-variable overrides (prefix: TITAN_)
// ---------------------------------------------------------------------------

/// Apply environment-variable overrides with the `TITAN_` prefix.
///
/// Supported variables:
/// - `TITAN_LLM_API_KEY`
/// - `TITAN_LLM_BASE_URL`
/// - `TITAN_LLM_MODEL`
/// - `TITAN_LLM_TEMPERATURE`  (parsed as f64)
/// - `TITAN_LLM_MAX_TOKENS`   (parsed as u32)
/// - `TITAN_SERVER_HOST`
/// - `TITAN_SERVER_PORT`       (parsed as u16)
/// - `TITAN_DATABASE_PATH`
fn apply_env_overrides(config: &mut AppConfig) {
    if let Ok(v) = env::var("TITAN_LLM_API_KEY") {
        config.llm.api_key = v;
    }
    if let Ok(v) = env::var("TITAN_LLM_BASE_URL") {
        config.llm.base_url = v;
    }
    if let Ok(v) = env::var("TITAN_LLM_MODEL") {
        config.llm.model = v;
    }
    if let Ok(v) = env::var("TITAN_LLM_TEMPERATURE") {
        if let Ok(t) = v.parse::<f64>() {
            config.llm.temperature = t;
        }
    }
    if let Ok(v) = env::var("TITAN_LLM_MAX_TOKENS") {
        if let Ok(t) = v.parse::<u32>() {
            config.llm.max_tokens = t;
        }
    }
    if let Ok(v) = env::var("TITAN_SERVER_HOST") {
        config.server.host = v;
    }
    if let Ok(v) = env::var("TITAN_SERVER_PORT") {
        if let Ok(p) = v.parse::<u16>() {
            config.server.port = p;
        }
    }
    if let Ok(v) = env::var("TITAN_DATABASE_PATH") {
        config.database.path = v;
    }
}

// ---------------------------------------------------------------------------
// Load helpers
// ---------------------------------------------------------------------------

/// Errors that can occur while loading configuration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse config file {path}: {source}")]
    Parse {
        path: String,
        #[source]
        source: serde_yaml::Error,
    },
}

/// Load configuration from a YAML file. If the file does not exist, returns
/// the default configuration. Environment variables (prefixed with `TITAN_`)
/// are applied on top.
pub async fn load_from_file<P: AsRef<Path>>(path: P) -> Result<AppConfig, ConfigError> {
    let path = path.as_ref();
    let mut config = match tokio::fs::read_to_string(path).await {
        Ok(contents) => serde_yaml::from_str(&contents).map_err(|e| ConfigError::Parse {
            path: path.to_string_lossy().into_owned(),
            source: e,
        })?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => AppConfig::default(),
        Err(e) => return Err(ConfigError::Io {
            path: path.to_string_lossy().into_owned(),
            source: e,
        }),
    };

    apply_env_overrides(&mut config);
    Ok(config)
}

/// Load configuration purely from defaults + environment variables (no file).
pub fn load_from_env() -> AppConfig {
    let mut config = AppConfig::default();
    apply_env_overrides(&mut config);
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let config = AppConfig::default();
        assert!(!config.llm.base_url.is_empty());
        assert!(!config.llm.model.is_empty());
        assert!((0.0..=2.0).contains(&config.llm.temperature));
        assert!(config.llm.max_tokens > 0);
        assert!(!config.server.host.is_empty());
        assert!(config.server.port > 0);
        assert!(!config.database.path.is_empty());
    }

    #[test]
    fn parse_minimal_yaml() {
        let yaml = r#"
server:
  port: 8080
"#;
        let config: AppConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.server.port, 8080);
        // LLM should keep defaults
        assert_eq!(config.llm.model, "gpt-4o");
    }

    #[test]
    fn parse_full_yaml() {
        let yaml = r#"
llm:
  api_key: "sk-test"
  base_url: "https://example.com/v1"
  model: "my-model"
  temperature: 0.5
  max_tokens: 1024
server:
  host: "0.0.0.0"
  port: 9000
database:
  path: "/tmp/titan.db"
"#;
        let config: AppConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.llm.api_key, "sk-test");
        assert_eq!(config.llm.base_url, "https://example.com/v1");
        assert_eq!(config.llm.model, "my-model");
        assert_eq!(config.llm.temperature, 0.5);
        assert_eq!(config.llm.max_tokens, 1024);
        assert_eq!(config.server.host, "0.0.0.0");
        assert_eq!(config.server.port, 9000);
        assert_eq!(config.database.path, "/tmp/titan.db");
    }

    #[tokio::test]
    async fn load_nonexistent_file_returns_defaults() {
        let config = load_from_file("/nonexistent/config.yaml").await.unwrap();
        assert_eq!(config.llm.model, "gpt-4o");
        assert_eq!(config.server.port, 3000);
    }
}
