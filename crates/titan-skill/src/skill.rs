use serde::{Deserialize, Serialize};

/// 工具定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    /// 工具名称
    pub name: String,
    /// 工具描述
    pub description: String,
    /// 工具参数 schema (JSON Schema 格式)
    pub parameters: Option<serde_json::Value>,
}

/// Skill 结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    /// Skill 名称
    pub name: String,
    /// Skill 描述
    pub description: String,
    /// 触发词列表
    pub triggers: Vec<String>,
    /// 工具列表
    pub tools: Vec<ToolDefinition>,
    /// 系统提示词列表
    pub prompts: Vec<String>,
}

impl Skill {
    /// 创建一个新的 Skill
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            triggers: Vec::new(),
            tools: Vec::new(),
            prompts: Vec::new(),
        }
    }

    /// 添加触发词
    pub fn with_trigger(mut self, trigger: impl Into<String>) -> Self {
        self.triggers.push(trigger.into());
        self
    }

    /// 添加多个触发词
    pub fn with_triggers(mut self, triggers: Vec<String>) -> Self {
        self.triggers.extend(triggers);
        self
    }

    /// 添加工具
    pub fn with_tool(mut self, tool: ToolDefinition) -> Self {
        self.tools.push(tool);
        self
    }

    /// 添加提示词
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompts.push(prompt.into());
        self
    }
}

/// Skill 匹配结果
#[derive(Debug, Clone)]
pub struct SkillMatch {
    /// 匹配的 skill
    pub skill: Skill,
    /// 置信度 (0.0 - 1.0)
    pub confidence: f64,
}

impl SkillMatch {
    pub fn new(skill: Skill, confidence: f64) -> Self {
        Self {
            skill,
            confidence: confidence.clamp(0.0, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_creation() {
        let skill = Skill::new("weather", "Weather skill")
            .with_trigger("天气")
            .with_trigger("查询天气")
            .with_tool(ToolDefinition {
                name: "get_weather".to_string(),
                description: "Get weather info".to_string(),
                parameters: None,
            })
            .with_prompt("You are a weather assistant.");

        assert_eq!(skill.name, "weather");
        assert_eq!(skill.description, "Weather skill");
        assert_eq!(skill.triggers.len(), 2);
        assert_eq!(skill.tools.len(), 1);
        assert_eq!(skill.prompts.len(), 1);
    }

    #[test]
    fn test_skill_match_confidence() {
        let match_result = SkillMatch::new(
            Skill::new("test", "test"),
            1.5, // should be clamped to 1.0
        );
        assert!(match_result.confidence <= 1.0);
    }
}