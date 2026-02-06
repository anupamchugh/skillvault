use colored::*;
use std::fs;
use std::path::Path;

const EXAMPLE_SKILL: &str = r#"---
name: example
description: An example skill to get started with skillvault
---

# Example Skill

This is a starter skill. Replace this content with instructions for your AI coding assistant.

## What to include

- Clear description of when to use this skill
- Step-by-step guidance in natural language
- Any constraints or rules the assistant should follow

## Tips

- Keep skills under 150 lines and ~1500 tokens
- Use prose, not executable code
- One skill per concern — keep them focused
"#;

pub fn cmd_init() {
    let cwd = std::env::current_dir().unwrap_or_default();
    let skills_dir = cwd.join(".claude/skills");

    if skills_dir.exists() {
        // Check if any skills exist
        let has_skills = fs::read_dir(&skills_dir)
            .map(|entries| entries.flatten().any(|e| e.path().is_dir()))
            .unwrap_or(false);

        if has_skills {
            println!(
                "{} Skills directory already exists with skills at {}",
                "\u{2713}".green(),
                skills_dir.display().to_string().dimmed()
            );
            println!("  Run {} to check health.", "skillvault doctor".cyan());
            return;
        }
    }

    // Create the directory structure
    let example_dir = skills_dir.join("example");
    if let Err(e) = fs::create_dir_all(&example_dir) {
        eprintln!(
            "{} Failed to create {}: {}",
            "\u{2717}".red(),
            example_dir.display(),
            e
        );
        std::process::exit(1);
    }

    // Write the example skill
    let skill_path = example_dir.join("SKILL.md");
    if let Err(e) = fs::write(&skill_path, EXAMPLE_SKILL) {
        eprintln!(
            "{} Failed to write {}: {}",
            "\u{2717}".red(),
            skill_path.display(),
            e
        );
        std::process::exit(1);
    }

    println!(
        "{} Created {}",
        "\u{2713}".green(),
        skills_dir.display().to_string().bold()
    );
    println!(
        "  {} {}",
        "\u{2514}\u{2500}".dimmed(),
        "example/SKILL.md".cyan()
    );
    println!();

    // Suggest next steps
    println!("{}", "Next steps:".bold());
    println!(
        "  1. {} {}",
        "Edit:".dimmed(),
        ".claude/skills/example/SKILL.md"
    );
    println!(
        "  2. {} {}",
        "Check:".dimmed(),
        "skillvault doctor"
    );
    println!(
        "  3. {} {}",
        "Sync:".dimmed(),
        "skillvault sync --dry-run"
    );

    // Check if .gitignore needs updating
    let gitignore = cwd.join(".gitignore");
    if gitignore.exists() {
        if let Ok(content) = fs::read_to_string(&gitignore) {
            if !content.contains(".claude/skills") {
                println!();
                println!(
                    "  {} Add to .gitignore if skills are personal:",
                    "Tip:".yellow()
                );
                println!("  echo '.claude/skills/' >> .gitignore");
            }
        }
    }
}

/// Check if a path looks like it has skillvault initialized
#[allow(dead_code)]
pub fn is_initialized(path: &Path) -> bool {
    path.join(".claude/skills").exists()
}
