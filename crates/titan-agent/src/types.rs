//! Core types for the agent system: Task, Response, AgentId, etc.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Unique identifier for a task.
pub type TaskId = String;

/// Unique identifier for an agent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentId(pub String);

impl AgentId {
    /// Create a new agent ID.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Get the ID as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Generate a random agent ID.
    pub fn random() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for AgentId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl From<String> for AgentId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

/// The role an agent plays in the system.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AgentRole {
    /// General-purpose agent.
    General,
    /// Retrieval agent: searches memory and tools for information.
    Retriever,
    /// Summarizer agent: condenses information into concise output.
    Summarizer,
    /// Custom role with a name.
    Custom(String),
}

impl fmt::Display for AgentRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentRole::General => write!(f, "general"),
            AgentRole::Retriever => write!(f, "retriever"),
            AgentRole::Summarizer => write!(f, "summarizer"),
            AgentRole::Custom(name) => write!(f, "{}", name),
        }
    }
}

/// Priority level for tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TaskPriority {
    /// Low priority.
    Low = 0,
    /// Normal priority (default).
    Normal = 1,
    /// High priority.
    High = 2,
}

impl Default for TaskPriority {
    fn default() -> Self {
        TaskPriority::Normal
    }
}

/// A task to be dispatched to an agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    /// Unique task identifier.
    pub id: TaskId,
    /// The prompt / instruction for the agent.
    pub content: String,
    /// Target agent ID (if None, orchestrator decides).
    pub target_agent: Option<AgentId>,
    /// Target agent role (if None, any agent can pick it up).
    pub target_role: Option<AgentRole>,
    /// Task priority.
    pub priority: TaskPriority,
    /// Parent task ID (for multi-step workflows).
    pub parent_id: Option<TaskId>,
    /// Metadata attached to the task.
    pub metadata: serde_json::Value,
}

impl Task {
    /// Create a new task with a random ID.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.into(),
            target_agent: None,
            target_role: None,
            priority: TaskPriority::default(),
            parent_id: None,
            metadata: serde_json::Value::Null,
        }
    }

    /// Create a task targeting a specific agent.
    pub fn for_agent(agent_id: impl Into<AgentId>, content: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.into(),
            target_agent: Some(agent_id.into()),
            target_role: None,
            priority: TaskPriority::default(),
            parent_id: None,
            metadata: serde_json::Value::Null,
        }
    }

    /// Create a task targeting a specific role.
    pub fn for_role(role: AgentRole, content: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.into(),
            target_agent: None,
            target_role: Some(role),
            priority: TaskPriority::default(),
            parent_id: None,
            metadata: serde_json::Value::Null,
        }
    }

    /// Set task priority.
    pub fn with_priority(mut self, priority: TaskPriority) -> Self {
        self.priority = priority;
        self
    }

    /// Set parent task ID.
    pub fn with_parent(mut self, parent_id: impl Into<String>) -> Self {
        self.parent_id = Some(parent_id.into());
        self
    }

    /// Attach metadata.
    pub fn with_metadata(mut self, key: &str, value: impl Into<serde_json::Value>) -> Self {
        if self.metadata.is_null() {
            self.metadata = serde_json::json!({});
        }
        self.metadata[key] = value.into();
        self
    }
}

/// A response produced by an agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    /// The task ID this response corresponds to.
    pub task_id: TaskId,
    /// The agent that produced this response.
    pub agent_id: AgentId,
    /// The response content.
    pub content: String,
    /// Whether the task was completed successfully.
    pub success: bool,
    /// Error message if the task failed.
    pub error: Option<String>,
    /// Tool outputs produced during execution.
    pub tool_outputs: Vec<serde_json::Value>,
    /// Metadata (e.g., tokens used, latency).
    pub metadata: serde_json::Value,
}

