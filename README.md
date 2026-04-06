# Titan-Claw

**Secure, fast, local-first multi-agent framework**

[![Rust](https://img.shields.io/badge/Rust-1.94+-dea584.svg?logo=rust)](https://www.rust-lang.org)
[![MIT License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/titan-core)](https://crates.io/crates/titan-core)

Titan-Claw is a high-performance, secure multi-agent framework written in Rust. It provides a robust foundation for building AI agent applications with features like Wasm sandboxing, memory management, MCP protocol support, and more.

## Features

- **Wasm Sandbox**: Secure tool execution in WebAssembly sandbox with fuel metering and memory limits
- **Memory & Context**: Semantic memory with text-similarity search and token-budgeted context management
- **MCP Protocol**: Full Model Context Protocol (JSON-RPC 2.0) support for tool interoperability
- **Multi-Agent Orchestration**: Actor-model agent coordination via event-driven bus
- **Session Management**: Multi-user session tracking with SQLite persistence
- **Security**: Prompt injection detection, PII sanitization, and audit logging
- **Scheduler**: Cron-based task scheduling for automated workflows
- **Channels**: Unified message channel abstraction for flexible I/O

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                         Titan-Claw                              │
├─────────────────────────────────────────────────────────────────┤
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐        │
│  │    Server    │  │   Config     │  │   Security   │        │
│  │   (HTTP)     │  │   (YAML)     │  │  (Audit/PII) │        │
│  └──────┬───────┘  └──────────────┘  └──────────────┘        │
│         │                                                      │
│  ┌──────▼──────────────────────────────────────────────┐      │
│  │                 Orchestrator                         │      │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐    │      │
│  │  │   Agent    │  │   Agent    │  │   Agent    │    │      │
│  │  │  (Actor)   │  │  (Actor)   │  │  (Actor)   │    │      │
│  │  └─────┬──────┘  └─────┬──────┘  └─────┬──────┘    │      │
│  │        │               │               │           │      │
│  │  ┌─────▼───────────────▼───────────────▼─────┐    │      │
│  │  │              Event Bus (broadcast)          │    │      │
│  │  └─────────────────────────────────────────────┘    │      │
│  └──────────────────────────────────────────────────────┘      │
│         │                                                      │
│  ┌──────▼───────┐  ┌────────────┐  ┌────────────┐            │
│  │   LLM Client │  │   Memory   │  │   Skills   │            │
│  │  (OpenAI)    │  │ (Semantics)│  │  (Match)   │            │
│  └──────────────┘  └────────────┘  └────────────┘            │
│         │                 │                 │                   │
│  ┌──────▼───────┐  ┌────────────┐  ┌────────────┐            │
│  │   Wasm       │  │   Vault    │  │  Scheduler │            │
│  │  (Sandbox)   │  │ (Creds)    │  │   (Cron)   │            │
│  └──────────────┘  └────────────┘  └────────────┘            │
└─────────────────────────────────────────────────────────────────┘
```

## Crates Overview

| Crate | Description |
|-------|-------------|
| `titan-core` | Foundation types, error handling, and shared traits |
| `titan-agent` | Actor-model multi-agent orchestration with event bus |
| `titan-wasm` | Wasmtime-based secure sandbox for tool execution |
| `titan-memory` | Memory engine with semantic search and context management |
| `titan-mcp` | MCP (Model Context Protocol) types and JSON-RPC 2.0 |
| `titan-llm` | LLM client traits and OpenAI-compatible implementations |
| `titan-session` | Session management with SQLite persistence |
| `titan-server` | HTTP REST API server |
| `titan-config` | Configuration loading from YAML/env |
| `titan-skill` | Skill loading and semantic matching |
| `titan-security` | Prompt injection detection, PII sanitization, audit logging |
| `titan-embeddings` | Vector embeddings with cosine similarity search |
| `titan-scheduler` | Cron-based task scheduling |
| `titan-channels` | Unified message channel abstraction |
| `titan-vault` | Secure credential storage |

## Quick Start

### Create an Agent with Tools

```rust
use titan_agent::{Agent, AgentConfig, AgentId};
use titan_core::{TitanResult, tool::Tool};
use std::sync::Arc;

// Define a custom tool
#[derive(Debug)]
struct WeatherTool;

#[async_trait::async_trait]
impl Tool for WeatherTool {
    fn name(&self) -> &str { "weather" }
    fn description(&self) -> &str { "Get weather for a location" }
    
    async fn execute(&self, input: serde_json::Value) -> TitanResult<serde_json::Value> {
        let location = input["location"].as_str().unwrap_or("Beijing");
        Ok(serde_json::json!({ "temp": 22, "condition": "sunny", "location": location }))
    }
}

// Create agent with config
let config = AgentConfig {
    id: AgentId::new(),
    name: "assistant".to_string(),
    role: titan_agent::AgentRole::Assistant,
    tools: vec![Arc::new(WeatherTool {})],
    max_iterations: 10,
};

let agent = Agent::new(config);

// Run a conversation
let response = agent.run("What's the weather in Shanghai?").await?;
println!("Response: {}", response.content);
```

### Use LLM Client

```rust
use titan_llm::{OpenAiClient, LlmMessage, LlmRole};
use titan_core::TitanResult;

let client = OpenAiClient::new("YOUR_API_KEY");

let messages = vec![
    LlmMessage { role: LlmRole::System, content: "You are a helpful assistant.".into() },
    LlmMessage { role: LlmRole::User, content: "Hello!".into() },
];

let response = client.chat("gpt-4o-mini", &messages).await?;
println!("LLM Response: {}", response.content);
```

### Run HTTP Server

```rust
use titan_server::{create_router, ServerState};
use titan_config::load_from_file;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = load_from_file("config.yaml")?;
    let state = ServerState::new(config);
    
    let app = create_router(state);
    
    axum::Server::bind(&"127.0.0.1:3000".parse()?)
        .serve(app.into_make_service())
        .await?;
    
    Ok(())
}
```

### Wasm Tool Sandbox

```rust
use titan_wasm::{WasmRuntime, WasmRuntimeConfig, DEFAULT_FUEL_LIMIT};

// Load and compile Wasm module
let runtime = WasmRuntime::new(WasmRuntimeConfig::default());
let module = runtime.compile_module(wasm_bytes)?;

// Execute with fuel limits
let result = module.execute("tool_function", input_json, DEFAULT_FUEL_LIMIT)?;
```

## API Overview

### Core Types & Traits

| Crate | Core Types | Key Traits |
|-------|------------|-------------|
| `titan-core` | `TitanError`, `TitanResult<T>` | `Tool` |
| `titan-agent` | `Agent`, `AgentId`, `Task`, `Response` | `AgentLoop` |
| `titan-wasm` | `WasmRuntime`, `CompiledModule`, `ResourceLimits` | - |
| `titan-memory` | `Memory`, `MemoryEntry`, `ContextManager` | `Memory` |
| `titan-mcp` | `McpClient`, `McpToolAdapter` | - |
| `titan-llm` | `LlmClient`, `LlmMessage`, `OpenAiClient` | `LlmClient` |
| `titan-session` | `Session`, `SessionManager`, `Message` | - |
| `titan-server` | `ServerState`, `create_router` | - |
| `titan-config` | `AppConfig`, `LlmConfig`, `ServerConfig` | - |
| `titan-skill` | `Skill`, `SkillLoader`, `ToolDefinition` | - |
| `titan-security` | `AuditLogger`, `PromptInjectionDetector`, `DataSanitizer` | - |
| `titan-embeddings` | `VectorStore`, `EmbeddingGenerator` | `EmbeddingGenerator` |
| `titan-scheduler` | `Scheduler`, `ScheduledTask`, `CronExpr` | - |
| `titan-channels` | `Channel`, `ChannelHandle` | - |
| `titan-vault` | `Vault`, `CredentialEntry` | - |

## Configuration

Example `config.yaml`:

```yaml
llm:
  provider: openai
  api_key: ${OPENAI_API_KEY}
  model: gpt-4o-mini
  max_tokens: 2048

server:
  host: 127.0.0.1
  port: 3000

database:
  path: ./data/titan.db

logging:
  level: info
  file: ./logs/titan.log
```

## Roadmap

- [ ] v0.2.0: Complete MCP client/server implementation
- [ ] v0.3.0: Add PostgreSQL session store
- [ ] v0.4.0: Wasm plugin system with hot-reload
- [ ] v0.5.0: Distributed agent orchestration
- [ ] v1.0.0: Production-ready release

## Contributing

Contributions are welcome! Please read our [contributing guidelines](CONTRIBUTING.md) first.

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## License

MIT License - see [LICENSE](LICENSE) for details.