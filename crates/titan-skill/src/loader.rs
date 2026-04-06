use crate::skill::Skill;
use anyhow::{Context, Result};
use std::path::Path;
use thiserror::Error;

/// Skill 加载错误
#[derive(Error, Debug)]
pub enum LoadError {
    #[error("Failed to read file: {0}")]
    ReadError(#[from] std::io::Error),
    #[error("Failed to parse YAML: {0}")]
    ParseError(#[from] serde_yaml::Error),
    #[error("Invalid skill format: {0}")]
    InvalidFormat(String),
    #[error("Skill name is required")]
    MissingName,
    #[error("Skill description is required")]
    MissingDescription,
}

/// Skill 加载器
#[derive(Debug, Default)]
pub struct SkillLoader;

impl SkillLoader {
    /// 从 YAML 文件加载单个 skill
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Skill> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read skill file: {}", path.display()))?;
        
        let skill: Skill = serde_yaml::from_str(&content)
            .with_context(|| format!("Failed to parse skill YAML: {}", path.display()))?;
        
        Self::validate_skill(&skill)?;
        Ok(skill)
    }

    /// 从目录加载所有 skills
    pub fn load_from_dir<P: AsRef<Path>>(dir: P) -> Result<Vec<Skill>> {
        let dir = dir.as_ref();
        let mut skills = Vec::new();
        
        // 检查目录是否存在
        if !dir.exists() {
            return Ok(skills);
        }

        // 查找所有 skill.yaml 文件
        Self::collect_skills(dir, &mut skills)?;
        
        Ok(skills)
    }

    /// 递归查找目录中的 skill.yaml 文件
    fn collect_skills(dir: &Path, skills: &mut Vec<Skill>) -> Result<()> {
        let entries = std::fs::read_dir(dir)
            .with_context(|| format!("Failed to read directory: {}", dir.display()))?;

        for entry in entries.flatten() {
            let path = entry.path();
            
            if path.is_dir() {
                // 递归处理子目录
                Self::collect_skills(&path, skills)?;
            } else if path.file_name().map(|n| n == "skill.yaml").unwrap_or(false) {
                // 找到 skill.yaml 文件，加载它
                match Self::load_from_file(&path) {
                    Ok(skill) => skills.push(skill),
                    Err(e) => {
                        eprintln!("Warning: Failed to load skill from {}: {}", path.display(), e);
                    }
                }
            }
        }

        Ok(())
    }

    /// 验证 skill 格式
    fn validate_skill(skill: &Skill) -> Result<(), LoadError> {
        if skill.name.is_empty() {
            return Err(LoadError::MissingName);
        }
        if skill.description.is_empty() {
            return Err(LoadError::MissingDescription);
        }
        Ok(())
    }
}

/// Skill 匹配器
#[derive(Debug)]
pub struct SkillMatcher;

impl SkillMatcher {
    /// 根据用户输入匹配最相关的 skill
    /// 返回匹配结果列表，按置信度降序排列
    pub fn match_skill(input: &str, skills: &[Skill]) -> Vec<crate::skill::SkillMatch> {
        let input_lower = input.to_lowercase();
        let mut matches: Vec<crate::skill::SkillMatch> = skills
            .iter()
            .filter_map(|skill| {
                let confidence = Self::calculate_confidence(&input_lower, skill);
                if confidence > 0.0 {
                    Some(crate::skill::SkillMatch::new(skill.clone(), confidence))
                } else {
                    None
                }
            })
            .collect();

        // 按置信度降序排序
        matches.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());
        matches
    }

    /// 计算输入与 skill 的匹配置信度
    fn calculate_confidence(input: &str, skill: &Skill) -> f64 {
        // 检查触发词匹配
        let trigger_match = skill.triggers.iter()
            .map(|t| {
                let trigger_lower = t.to_lowercase();
                if input.contains(&trigger_lower) {
                    // 完全包含触发词，高置信度
                    1.0
                } else {
                    // 触发词在输入中作为单词出现
                    let input_words: Vec<String> = input.split_whitespace().map(|s| s.to_string()).collect();
                    if input_words.iter().any(|w| w.contains(&trigger_lower) || trigger_lower.contains(w)) {
                        0.8
                    } else {
                        0.0
                    }
                }
            })
            .fold(0.0_f64, |acc: f64, m: f64| acc.max(m));

        // 如果有触发词匹配，返回触发词置信度
        if trigger_match > 0.0 {
            return trigger_match;
        }

        // 检查 description 中的关键词匹配
        let desc_lower = skill.description.to_lowercase();
        let desc_words: Vec<String> = desc_words(&desc_lower);
        let input_words: Vec<String> = input_words(&input);
        
        let mut matched = 0;
        for word in &input_words {
            if word.len() < 2 {
                continue;
            }
            if desc_words.iter().any(|dw| dw.contains(word) || word.contains(dw)) {
                matched += 1;
            }
        }

        if !input_words.is_empty() {
            (matched as f64) / (input_words.len() as f64) * 0.5
        } else {
            0.0
        }
    }
}

/// 简单的分词函数
fn desc_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

fn input_words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_test_skill_yaml(dir: &Path, name: &str, triggers: &[&str]) -> std::io::Result<()> {
        let yaml_content = format!(
            r#"name: {}
description: Test skill
triggers:
{}
tools: []
prompts: []
"#,
            name,
            triggers.iter().map(|t| format!("  - {}", t)).collect::<Vec<_>>().join("\n")
        );
        std::fs::write(dir.join("skill.yaml"), yaml_content)?;
        Ok(())
    }

    #[test]
    fn test_load_from_file() {
        let temp_dir = TempDir::new().unwrap();
        create_test_skill_yaml(temp_dir.path(), "test_skill", &["test", "hello"]).unwrap();
        
        let skill = SkillLoader::load_from_file(temp_dir.path().join("skill.yaml")).unwrap();
        assert_eq!(skill.name, "test_skill");
        assert_eq!(skill.triggers.len(), 2);
    }

    #[test]
    fn test_load_from_dir() {
        let temp_dir = TempDir::new().unwrap();
        
        // 创建子目录
        let skill1_dir = temp_dir.path().join("skill1");
        std::fs::create_dir(&skill1_dir).unwrap();
        create_test_skill_yaml(&skill1_dir, "skill1", &["trigger1"]).unwrap();
        
        let skill2_dir = temp_dir.path().join("skill2");
        std::fs::create_dir(&skill2_dir).unwrap();
        create_test_skill_yaml(&skill2_dir, "skill2", &["trigger2"]).unwrap();
        
        let skills = SkillLoader::load_from_dir(temp_dir.path()).unwrap();
        assert_eq!(skills.len(), 2);
    }

    #[test]
    fn test_skill_matcher() {
        let skills = vec![
            Skill::new("weather", "Weather查询")
                .with_triggers(vec!["天气".to_string(), "查询天气".to_string()]),
            Skill::new("news", "News查询")
                .with_triggers(vec!["新闻".to_string()]),
        ];

        let matches = SkillMatcher::match_skill("今天天气怎么样", &skills);
        assert!(!matches.is_empty());
        assert_eq!(matches[0].skill.name, "weather");
    }
}