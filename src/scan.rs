use crate::types::{SkillEntry, SkillLocation};
use crate::util::{box_bottom, box_top, format_time, shellexpand, BOX_V};
use colored::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn discover_locations() -> Vec<SkillLocation> {
    let home = dirs::home_dir().expect("Cannot find home directory");
    let cwd = std::env::current_dir().unwrap_or_default();

    let candidates: Vec<(String, PathBuf)> = vec![
        ("claude-project".into(), cwd.join(".claude/skills")),
        ("claude-global".into(), home.join(".claude/skills")),
        ("codex".into(), home.join(".codex/skills")),
        ("cursor".into(), home.join(".cursor/skills")),
        ("windsurf".into(), home.join(".windsurf/skills")),
    ];

    let config_path = home.join(".config/skillvault/config.json");
    let mut extra_paths: Vec<(String, PathBuf)> = Vec::new();
    if config_path.exists() {
        if let Ok(content) = fs::read_to_string(&config_path) {
            if let Ok(config) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(paths) = config.get("extra_paths").and_then(|v| v.as_object()) {
                    for (name, path) in paths {
                        if let Some(p) = path.as_str() {
                            let expanded = shellexpand(p, &home);
                            extra_paths.push((name.clone(), PathBuf::from(expanded)));
                        }
                    }
                }
            }
        }
    }

    let mut locations = Vec::new();
    for (name, path) in candidates.into_iter().chain(extra_paths) {
        if path.exists() && path.is_dir() {
            let skills = scan_directory(&path);
            locations.push(SkillLocation {
                name: name.to_string(),
                path,
                skills,
            });
        }
    }
    locations
}

pub fn scan_directory(dir: &Path) -> BTreeMap<String, SkillEntry> {
    let mut skills = BTreeMap::new();

    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return skills,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let name = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };

        if name.starts_with('.') || name == "node_modules" || name == "__pycache__" {
            continue;
        }

        let skill_file = if path.join("SKILL.md").exists() {
            path.join("SKILL.md")
        } else if path.join("skill.md").exists() {
            path.join("skill.md")
        } else {
            continue;
        };

        let content = match fs::read_to_string(&skill_file) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let hash = format!("{:x}", Sha256::digest(content.as_bytes()));
        let modified = fs::metadata(&skill_file)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let has_frontmatter = content.starts_with("---\n") && content[4..].contains("\n---");

        let (has_name, has_description) = if has_frontmatter {
            let fm_end = content[4..].find("\n---").unwrap_or(0);
            let fm = &content[4..4 + fm_end];
            (
                fm.contains("\nname:") || fm.starts_with("name:"),
                fm.contains("\ndescription:") || fm.starts_with("description:"),
            )
        } else {
            (false, false)
        };

        let line_count = content.lines().count();
        let token_estimate = content.len() / 4;

        let has_code_blocks = content.contains("```bash")
            || content.contains("```python")
            || content.contains("```shell")
            || content.contains("```sh\n");
        let has_executable_code = has_code_blocks
            && (content.contains("for ") && content.contains(" in ") && content.contains("; do")
                || content.contains("if [")
                || content.contains("while ")
                || content.contains("curl ")
                || content.contains("grep -")
                || content.contains("sqlite3 "));

        skills.insert(
            name.clone(),
            SkillEntry {
                path: path.clone(),
                hash,
                modified,
                has_frontmatter,
                has_name,
                has_description,
                line_count,
                token_estimate,
                has_code_blocks,
                has_executable_code,
            },
        );
    }

    skills
}

pub fn cmd_scan(verbose: bool) {
    let locations = discover_locations();

    if locations.is_empty() {
        println!("{}", "No skill locations found.".red());
        return;
    }

    println!("{}", box_top("SKILLVAULT SCAN").bold().cyan());

    let mut total_unique: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for loc in &locations {
        let invalid_count = loc.skills.values().filter(|s| !s.has_frontmatter).count();
        let status = if invalid_count > 0 {
            format!(" ({} invalid)", invalid_count).yellow().to_string()
        } else {
            " \u{2713}".green().to_string()
        };

        println!(
            "{} {:<18} {:>4} skills{}",
            BOX_V,
            loc.name.bold(),
            loc.skills.len().to_string().white().bold(),
            status
        );
        println!("{}   {}", BOX_V, loc.path.display().to_string().dimmed());

        for skill_name in loc.skills.keys() {
            total_unique
                .entry(skill_name.clone())
                .or_default()
                .push(loc.name.clone());
        }

        if verbose {
            for (name, entry) in &loc.skills {
                let fm = if entry.has_frontmatter {
                    "\u{2713}".green()
                } else {
                    "\u{2717}".red()
                };
                println!(
                    "{}     {} {} {}",
                    BOX_V,
                    fm,
                    name,
                    format_time(entry.modified).dimmed()
                );
            }
        }
    }

    println!("{}", BOX_V);
    println!(
        "{} {} unique skills across {} locations",
        BOX_V,
        total_unique.len().to_string().white().bold(),
        locations.len().to_string().white().bold()
    );
    println!("{}", box_bottom().bold().cyan());
}
