use chrono::{DateTime, Local};
use clap::{Parser, Subcommand};
use colored::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Parser)]
#[command(name = "skillvault", version, about = "Cross-platform skill sync for AI coding assistants")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan all skill locations and show counts
    Scan {
        /// Show individual skills per location
        #[arg(short, long)]
        verbose: bool,
    },
    /// Show differences between skill locations
    Diff,
    /// Sync skills bidirectionally (newest wins)
    Sync {
        /// Preview changes without applying
        #[arg(long)]
        dry_run: bool,
        /// Source location to sync FROM (name from scan output)
        #[arg(long, requires = "to")]
        from: Option<String>,
        /// Target location to sync TO (name from scan output)
        #[arg(long, requires = "from")]
        to: Option<String>,
    },
    /// Diff and sync MCP server configs between Claude Code and Codex
    Mcp {
        #[command(subcommand)]
        action: McpAction,
    },
    /// One-command overview: scan + diff + mcp diff
    Status,
    /// Deep skill health audit (frontmatter, tokens, code detection)
    Doctor {
        /// Fix auto-fixable issues (missing frontmatter)
        #[arg(long)]
        fix: bool,
    },
}

#[derive(Subcommand)]
enum McpAction {
    /// Show MCP config differences between Claude and Codex
    Diff,
    /// Sync MCP servers from Claude to Codex (append missing)
    Sync {
        /// Preview changes without applying
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Clone)]
struct SkillEntry {
    path: PathBuf,
    hash: String,
    modified: SystemTime,
    has_frontmatter: bool,
    // Doctor fields
    has_name: bool,
    has_description: bool,
    line_count: usize,
    token_estimate: usize, // chars / 4 rough estimate
    has_code_blocks: bool,  // bash/python code in skill = Jesse violation
    has_executable_code: bool, // for/if/while/curl in code blocks
}

#[derive(Debug)]
struct SkillLocation {
    name: String,
    path: PathBuf,
    skills: BTreeMap<String, SkillEntry>,
}

fn discover_locations() -> Vec<SkillLocation> {
    let home = dirs::home_dir().expect("Cannot find home directory");
    let cwd = std::env::current_dir().unwrap_or_default();

    let candidates: Vec<(String, PathBuf)> = vec![
        ("claude-project".into(), cwd.join(".claude/skills")),
        ("claude-global".into(), home.join(".claude/skills")),
        ("codex".into(), home.join(".codex/skills")),
        ("cursor".into(), home.join(".cursor/skills")),
        ("windsurf".into(), home.join(".windsurf/skills")),
    ];

    // Check for config file with extra paths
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

fn shellexpand(path: &str, home: &Path) -> String {
    if path.starts_with("~/") {
        home.join(&path[2..]).to_string_lossy().to_string()
    } else {
        path.to_string()
    }
}

fn scan_directory(dir: &Path) -> BTreeMap<String, SkillEntry> {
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

        // Skip hidden dirs and common non-skill dirs
        if name.starts_with('.') || name == "node_modules" || name == "__pycache__" {
            continue;
        }

        // Look for SKILL.md or skill.md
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
        let has_frontmatter = content.starts_with("---\n")
            && content[4..].contains("\n---");

        // Extract frontmatter fields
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

        // Detect code blocks and executable code (Jesse violation)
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

fn format_time(t: SystemTime) -> String {
    let dt: DateTime<Local> = t.into();
    dt.format("%Y-%m-%d %H:%M").to_string()
}

fn cmd_scan(verbose: bool) {
    let locations = discover_locations();

    if locations.is_empty() {
        println!("{}", "No skill locations found.".red());
        return;
    }

    println!(
        "{}",
        "┌─ SKILLVAULT SCAN ─────────────────────────────┐"
            .bold()
            .cyan()
    );

    let mut total_unique: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for loc in &locations {
        let invalid_count = loc
            .skills
            .values()
            .filter(|s| !s.has_frontmatter)
            .count();
        let status = if invalid_count > 0 {
            format!(" ({} invalid)", invalid_count).yellow().to_string()
        } else {
            " \u{2713}".green().to_string()
        };

        println!(
            "\u{2502} {:<18} {:>4} skills{}",
            loc.name.bold(),
            loc.skills.len().to_string().white().bold(),
            status
        );
        println!(
            "\u{2502}   {}",
            loc.path.display().to_string().dimmed()
        );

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
                    "\u{2502}     {} {} {}",
                    fm,
                    name,
                    format_time(entry.modified).dimmed()
                );
            }
        }
    }

    println!("\u{2502}");
    println!(
        "\u{2502} {} unique skills across {} locations",
        total_unique.len().to_string().white().bold(),
        locations.len().to_string().white().bold()
    );
    println!(
        "{}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
            .bold()
            .cyan()
    );
}

