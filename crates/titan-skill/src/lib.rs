//! Titan-Skill - Skill system for Titan-Claw
//! 
//! This crate provides the skill loading and matching functionality.

pub mod skill;
pub mod loader;

pub use skill::{Skill, ToolDefinition, SkillMatch};
pub use loader::{SkillLoader, SkillMatcher, LoadError};