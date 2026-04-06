# Titan-Claw Phase 2: 可运行 Demo 任务清单

## P0 功能 (必须)

### FEAT-02: LLM Client 实现
- [ ] 实现 OpenAiClient (reqwest HTTP 调用)
- [ ] 实现 completion 方法（非流式）
- [ ] 实现 completion_stream 方法（SSE 流式）
- [ ] 实现 tool_calls 解析
- [ ] 实现 list_models 方法
- [ ] 添加测试用例 (8+ tests)
- [ ] cargo test 全绿

### FEAT-01: Agent 主循环
- [ ] 在 titan-agent 创建 agent_loop.rs
- [ ] 实现 AgentLoop::run() 核心循环
- [ ] LLM 调用 → 解析 tool_calls → 执行 → 回传
- [ ] 最大迭代次数保护（防止无限循环）
- [ ] 添加集成测试
- [ ] cargo test 全绿

### FEAT-03: Tool 执行编排
- [ ] 创建 ToolExecutor
- [ ] 实现 execute_calls(tool_calls) 方法
- [ ] 并发执行支持
- [ ] 结果格式化
- [ ] 添加测试用例 (4+ tests)
- [ ] cargo test 全绿

### FEAT-04: Session 管理
- [ ] 创建 titan-session crate
- [ ] 实现 Session 结构
- [ ] 实现 SessionManager
- [ ] 消息历史存储
- [ ] 超时清理
- [ ] 添加测试用例 (6+ tests)
- [ ] cargo test 全绿

## P1 功能 (服务端化)

### FEAT-07: HTTP Server
- [ ] 创建 titan-server crate
- [ ] 实现 /api/agent/chat 端点
- [ ] 实现 /api/agent/chat/{session_id} 端点
- [ ] WebSocket /ws/agent 流式
- [ ] 集成 Agent + Session

### FEAT-06: SQLite 持久化
- [ ] 添加 rusqlite 依赖
- [ ] 实现 SessionStore trait
- [ ] SQLiteSessionStore 实现
- [ ] Message 持久化

### FEAT-08: 配置管理
- [ ] 创建 Config 结构
- [ ] YAML 配置加载
- [ ] 环境变量覆盖
- [ ] LLM/DB/Server 配置

### FEAT-09: 结构化日志
- [ ] tracing-subscriber 初始化
- [ ] JSON 格式输出
- [ ] 文件 + stdout 双输出

---

## 执行策略

1. 每个 FEAT 作为一个子代理任务
2. 先写测试，再实现代码（TDD）
3. 确保 `cargo test` 全绿后再开始下一个
4. 更新本文件 checkbox 状态