fn cmd_diff() {
    let locations = discover_locations();

    if locations.len() < 2 {
        println!(
            "{}",
            "Need at least 2 skill locations to diff.".yellow()
        );
        return;
    }

    // Collect all unique skill names
    let mut all_skills: BTreeMap<String, BTreeMap<String, &SkillEntry>> = BTreeMap::new();
    for loc in &locations {
        for (name, entry) in &loc.skills {
            all_skills
                .entry(name.clone())
                .or_default()
                .insert(loc.name.clone(), entry);
        }
    }

    let loc_names: Vec<&str> = locations.iter().map(|l| l.name.as_str()).collect();

    let mut missing_count = 0;
    let mut diverged_count = 0;
    let mut synced_count = 0;

    println!(
        "{}",
        "\u{250c}\u{2500} SKILLVAULT DIFF \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}"
            .bold()
            .cyan()
    );

    let mut diff_items: Vec<String> = Vec::new();

    for (skill_name, locations_map) in &all_skills {
        let present_in: Vec<&str> = locations_map.keys().map(|s| s.as_str()).collect();
        let missing_from: Vec<&&str> = loc_names
            .iter()
            .filter(|n| !present_in.contains(*n))
            .collect();

        if !missing_from.is_empty() {
            missing_count += 1;
            let missing_str = missing_from
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            diff_items.push(format!(
                "\u{2502}   {} {} \u{2192} missing from {}",
                "\u{25b3}".yellow(),
                skill_name.bold(),
                missing_str.red()
            ));
        } else {
            // Present everywhere - check content
            let hashes: Vec<&str> = locations_map.values().map(|e| e.hash.as_str()).collect();
            if hashes.windows(2).all(|w| w[0] == w[1]) {
                synced_count += 1;
            } else {
                diverged_count += 1;
                let mut entries: Vec<(&String, &&SkillEntry)> = locations_map.iter().collect();
                entries.sort_by(|a, b| b.1.modified.cmp(&a.1.modified));
                diff_items.push(format!(
                    "\u{2502}   {} {} content differs (newest: {})",
                    "\u{2260}".red(),
                    skill_name.bold(),
                    entries[0].0.green()
                ));
            }
        }
    }

    if diff_items.is_empty() {
        println!("\u{2502} {}", "All skills are in sync!".green().bold());
    } else {
        for item in &diff_items {
            println!("{}", item);
        }
    }

    println!("\u{2502}");
    println!(
        "\u{2502} {} synced  {} missing  {} diverged",
        synced_count.to_string().green().bold(),
        missing_count.to_string().yellow().bold(),
        diverged_count.to_string().red().bold(),
    );
    println!(
        "{}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
            .bold()
            .cyan()
    );
}

