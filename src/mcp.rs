use crate::types::McpEntry;
use crate::util::{box_bottom, box_top, BOX_V};
use colored::*;
use std::collections::BTreeMap;
use std::fs;

pub fn load_claude_mcp() -> BTreeMap<String, McpEntry> {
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

pub fn load_codex_mcp() -> BTreeMap<String, McpEntry> {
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

pub fn normalize_mcp_name(name: &str) -> String {
    match name {
        "superpowers-chrome" => "chrome".to_string(),
        "chrome" => "chrome".to_string(),
        "mcp-agent-mail" => "mcp_agent_mail".to_string(),
        "mcp_agent_mail" => "mcp_agent_mail".to_string(),
        _ => name.to_string(),
    }
}

pub fn cmd_mcp_diff() {
    let claude = load_claude_mcp();
    let codex = load_codex_mcp();

    println!("{}", box_top("MCP CONFIG DIFF").bold().cyan());

    println!(
        "{} Claude: {} servers  (.mcp.json)",
        BOX_V,
        claude.len().to_string().white().bold()
    );
    println!(
        "{} Codex:  {} servers  (~/.codex/config.toml)",
        BOX_V,
        codex.len().to_string().white().bold()
    );
    println!("{}", BOX_V);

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

    for (norm_name, c_entry) in &claude_normalized {
        if let Some(x_entry) = codex_normalized.get(norm_name) {
            if c_entry.name != x_entry.name {
                name_mismatch.push(format!(
                    "{}   {} {} (claude: {}, codex: {})",
                    BOX_V,
                    "\u{2194}".yellow(),
                    norm_name.bold(),
                    c_entry.name.cyan(),
                    x_entry.name.cyan()
                ));
            }
            synced += 1;
        } else {
            claude_only.push(format!(
                "{}   {} {} {}",
                BOX_V,
                "+".green(),
                c_entry.name.bold(),
                c_entry.command.dimmed()
            ));
        }
    }

    for (norm_name, x_entry) in &codex_normalized {
        if !claude_normalized.contains_key(norm_name) {
            codex_only.push(format!(
                "{}   {} {} {}",
                BOX_V,
                "+".blue(),
                x_entry.name.bold(),
                x_entry.command.dimmed()
            ));
        }
    }

    if !name_mismatch.is_empty() {
        println!("{} {} Name mismatches:", BOX_V, "\u{26a0}".yellow());
        for item in &name_mismatch {
            println!("{}", item);
        }
        println!("{}", BOX_V);
    }

    if !claude_only.is_empty() {
        println!(
            "{} {} Only in Claude (missing from Codex):",
            BOX_V,
            "\u{25b6}".green()
        );
        for item in &claude_only {
            println!("{}", item);
        }
        println!("{}", BOX_V);
    }

    if !codex_only.is_empty() {
        println!(
            "{} {} Only in Codex (missing from Claude):",
            BOX_V,
            "\u{25c0}".blue()
        );
        for item in &codex_only {
            println!("{}", item);
        }
        println!("{}", BOX_V);
    }

    if claude_only.is_empty() && codex_only.is_empty() && name_mismatch.is_empty() {
        println!("{} {}", BOX_V, "All MCP servers in sync!".green().bold());
        println!("{}", BOX_V);
    }

    println!(
        "{} {} synced  {} claude-only  {} codex-only  {} name-mismatched",
        BOX_V,
        synced.to_string().green().bold(),
        claude_only.len().to_string().yellow().bold(),
        codex_only.len().to_string().blue().bold(),
        name_mismatch.len().to_string().yellow().bold(),
    );
    println!("{}", box_bottom().bold().cyan());
}

pub fn cmd_mcp_sync(dry_run: bool) {
    let _claude = load_claude_mcp();
    let codex = load_codex_mcp();

    let home = dirs::home_dir().expect("Cannot find home directory");
    let config_path = home.join(".codex/config.toml");

    let codex_normalized: BTreeMap<String, &McpEntry> = codex
        .values()
        .map(|e| (normalize_mcp_name(&e.name), e))
        .collect();

    let header = if dry_run { "MCP DRY RUN" } else { "MCP SYNC" };
    println!("{}", box_top(&format!("SKILLVAULT {}", header)).bold().cyan());
    println!("{} {} Claude \u{2192} Codex", BOX_V, "Direction:".dimmed());
    println!("{}", BOX_V);

    let existing_toml = fs::read_to_string(&config_path).unwrap_or_default();
    let mut appendix = String::new();
    let mut add_count = 0;
    let mut skip_count = 0;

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

        println!("{} {} {} \u{2192} codex", BOX_V, "+".green(), name.bold());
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

    println!("{}", BOX_V);
    println!(
        "{} {} {} added  {} already synced",
        BOX_V,
        mode,
        add_count.to_string().green().bold(),
        skip_count.to_string().dimmed()
    );

    if dry_run && add_count > 0 {
        println!(
            "{} {}",
            BOX_V,
            "Run without --dry-run to apply changes.".yellow()
        );
    }

    println!("{}", box_bottom().bold().cyan());
}
