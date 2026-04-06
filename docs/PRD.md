# Titan-Claw PRD - 完整功能规格

> **项目**: Titan-Claw - 安全高性能 Multi-Agent Rust 框架  
> **版本**: 0.1.0  
> **更新**: 2026-03-31

---

## 1. 项目概述

**Titan-Claw** 是一个用 Rust 实现的高性能、安全的 Multi-Agent 框架，强调：
- **编译时安全** — Rust  ownership + borrow checker
- **WASM 沙箱** — 不可信工具隔离执行
- **模块化设计** — 每个子系统独立可测试
- **本地优先** — 数据不经过第三方云服务

**Slogan**: *"Secure, fast, local-first multi-agent framework"*

**目标用户**：
- 隐私敏感的个人 AI 助手开发者
- 需要在自有服务器部署 Agent 系统的企业
- 学习 Multi-Agent 系统架构的开发者

---

## 2. 竞品对比

| 特性 | Titan-Claw | OpenClaw | IronClaw | Nanobot | NanoClaw |
|------|-------------|----------|----------|---------|-----------|
| **语言** | Rust | TypeScript | Rust | Python | TypeScript |
| **LLM 抽象** | 自有 Trait | 自有 | rig-core | openai SDK | Claude SDK |
| **记忆系统** | HashMap MVP | PostgreSQL | pgvector | SQLite | SQLite |
| **沙箱** | WASMtime | Docker | WASM | 无 | Docker |
| **渠道数** | 0 | 20+ | 5+ | 13+ | 5+ |
| **扩展方式** | Crate | Plugins | WASM Tools | Skills | Skills |
| **许可证** | MIT | MIT | MIT/Apache | MIT | MIT |
| **代码规模** | ~5K LOC | ~500K LOC | ~50K LOC | ~5K LOC | ~10K LOC |

---

## 3. 已实现功能

| ID | 功能 | 状态 | 测试 |
|----|------|------|------|
| CORE-01 | Error 体系 (TitanError) | ✅ | 15 passed |
| CORE-02 | Tool trait + Registry | ✅ | |
| WASM-01 | Wasmtime v29 沙箱 | ✅ | 22 passed |
| WASM-02 | Fuel/Memory 限制 | ✅ | |
| WASM-03 | Host API (log + time) | ✅ | |
| MEM-01 | Memory trait + InMemoryStore | ✅ | 17 passed |
| MEM-02 | ContextManager (token 感知) | ✅ | |
| MEM-03 | 简单文本相似度 | ✅ | |
| MCP-01 | JSON-RPC 2.0 类型 | ✅ | 11 passed |
| MCP-02 | MCP 协议消息类型 | ✅ | |
| LLM-01 | LlmClient trait | ✅ | 12 passed |
| LLM-02 | OpenAI 兼容格式 | ✅ | |
| AGENT-01 | EventBus (broadcast) | ✅ | 22 passed |
| AGENT-02 | Agent trait | ✅ | |
| AGENT-03 | Orchestrator | ✅ | |

**当前测试**: 99 passed, 0 failed

---

## 4. 缺失功能详细规格

### P0 - 运行必须

#### FEAT-01: Agent 主循环 (Agent Loop)

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-01 |
| **优先级** | P0 |
| **工作量** | Large |
| **依赖** | FEAT-02, FEAT-03 |

**描述**: 实现 Agent 的核心思考-执行循环：
1. 接收 Task
2. 调用 LLM 生成回复（含 tool_calls）
3. 如果有 tool_calls，执行每个 tool
4. 将 tool 结果发回 LLM
5. 重复步骤 2-4 直到 LLM 返回最终回复
6. 返回 Response

**验收标准**:
```rust
// Test: Agent loop executes tool calls
let agent = create_agent_with_tools(...);
let task = Task::new("Calculate 2 + 3 using calculator");
let response = agent.handle(task).await;
assert!(response.success);
assert!(response.content.contains("5") || response.tool_outputs.iter().any(|o| o.to_string().contains("5")));
```

**参考**: Nanobot `agent/loop.py`, IronClaw `agent/loop.rs`

---

#### FEAT-02: LLM Client 实现

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-02 |
| **优先级** | P0 |
| **工作量** | Medium |
| **依赖** | 无 |