fn cmd_sync(dry_run: bool, from: Option<String>, to: Option<String>) {
    let locations = discover_locations();

    if locations.len() < 2 {
        println!(
            "{}",
            "Need at least 2 skill locations to sync.".yellow()
        );
        return;
    }

    let directional = from.is_some() && to.is_some();

    // Collect all unique skill names with their entries per location
    let mut all_skills: BTreeMap<String, BTreeMap<String, &SkillEntry>> = BTreeMap::new();
    let mut loc_paths: BTreeMap<String, &Path> = BTreeMap::new();

    for loc in &locations {
        loc_paths.insert(loc.name.clone(), &loc.path);
        for (name, entry) in &loc.skills {
            all_skills
                .entry(name.clone())
                .or_default()
                .insert(loc.name.clone(), entry);
        }
    }

    let loc_names: Vec<String> = locations.iter().map(|l| l.name.clone()).collect();

    // Validate --from and --to
    if directional {
        let from_name = from.as_ref().unwrap();
        let to_name = to.as_ref().unwrap();
        if !loc_names.contains(from_name) {
            eprintln!("{} Unknown location: {}", "Error:".red(), from_name);
            eprintln!("Available: {}", loc_names.join(", "));
            return;
        }
        if !loc_names.contains(to_name) {
            eprintln!("{} Unknown location: {}", "Error:".red(), to_name);
            eprintln!("Available: {}", loc_names.join(", "));
            return;
        }
    }

    let header = if dry_run { "DRY RUN" } else { "SYNC" };
    println!(
        "{}",
        format!(
            "\u{250c}\u{2500} SKILLVAULT {} \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}",
            header
        )
        .bold()
        .cyan()
    );

    let mut copy_count = 0;
    let mut update_count = 0;
    let mut skip_count = 0;

    for (skill_name, locations_map) in &all_skills {
        if directional {
            let from_name = from.as_ref().unwrap();
            let to_name = to.as_ref().unwrap();

            if let Some(source_entry) = locations_map.get(from_name.as_str()) {
                let to_path = loc_paths[to_name.as_str()];
                let target_dir = to_path.join(skill_name);

                if let Some(target_entry) = locations_map.get(to_name.as_str()) {
                    if target_entry.hash == source_entry.hash {
                        skip_count += 1;
                        continue;
                    }
                    println!(
                        "\u{2502} {} {} \u{2192} {} (update)",
                        "\u{2192}".cyan(),
                        skill_name.bold(),
                        to_name
                    );
                    update_count += 1;
                } else {
                    println!(
                        "\u{2502} {} {} \u{2192} {} (new)",
                        "+".green(),
                        skill_name.bold(),
                        to_name
                    );
                    copy_count += 1;
                }

                if !dry_run {
                    copy_skill_dir(&source_entry.path, &target_dir);
                }
            }
        } else {
            // Bidirectional: newest wins
            let mut entries: Vec<(&String, &&SkillEntry)> = locations_map.iter().collect();
            entries.sort_by(|a, b| b.1.modified.cmp(&a.1.modified));
            let (newest_loc, newest_entry) = entries[0];

            for loc_name in &loc_names {
                if loc_name == newest_loc {
                    continue;
                }

                let target_path = loc_paths[loc_name.as_str()];
                let target_dir = target_path.join(skill_name);

                match locations_map.get(loc_name.as_str()) {
                    None => {
                        println!(
                            "\u{2502} {} {} {} \u{2192} {}",
                            "+".green(),
                            skill_name.bold(),
                            newest_loc.dimmed(),
                            loc_name.cyan()
                        );
                        copy_count += 1;
                        if !dry_run {
                            copy_skill_dir(&newest_entry.path, &target_dir);
                        }
                    }
                    Some(existing) => {
                        if existing.hash != newest_entry.hash
                            && newest_entry.modified > existing.modified
                        {
                            println!(
                                "\u{2502} {} {} {} \u{2192} {} (newer)",
                                "\u{2191}".cyan(),
                                skill_name.bold(),
                                newest_loc.dimmed(),
                                loc_name.cyan()
                            );
                            update_count += 1;
                            if !dry_run {
                                copy_skill_dir(&newest_entry.path, &target_dir);
                            }
                        } else {
                            skip_count += 1;
                        }
                    }
                }
            }
        }
    }

    let mode = if dry_run {
        "[DRY RUN]".yellow().bold()
    } else {
        "[DONE]".green().bold()
    };

    println!("\u{2502}");
    println!(
        "\u{2502} {} {} copied  {} updated  {} unchanged",
        mode,
        copy_count.to_string().green().bold(),
        update_count.to_string().cyan().bold(),
        skip_count.to_string().dimmed()
    );

    if dry_run && (copy_count > 0 || update_count > 0) {
        println!(
            "\u{2502} {}",
            "Run without --dry-run to apply changes.".yellow()
        );
    }

    println!(
        "{}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
            .bold()
            .cyan()
    );
}

fn copy_skill_dir(source: &Path, target: &Path) {
    copy_dir_recursive(source, target);
}

