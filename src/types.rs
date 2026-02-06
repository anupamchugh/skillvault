use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct SkillEntry {
    pub path: PathBuf,
    pub hash: String,
    pub modified: SystemTime,
    pub has_frontmatter: bool,
    pub has_name: bool,
    pub has_description: bool,
    pub line_count: usize,
    pub token_estimate: usize,
    #[allow(dead_code)]
    pub has_code_blocks: bool,
    pub has_executable_code: bool,
}

impl SkillEntry {
    /// Score a skill 0-100 based on quality signals
    pub fn score(&self) -> u8 {
        let mut s: u8 = 0;
        if self.has_frontmatter {
            s += 25;
        }
        if self.has_name {
            s += 15;
        }
        if self.has_description {
            s += 15;
        }
        if !self.has_executable_code {
            s += 15;
        }
        if self.line_count <= 150 {
            s += 15;
        }
        if self.token_estimate <= 1500 {
            s += 15;
        }
        s
    }
}

#[derive(Debug)]
pub struct SkillLocation {
    pub name: String,
    pub path: PathBuf,
    pub skills: BTreeMap<String, SkillEntry>,
}

#[derive(Debug)]
pub struct McpEntry {
    pub name: String,
    pub command: String,
}