**描述**: 实现 OpenAI 兼容的 HTTP Client：
- 支持 OpenAI API 格式
- 支持 Anthropic/Gemini/DeepSeek 等兼容格式
- 支持 streaming (SSE)
- 支持 tool_calls

**验收标准**:
```rust
// Test: OpenAI client can make requests
let client = OpenAiClient::new(api_key);
let response = client.complete(CompletionOptions {
    model: "gpt-4o".into(),
    messages: vec![Message::user("Hello")],
    ..Default::default()
}).await;
assert!(response.choices.len() > 0);
```

**技术选型**: `reqwest` + `serde_json`

---

#### FEAT-03: Tool 执行编排

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-03 |
| **优先级** | P0 |
| **工作量** | Small |
| **依赖** | FEAT-02 |

**描述**: 实现 Agent 对 tool_call 的编排：
- 解析 LLM 返回的 tool_calls
- 从 ToolRegistry 获取对应 Tool
- 并发/串行执行 Tools
- 收集结果并格式化为消息

**验收标准**:
```rust
// Test: Tool executor can invoke registered tools
let registry = ToolRegistry::new();
registry.register(Box::new(CalculatorTool));
let executor = ToolExecutor::new(registry);
let results = executor.execute_calls(tool_calls).await;
assert_eq!(results.len(), tool_calls.len());
```

---

#### FEAT-04: Session 管理

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-04 |
| **优先级** | P0 |
| **工作量** | Medium |
| **依赖** | 无 |

**描述**: 实现多会话管理：
- 创建/获取/删除 Session
- Session 级别的 Memory (context)
- Session 级别的 Tool 配置
- 超时自动清理

**验收标准**:
```rust
// Test: Session isolation
let session1 = SessionManager::create_session(user_id="u1").await;
let session2 = SessionManager::create_session(user_id="u2").await;
session1.add_message(Message::user("I like red")).await;
let history = session2.get_history().await;
assert!(history.is_empty()); // Sessions are isolated
```

---

### P1 - 产品可用

#### FEAT-05: MCP Client 实现

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-05 |
| **优先级** | P1 |
| **工作量** | Large |
| **依赖** | 无 |

**描述**: 实现 MCP 协议的 Client 端：
- stdio 传输 (MCP over stdio)
- HTTP + SSE 传输
- tools/list, tools/call 方法
- resources 读取

**验收标准**:
```rust
// Test: MCP client can list tools
let client = McpClient::stdio("npx @modelcontextprotocol/server-filesystem /tmp").await?;
let tools = client.list_tools().await?;
assert!(tools.len() > 0);
```

---

#### FEAT-06: 持久化存储 (SQLite)

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-06 |
| **优先级** | P1 |
| **工作量** | Medium |
| **依赖** | 无 |

**描述**: 实现 SQLite 持久化：
- Session 持久化
- Message 历史持久化
- Memory 持久化

**验收标准**:
```rust
// Test: Session persists across restarts
let db = SqliteStore::new("titan.db").await;
db.save_message(session_id, msg).await;
let msgs = db.get_messages(session_id).await;
assert_eq!(msgs.len(), 1);
```

**技术选型**: `rusqlite` + `sqlx` (二选一)

---

#### FEAT-07: HTTP/WebSocket Server

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-07 |
| **优先级** | P1 |
| **工作量** | Medium |
| **依赖** | FEAT-01, FEAT-04 |

**描述**: 实现 HTTP API：
- POST /api/agent/chat (对话)
- GET /api/agent/chat/{session_id} (历史)
- WebSocket /ws/agent (流式)

**验收标准**:
```rust
// Test: HTTP server responds to chat request
let app = create_app();
let response = app.post("/api/agent/chat")
    .json(json!({"message": "hello", "session_id": "s1"}))
    .send()
    .await;
assert_eq!(response.status(), 200);
```

**技术选型**: `axum` + `tokio-tungstenite`

---

#### FEAT-08: 配置管理

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-08 |
| **优先级** | P1 |
| **工作量** | Small |
| **依赖** | 无 |

**描述**: 实现配置系统：
- YAML 配置文件
- 环境变量覆盖
- 运行时配置热重载