fn copy_dir_recursive(source: &Path, target: &Path) {
    if let Err(e) = fs::create_dir_all(target) {
        eprintln!("  Failed to create {}: {}", target.display(), e);
        return;
    }

    let entries = match fs::read_dir(source) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("  Failed to read {}: {}", source.display(), e);
            return;
        }
    };

    for entry in entries.flatten() {
        let src = entry.path();

        // C3 fix: skip symlinks to prevent path traversal
        if let Ok(meta) = fs::symlink_metadata(&src) {
            if meta.file_type().is_symlink() {
                eprintln!("  Skipping symlink: {}", src.display());
                continue;
            }
        }

        let filename = match src.file_name() {
            Some(f) => f,
            None => continue,
        };
        let dst = target.join(filename);

        if src.is_dir() {
            // C2 fix: recurse into subdirectories
            copy_dir_recursive(&src, &dst);
        } else if src.is_file() {
            if let Err(e) = fs::copy(&src, &dst) {
                eprintln!("  Failed to copy {}: {}", src.display(), e);
            }
        }
    }
}

// ── MCP Config Types ──────────────────────────────────────────────

#[derive(Debug)]
struct McpEntry {
    name: String,
    command: String, // normalized: "command args..." or "url"
}

fn load_claude_mcp() -> BTreeMap<String, McpEntry> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let mcp_path = cwd.join(".mcp.json");
    let mut entries = BTreeMap::new();

    if !mcp_path.exists() {
        return entries;
    }

    let content = match fs::read_to_string(&mcp_path) {
        Ok(c) => c,
        Err(_) => return entries,
    };

    let parsed: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(_) => return entries,
    };

    if let Some(servers) = parsed.get("mcpServers").and_then(|v| v.as_object()) {
        for (name, config) in servers {
            let cmd = if let Some(url) = config.get("url").and_then(|v| v.as_str()) {
                format!("http: {}", url)
            } else {
                let command = config
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let args = config
                    .get("args")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                format!("{} {}", command, args).trim().to_string()
            };

            entries.insert(
                name.clone(),
                McpEntry {
                    name: name.clone(),
                    command: cmd,
                    },
            );
        }
    }

    entries
}

fn load_codex_mcp() -> BTreeMap<String, McpEntry> {
    let home = dirs::home_dir().expect("Cannot find home directory");
    let config_path = home.join(".codex/config.toml");
    let mut entries = BTreeMap::new();

    if !config_path.exists() {
        return entries;
    }

    let content = match fs::read_to_string(&config_path) {
        Ok(c) => c,
        Err(_) => return entries,
    };

    let parsed: toml::Value = match content.parse() {
        Ok(v) => v,
        Err(_) => return entries,
    };

    if let Some(servers) = parsed.get("mcp_servers").and_then(|v| v.as_table()) {
        for (name, config) in servers {
            let cmd = if let Some(url) = config.get("url").and_then(|v| v.as_str()) {
                format!("http: {}", url)
            } else {
                let command = config
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let args = config
                    .get("args")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                format!("{} {}", command, args).trim().to_string()
            };

            entries.insert(
                name.clone(),
                McpEntry {
                    name: name.clone(),
                    command: cmd,
                    },
            );
        }
    }

    entries
}

/// Known name aliases between Claude and Codex
fn normalize_mcp_name(name: &str) -> String {
    match name {
        "superpowers-chrome" => "chrome".to_string(),
        "chrome" => "chrome".to_string(),
        "mcp-agent-mail" => "mcp_agent_mail".to_string(),
        "mcp_agent_mail" => "mcp_agent_mail".to_string(),
        _ => name.to_string(),
    }
}