impl Response {
    /// Create a successful response.
    pub fn ok(task_id: impl Into<String>, agent_id: impl Into<AgentId>, content: impl Into<String>) -> Self {
        Self {
            task_id: task_id.into(),
            agent_id: agent_id.into(),
            content: content.into(),
            success: true,
            error: None,
            tool_outputs: Vec::new(),
            metadata: serde_json::Value::Null,
        }
    }

    /// Create a failure response.
    pub fn err(
        task_id: impl Into<String>,
        agent_id: impl Into<AgentId>,
        error: impl Into<String>,
    ) -> Self {
        Self {
            task_id: task_id.into(),
            agent_id: agent_id.into(),
            content: String::new(),
            success: false,
            error: Some(error.into()),
            tool_outputs: Vec::new(),
            metadata: serde_json::Value::Null,
        }
    }

    /// Add a tool output to the response.
    pub fn with_tool_output(mut self, output: serde_json::Value) -> Self {
        self.tool_outputs.push(output);
        self
    }

    /// Attach metadata.
    pub fn with_metadata(mut self, key: &str, value: impl Into<serde_json::Value>) -> Self {
        if self.metadata.is_null() {
            self.metadata = serde_json::json!({});
        }
        self.metadata[key] = value.into();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_id() {
        let id = AgentId::new("test-agent");
        assert_eq!(id.as_str(), "test-agent");
        assert_eq!(format!("{}", id), "test-agent");
    }

    #[test]
    fn test_agent_id_from_str() {
        let id: AgentId = "hello".into();
        assert_eq!(id.as_str(), "hello");
    }

    #[test]
    fn test_agent_role_display() {
        assert_eq!(format!("{}", AgentRole::General), "general");
        assert_eq!(format!("{}", AgentRole::Retriever), "retriever");
        assert_eq!(format!("{}", AgentRole::Summarizer), "summarizer");
        assert_eq!(format!("{}", AgentRole::Custom(String::from("coder"))), "coder");
    }

    #[test]
    fn test_task_creation() {
        let task = Task::new("Do something");
        assert!(!task.id.is_empty());
        assert_eq!(task.content, "Do something");
        assert!(task.target_agent.is_none());
        assert!(task.target_role.is_none());
        assert_eq!(task.priority, TaskPriority::Normal);
    }

    #[test]
    fn test_task_for_agent() {
        let task = Task::for_agent("agent-1", "Search for X");
        assert_eq!(task.target_agent.as_ref().unwrap().as_str(), "agent-1");
        assert_eq!(task.content, "Search for X");
    }

    #[test]
    fn test_task_for_role() {
        let task = Task::for_role(AgentRole::Retriever, "Find info");
        assert_eq!(task.target_role.as_ref().unwrap(), &AgentRole::Retriever);
    }

    #[test]
    fn test_task_builder_methods() {
        let task = Task::new("Task")
            .with_priority(TaskPriority::High)
            .with_parent("parent-1")
            .with_metadata("key1", "value1");

        assert_eq!(task.priority, TaskPriority::High);
        assert_eq!(task.parent_id.as_deref(), Some("parent-1"));
        assert_eq!(task.metadata["key1"], "value1");
    }

    #[test]
    fn test_response_ok() {
        let resp = Response::ok("task-1", "agent-1", "Done!");
        assert!(resp.success);
        assert_eq!(resp.content, "Done!");
        assert!(resp.error.is_none());
    }

    #[test]
    fn test_response_err() {
        let resp = Response::err("task-1", "agent-1", "Something failed");
        assert!(!resp.success);
        assert_eq!(resp.error.as_deref(), Some("Something failed"));
    }

    #[test]
    fn test_response_with_tool_output() {
        let resp = Response::ok("task-1", "agent-1", "Result")
            .with_tool_output(serde_json::json!({"tool": "search", "result": 42}));

        assert_eq!(resp.tool_outputs.len(), 1);
        assert_eq!(resp.tool_outputs[0]["tool"], "search");
    }

    #[test]
    fn test_priority_ordering() {
        assert!(TaskPriority::High > TaskPriority::Normal);
        assert!(TaskPriority::Normal > TaskPriority::Low);
    }
}