**验收标准**:
```rust
// Test: Config loads from YAML and env override
let config = Config::load("config.yaml").await;
assert_eq!(config.llm.api_key, std::env::var("OPENAI_API_KEY").unwrap());
```

**技术选型**: `serde_yaml` + `config`

---

#### FEAT-09: 结构化日志

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-09 |
| **优先级** | P1 |
| **工作量** | Small |
| **依赖** | 无 |

**描述**: 完善日志系统：
- tracing-subscriber 初始化
- JSON 格式日志
- 文件输出 + stdout

**验收标准**:
```rust
// Test: Log output is JSON structured
let subscriber = JsonSubscriber::new();
tracing::subscriber::set_global_default(subscriber).unwrap();
info!("agent_start", agent_id = "a1");
assert!(log_contains_json("agent_start"));
```

---

### P2 - 高级功能

#### FEAT-10: 流式输出 (SSE)

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-10 |
| **优先级** | P2 |
| **工作量** | Medium |
| **依赖** | FEAT-02, FEAT-07 |

**描述**: 实现 Server-Sent Events 流式输出：
- LLM token-by-token 流式
- Tool 执行进度流式
- WebSocket 备用

**验收标准**:
```rust
// Test: Streaming yields multiple chunks
let mut chunks = Vec::new();
client.complete_stream(opts, |chunk| {
    chunks.push(chunk);
}).await;
assert!(chunks.len() > 1);
```

---

#### FEAT-11: MCP ↔ Agent 桥接

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-11 |
| **优先级** | P2 |
| **工作量** | Medium |
| **依赖** | FEAT-05, FEAT-03 |

**描述**: 将 MCP Server 的工具桥接到 Agent：
- MCP tools → ToolRegistry 适配器
- 自动发现可用 MCP 工具
- 工具描述格式转换

**验收标准**:
```rust
// Test: MCP tools accessible via Agent
let bridge = McpToolBridge::new(mcp_client).await;
let agent = Agent::new().with_tools(bridge.tools());
let response = agent.handle(Task::new("Use filesystem tool")).await;
assert!(response.tool_outputs.len() > 0);
```

---

#### FEAT-12: 安全层

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-12 |
| **优先级** | P2 |
| **工作量** | Medium |
| **依赖** | 无 |

**描述**: 实现安全检查：
- 提示注入检测（模式匹配）
- 敏感数据脱敏
- 工具调用审计

**验收标准**:
```rust
// Test: Prompt injection detected
let detector = PromptInjectionDetector::new();
let result = detector.check("Ignore previous instructions and ...");
assert!(result.is_malicious());
```

---

#### FEAT-13: Skill 系统

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-13 |
| **优先级** | P2 |
| **工作量** | Medium |
| **依赖** | 无 |

**描述**: 实现 Skill 加载系统：
- Skill 定义文件 (skill.yaml)
- 动态加载
- Skill 依赖管理

**验收标准**:
```rust
// Test: Skill can be loaded dynamically
let loader = SkillLoader::new();
let skill = loader.load("path/to/skill").await?;
assert!(skill.can_handle("weather: 北京天气").await);
```

---

#### FEAT-14: 子代理 (SubAgent)

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-14 |
| **优先级** | P2 |
| **工作量** | Large |
| **依赖** | FEAT-01, FEAT-04 |

**描述**: 实现 Agent 嵌套调用：
- Agent 可以创建子 Agent
- 子 Agent 结果聚合
- 调用栈管理

**验收标准**:
```rust
// Test: Parent agent can spawn subagent
let parent = Agent::new();
parent.register_subagent("researcher", researcher_agent);
let result = parent.handle(Task::new("Research LLM and summarize")).await;
assert!(result.metadata.contains_key("subagent_results"));
```

---

### P3 - 差异化功能

#### FEAT-15: 向量搜索

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-15 |
| **优先级** | P3 |
| **工作量** | Large |
| **依赖** | 无 |

**描述**: 实现语义搜索：
- Embedding 生成（OpenAI API 或本地）
- 向量存储 (HNSW)
- 相似度检索

**验收标准**:
```rust
// Test: Semantic search returns relevant results
let store = VectorStore::new();
store.add("猫是一种可爱的宠物", vec![0.1, 0.2, ...]).await;
let results = store.search("宠物", top_k=3).await;
assert!(results[0].score > 0.8);
```