fn cmd_mcp_diff() {
    let claude = load_claude_mcp();
    let codex = load_codex_mcp();

    println!(
        "{}",
        "\u{250c}\u{2500} MCP CONFIG DIFF \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}"
            .bold()
            .cyan()
    );

    println!(
        "\u{2502} Claude: {} servers  (.mcp.json)",
        claude.len().to_string().white().bold()
    );
    println!(
        "\u{2502} Codex:  {} servers  (~/.codex/config.toml)",
        codex.len().to_string().white().bold()
    );
    println!("\u{2502}");

    // Build normalized lookup
    let claude_normalized: BTreeMap<String, &McpEntry> = claude
        .values()
        .map(|e| (normalize_mcp_name(&e.name), e))
        .collect();
    let codex_normalized: BTreeMap<String, &McpEntry> = codex
        .values()
        .map(|e| (normalize_mcp_name(&e.name), e))
        .collect();

    let mut synced = 0;
    let mut claude_only = Vec::new();
    let mut codex_only = Vec::new();
    let mut name_mismatch = Vec::new();

    // Check Claude servers against Codex
    for (norm_name, c_entry) in &claude_normalized {
        if let Some(x_entry) = codex_normalized.get(norm_name) {
            if c_entry.name != x_entry.name {
                name_mismatch.push(format!(
                    "\u{2502}   {} {} (claude: {}, codex: {})",
                    "\u{2194}".yellow(),
                    norm_name.bold(),
                    c_entry.name.cyan(),
                    x_entry.name.cyan()
                ));
            }
            synced += 1;
        } else {
            claude_only.push(format!(
                "\u{2502}   {} {} {}",
                "+".green(),
                c_entry.name.bold(),
                c_entry.command.dimmed()
            ));
        }
    }

    // Check Codex servers not in Claude
    for (norm_name, x_entry) in &codex_normalized {
        if !claude_normalized.contains_key(norm_name) {
            codex_only.push(format!(
                "\u{2502}   {} {} {}",
                "+".blue(),
                x_entry.name.bold(),
                x_entry.command.dimmed()
            ));
        }
    }

    if !name_mismatch.is_empty() {
        println!("\u{2502} {} Name mismatches:", "\u{26a0}".yellow());
        for item in &name_mismatch {
            println!("{}", item);
        }
        println!("\u{2502}");
    }

    if !claude_only.is_empty() {
        println!(
            "\u{2502} {} Only in Claude (missing from Codex):",
            "\u{25b6}".green()
        );
        for item in &claude_only {
            println!("{}", item);
        }
        println!("\u{2502}");
    }

    if !codex_only.is_empty() {
        println!(
            "\u{2502} {} Only in Codex (missing from Claude):",
            "\u{25c0}".blue()
        );
        for item in &codex_only {
            println!("{}", item);
        }
        println!("\u{2502}");
    }

    if claude_only.is_empty() && codex_only.is_empty() && name_mismatch.is_empty() {
        println!("\u{2502} {}", "All MCP servers in sync!".green().bold());
        println!("\u{2502}");
    }

    println!(
        "\u{2502} {} synced  {} claude-only  {} codex-only  {} name-mismatched",
        synced.to_string().green().bold(),
        claude_only.len().to_string().yellow().bold(),
        codex_only.len().to_string().blue().bold(),
        name_mismatch.len().to_string().yellow().bold(),
    );
    println!(
        "{}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
            .bold()
            .cyan()
    );
}

fn cmd_mcp_sync(dry_run: bool) {
    let _claude = load_claude_mcp();
    let codex = load_codex_mcp();

    let home = dirs::home_dir().expect("Cannot find home directory");
    let config_path = home.join(".codex/config.toml");

    // Find Claude servers missing from Codex (by normalized name)
    let codex_normalized: BTreeMap<String, &McpEntry> = codex
        .values()
        .map(|e| (normalize_mcp_name(&e.name), e))
        .collect();

    let header = if dry_run { "MCP DRY RUN" } else { "MCP SYNC" };
    println!(
        "{}",
        format!(
            "\u{250c}\u{2500} SKILLVAULT {} \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}",
            header
        )
        .bold()
        .cyan()
    );
    println!(
        "\u{2502} {} Claude \u{2192} Codex",
        "Direction:".dimmed()
    );
    println!("\u{2502}");

    // Read existing TOML to append
    let existing_toml = fs::read_to_string(&config_path).unwrap_or_default();
    let mut appendix = String::new();
    let mut add_count = 0;
    let mut skip_count = 0;

    // Read Claude's .mcp.json raw for accurate conversion
    let cwd = std::env::current_dir().unwrap_or_default();
    let mcp_json_path = cwd.join(".mcp.json");
    let mcp_raw: serde_json::Value = fs::read_to_string(&mcp_json_path)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or(serde_json::Value::Null);

    let servers = mcp_raw
        .get("mcpServers")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    for (name, config) in &servers {
        let norm = normalize_mcp_name(name);
        if codex_normalized.contains_key(&norm) {
            skip_count += 1;
            continue;
        }

        // Convert to TOML format using toml crate for safe serialization
        let mut table = toml::Table::new();

        if let Some(url) = config.get("url").and_then(|v| v.as_str()) {
            table.insert("url".into(), toml::Value::String(url.to_string()));
        }
        if let Some(cmd) = config.get("command").and_then(|v| v.as_str()) {
            table.insert("command".into(), toml::Value::String(cmd.to_string()));
        }
        if let Some(args) = config.get("args").and_then(|v| v.as_array()) {
            let toml_args: Vec<toml::Value> = args
                .iter()
                .filter_map(|v| v.as_str())
                .map(|s| toml::Value::String(s.to_string()))
                .collect();
            table.insert("args".into(), toml::Value::Array(toml_args));
        }
        if let Some(env) = config.get("env").and_then(|v| v.as_object()) {
            let mut env_table = toml::Table::new();
            for (k, v) in env {
                if let Some(val) = v.as_str() {
                    env_table.insert(k.clone(), toml::Value::String(val.to_string()));
                }
            }
            if !env_table.is_empty() {
                table.insert("env".into(), toml::Value::Table(env_table));
            }
        }
        if let Some(headers) = config.get("headers").and_then(|v| v.as_object()) {
            let mut h_table = toml::Table::new();
            for (k, v) in headers {
                if let Some(val) = v.as_str() {
                    h_table.insert(k.clone(), toml::Value::String(val.to_string()));
                }
            }
            if !h_table.is_empty() {
                table.insert("headers".into(), toml::Value::Table(h_table));
            }
        }

        let toml_block = format!(
            "\n[mcp_servers.{}]\n{}",
            name,
            toml::to_string(&table).unwrap_or_default()
        );

        println!(
            "\u{2502} {} {} \u{2192} codex",
            "+".green(),
            name.bold()
        );
        appendix.push_str(&toml_block);
        add_count += 1;
    }

    if add_count > 0 && !dry_run {
        let mut full = existing_toml;
        full.push_str(&appendix);
        if let Err(e) = fs::write(&config_path, &full) {
            eprintln!("  Failed to write {}: {}", config_path.display(), e);
        }
    }

    let mode = if dry_run {
        "[DRY RUN]".yellow().bold()
    } else {
        "[DONE]".green().bold()
    };

    println!("\u{2502}");
    println!(
        "\u{2502} {} {} added  {} already synced",
        mode,
        add_count.to_string().green().bold(),
        skip_count.to_string().dimmed()
    );

    if dry_run && add_count > 0 {
        println!(
            "\u{2502} {}",
            "Run without --dry-run to apply changes.".yellow()
        );
    }

    println!(
        "{}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
            .bold()
            .cyan()
    );
}