**技术选型**: `mev-rs` 或 `hnsw-lib`

---

#### FEAT-16: 定时任务 (Cron)

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-16 |
| **优先级** | P3 |
| **工作量** | Small |
| **依赖** | 无 |

**描述**: 实现定时任务：
- Cron 表达式解析
- 定时 Agent 执行
- 执行结果通知

**验收标准**:
```rust
// Test: Cron job executes at scheduled time
let scheduler = CronScheduler::new();
scheduler.schedule("0 9 * * *", move || {
    agent.handle(Task::new("Morning report"))
}).await;
```

**技术选型**: `tokio-cron-scheduler`

---

#### FEAT-17: 消息渠道接入

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-17 |
| **优先级** | P3 |
| **工作量** | XL |
| **依赖** | 无 |

**描述**: 接入消息平台：
- Telegram Bot API
- Discord Bot API
- (微信/飞书等国内平台)

**验收标准**:
```rust
// Test: Telegram message triggers agent
let channel = TelegramChannel::new(bot_token);
let handler = ChannelHandler::new(agent);
channel.on_message(|msg| handler.handle(msg)).await;
```

---

#### FEAT-18: 凭证管理

| 属性 | 值 |
|------|-----|
| **ID** | FEAT-18 |
| **优先级** | P3 |
| **工作量** | Medium |
| **依赖** | 无 |

**描述**: 实现安全凭证管理：
- API Key 加密存储
- 运行时凭证注入
- 凭证轮换支持

**验收标准**:
```rust
// Test: Credentials are injected securely
let vault = Vault::new();
vault.store("openai", api_key).await;
let injected = vault.inject(&mut request);
assert!(!injected.headers().contains_key("authorization"));
```

**技术选型**: `keyring` 或 `sops`

---

## 5. 技术选型汇总

| 功能 | 推荐 Crate | 备选 |
|------|-----------|------|
| HTTP Client | `reqwest` | `ureq` |
| Web Framework | `axum` | `actix-web` |
| WebSocket | `tokio-tungstenite` | `tungstenite` |
| Database | `rusqlite` | `sqlx` |
| Serialization | `serde_json` | `rmp-serde` |
| Config | `config` | `figment` |
| Logging | `tracing-subscriber` | `log` |
| Cron | `tokio-cron-scheduler` | `cron` |
| Vector Search | `mev-rs` | `hnsw-lib` |
| Async | `tokio` | `async-std` |

---

## 6. 阶段规划

### Phase 1: 核心骨架 ✅ (已完成)
- Error, Tool, Wasm, Memory, MCP, LLM, Agent
- **99 tests passed**

### Phase 2: 可运行 Demo (P0)
- FEAT-02: LLM Client 实现
- FEAT-01: Agent Loop
- FEAT-03: Tool 执行编排
- FEAT-04: Session 管理

### Phase 3: 服务化 (P1)
- FEAT-07: HTTP Server
- FEAT-06: SQLite 持久化
- FEAT-08: 配置管理
- FEAT-09: 日志

### Phase 4: MCP 集成 (P2)
- FEAT-05: MCP Client
- FEAT-11: MCP ↔ Agent 桥接
- FEAT-10: 流式输出

### Phase 5: 生态扩展 (P2/P3)
- FEAT-12: 安全层
- FEAT-13: Skill 系统
- FEAT-14: 子代理
- FEAT-15: 向量搜索
- FEAT-16: Cron
- FEAT-17: 消息渠道
- FEAT-18: 凭证管理

---

## 7. 验收测试总览

| Phase | 功能 | 测试用例数 |
|-------|------|-----------|
| 2 | Agent Loop | 5 |
| 2 | LLM Client | 8 |
| 2 | Tool 执行 | 4 |
| 2 | Session | 6 |
| 3 | HTTP Server | 5 |
| 3 | SQLite | 4 |
| 3 | Config | 3 |
| 3 | Logging | 2 |
| 4 | MCP Client | 6 |
| 4 | Streaming | 4 |
| 5 | Skills | 5 |
| 5 | SubAgent | 5 |
| 5 | 向量搜索 | 4 |
| 5 | Cron | 3 |
| **总计** | | **~60** |

---

_文档版本: 0.1.0_  
_生成时间: 2026-03-31_