fn cmd_doctor(fix: bool) {
    let locations = discover_locations();

    if locations.is_empty() {
        println!("{}", "No skill locations found.".red());
        return;
    }

    println!(
        "{}",
        "\u{250c}\u{2500} SKILLVAULT DOCTOR \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}"
            .bold()
            .cyan()
    );

    // Dedupe skills by name (check first location only for health)
    let primary = &locations[0];
    let mut issues_critical = Vec::new();
    let mut issues_warning = Vec::new();
    let mut issues_info = Vec::new();
    let mut fixed_count = 0;

    for (name, entry) in &primary.skills {
        // Critical: missing frontmatter
        if !entry.has_frontmatter {
            if fix {
                // Auto-fix: add minimal frontmatter
                let skill_file = if entry.path.join("SKILL.md").exists() {
                    entry.path.join("SKILL.md")
                } else {
                    entry.path.join("skill.md")
                };
                if let Ok(content) = fs::read_to_string(&skill_file) {
                    // Extract first non-heading line for description
                    let desc = content
                        .lines()
                        .find(|l| !l.starts_with('#') && !l.is_empty())
                        .unwrap_or("TODO: add description")
                        .trim();
                    let new_content = format!(
                        "---\nname: {}\ndescription: {}\n---\n\n{}",
                        name, desc, content
                    );
                    if fs::write(&skill_file, new_content).is_ok() {
                        fixed_count += 1;
                        issues_info.push(format!(
                            "\u{2502}   {} {} frontmatter added",
                            "\u{2713}".green(),
                            name.bold()
                        ));
                        continue;
                    }
                }
            }
            issues_critical.push(format!(
                "\u{2502}   {} {} missing frontmatter (---)",
                "\u{2717}".red(),
                name.bold()
            ));
            continue;
        }

        // Critical: missing name field
        if !entry.has_name {
            issues_critical.push(format!(
                "\u{2502}   {} {} missing 'name:' in frontmatter",
                "\u{2717}".red(),
                name.bold()
            ));
        }

        // Critical: missing description
        if !entry.has_description {
            issues_critical.push(format!(
                "\u{2502}   {} {} missing 'description:' in frontmatter",
                "\u{2717}".red(),
                name.bold()
            ));
        }

        // Warning: executable code in skill (Jesse violation)
        if entry.has_executable_code {
            issues_warning.push(format!(
                "\u{2502}   {} {} has executable code in code blocks (Jesse violation)",
                "\u{26a0}".yellow(),
                name.bold()
            ));
        }

        // Warning: skill too long (>150 lines)
        if entry.line_count > 150 {
            issues_warning.push(format!(
                "\u{2502}   {} {} {} lines (target: <100)",
                "\u{26a0}".yellow(),
                name.bold(),
                entry.line_count
            ));
        }

        // Warning: high token cost (>1500 tokens)
        if entry.token_estimate > 1500 {
            issues_warning.push(format!(
                "\u{2502}   {} {} ~{} tokens (target: <1500)",
                "\u{26a0}".yellow(),
                name.bold(),
                entry.token_estimate
            ));
        }

        // Info: has code blocks but not executable
        if entry.has_code_blocks && !entry.has_executable_code {
            issues_info.push(format!(
                "\u{2502}   {} {} has code blocks (review for Jesse compliance)",
                "i".dimmed(),
                name.dimmed()
            ));
        }
    }

    // Print results by severity
    if !issues_critical.is_empty() {
        println!("\u{2502}");
        println!(
            "\u{2502} {} Critical ({}):",
            "\u{2717}".red(),
            issues_critical.len()
        );
        for item in &issues_critical {
            println!("{}", item);
        }
    }

    if !issues_warning.is_empty() {
        println!("\u{2502}");
        println!(
            "\u{2502} {} Warnings ({}):",
            "\u{26a0}".yellow(),
            issues_warning.len()
        );
        for item in &issues_warning {
            println!("{}", item);
        }
    }

    // Summary
    let total = primary.skills.len();
    let healthy = total - issues_critical.len();

    println!("\u{2502}");
    println!(
        "\u{2502} {}/{} healthy  {} critical  {} warnings",
        healthy.to_string().green().bold(),
        total,
        issues_critical.len().to_string().red().bold(),
        issues_warning.len().to_string().yellow().bold(),
    );

    if fixed_count > 0 {
        println!(
            "\u{2502} {} {} issues auto-fixed",
            "\u{2713}".green(),
            fixed_count
        );
    }

    if !issues_critical.is_empty() && !fix {
        println!(
            "\u{2502} {}",
            "Run with --fix to auto-fix frontmatter issues.".yellow()
        );
    }

    // Token budget summary
    let total_tokens: usize = primary.skills.values().map(|s| s.token_estimate).sum();
    let avg_tokens = if total > 0 { total_tokens / total } else { 0 };
    println!(
        "\u{2502} Token budget: {} total  {} avg/skill",
        total_tokens.to_string().white().bold(),
        avg_tokens.to_string().white().bold()
    );

    println!(
        "{}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
            .bold()
            .cyan()
    );

    // Exit with non-zero if issues found
    if !issues_critical.is_empty() {
        std::process::exit(1);
    }
}

fn cmd_status() {
    // Run scan (compact), diff (compact), and mcp diff (compact) in one output
    let locations = discover_locations();

    println!(
        "{}",
        "\u{250c}\u{2500} SKILLVAULT STATUS \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}"
            .bold()
            .cyan()
    );

    if locations.is_empty() {
        println!("\u{2502} {}", "No skill locations found.".red());
        println!(
            "{}",
            "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
                .bold()
                .cyan()
        );
        return;
    }

    // Locations summary
    let mut total_unique: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for loc in &locations {
        let invalid = loc.skills.values().filter(|s| !s.has_frontmatter).count();
        let mark = if invalid > 0 {
            format!("({} invalid)", invalid).yellow().to_string()
        } else {
            "\u{2713}".green().to_string()
        };
        println!(
            "\u{2502} {:<16} {:>3} skills {}",
            loc.name.bold(),
            loc.skills.len(),
            mark
        );
        for name in loc.skills.keys() {
            total_unique.entry(name.clone()).or_default().push(loc.name.clone());
        }
    }

    // Diff summary (compact)
    if locations.len() >= 2 {
        let mut all_skills: BTreeMap<String, BTreeMap<String, &SkillEntry>> = BTreeMap::new();
        for loc in &locations {
            for (name, entry) in &loc.skills {
                all_skills.entry(name.clone()).or_default().insert(loc.name.clone(), entry);
            }
        }
        let loc_names: Vec<&str> = locations.iter().map(|l| l.name.as_str()).collect();

        let mut missing = 0;
        let mut diverged = 0;
        let mut synced = 0;

        for (_skill_name, locations_map) in &all_skills {
            let present_in: Vec<&str> = locations_map.keys().map(|s| s.as_str()).collect();
            let is_missing = loc_names.iter().any(|n| !present_in.contains(n));
            if is_missing {
                missing += 1;
            } else {
                let hashes: Vec<&str> = locations_map.values().map(|e| e.hash.as_str()).collect();
                if hashes.windows(2).all(|w| w[0] == w[1]) {
                    synced += 1;
                } else {
                    diverged += 1;
                }
            }
        }

        println!("\u{2502}");
        let sync_icon = if missing == 0 && diverged == 0 {
            "\u{2713}".green()
        } else {
            "\u{26a0}".yellow()
        };
        println!(
            "\u{2502} Skills: {} {} synced  {} missing  {} diverged",
            sync_icon,
            synced.to_string().green(),
            missing.to_string().yellow(),
            diverged.to_string().red(),
        );
    }

    // MCP summary (compact)
    let claude_mcp = load_claude_mcp();
    let codex_mcp = load_codex_mcp();

    if !claude_mcp.is_empty() || !codex_mcp.is_empty() {
        let claude_norm: BTreeMap<String, &McpEntry> = claude_mcp
            .values()
            .map(|e| (normalize_mcp_name(&e.name), e))
            .collect();
        let codex_norm: BTreeMap<String, &McpEntry> = codex_mcp
            .values()
            .map(|e| (normalize_mcp_name(&e.name), e))
            .collect();

        let mut mcp_synced = 0;
        let mut mcp_claude_only = 0;
        let mut mcp_codex_only = 0;

        for norm_name in claude_norm.keys() {
            if codex_norm.contains_key(norm_name) {
                mcp_synced += 1;
            } else {
                mcp_claude_only += 1;
            }
        }
        for norm_name in codex_norm.keys() {
            if !claude_norm.contains_key(norm_name) {
                mcp_codex_only += 1;
            }
        }

        let mcp_icon = if mcp_claude_only == 0 && mcp_codex_only == 0 {
            "\u{2713}".green()
        } else {
            "\u{26a0}".yellow()
        };
        println!(
            "\u{2502} MCP:    {} {} synced  {} claude-only  {} codex-only",
            mcp_icon,
            mcp_synced.to_string().green(),
            mcp_claude_only.to_string().yellow(),
            mcp_codex_only.to_string().blue(),
        );
    }

    // Health summary
    let primary = &locations[0];
    let no_frontmatter = primary.skills.values().filter(|s| !s.has_frontmatter).count();
    let exec_code = primary.skills.values().filter(|s| s.has_executable_code).count();
    let oversized = primary.skills.values().filter(|s| s.line_count > 150).count();

    let health_issues = no_frontmatter + exec_code + oversized;
    let health_icon = if health_issues == 0 {
        "\u{2713}".green()
    } else {
        "\u{26a0}".yellow()
    };
    println!(
        "\u{2502} Health: {} {} skills  {} issues (run 'doctor' for details)",
        health_icon,
        primary.skills.len().to_string().white().bold(),
        health_issues.to_string().yellow(),
    );

    println!(
        "{}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}"
            .bold()
            .cyan()
    );
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Scan { verbose } => cmd_scan(verbose),
        Commands::Diff => cmd_diff(),
        Commands::Sync { dry_run, from, to } => cmd_sync(dry_run, from, to),
        Commands::Mcp { action } => match action {
            McpAction::Diff => cmd_mcp_diff(),
            McpAction::Sync { dry_run } => cmd_mcp_sync(dry_run),
        },
        Commands::Status => cmd_status(),
        Commands::Doctor { fix } => cmd_doctor(fix),
    }
}
