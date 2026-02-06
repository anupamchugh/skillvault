use crate::mcp::{load_claude_mcp, load_codex_mcp, normalize_mcp_name};
use crate::scan::discover_locations;
use crate::types::SkillEntry;
use crate::util::{box_bottom, box_top, BOX_V};
use colored::*;
use std::collections::BTreeMap;

pub fn cmd_status() {
    let locations = discover_locations();

    println!("{}", box_top("SKILLVAULT STATUS").bold().cyan());

    if locations.is_empty() {
        println!("{} {}", BOX_V, "No skill locations found.".red());
        println!("{}", box_bottom().bold().cyan());
        return;
    }

    let mut total_unique: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for loc in &locations {
        let invalid = loc.skills.values().filter(|s| !s.has_frontmatter).count();
        let mark = if invalid > 0 {
            format!("({} invalid)", invalid).yellow().to_string()
        } else {
            "\u{2713}".green().to_string()
        };
        println!(
            "{} {:<16} {:>3} skills {}",
            BOX_V,
            loc.name.bold(),
            loc.skills.len(),
            mark
        );
        for name in loc.skills.keys() {
            total_unique
                .entry(name.clone())
                .or_default()
                .push(loc.name.clone());
        }
    }

    // Diff summary
    if locations.len() >= 2 {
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

        println!("{}", BOX_V);
        let sync_icon = if missing == 0 && diverged == 0 {
            "\u{2713}".green()
        } else {
            "\u{26a0}".yellow()
        };
        println!(
            "{} Skills: {} {} synced  {} missing  {} diverged",
            BOX_V,
            sync_icon,
            synced.to_string().green(),
            missing.to_string().yellow(),
            diverged.to_string().red(),
        );
    }

    // MCP summary
    let claude_mcp = load_claude_mcp();
    let codex_mcp = load_codex_mcp();

    if !claude_mcp.is_empty() || !codex_mcp.is_empty() {
        let claude_norm: BTreeMap<String, _> = claude_mcp
            .values()
            .map(|e| (normalize_mcp_name(&e.name), e))
            .collect();
        let codex_norm: BTreeMap<String, _> = codex_mcp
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
            "{} MCP:    {} {} synced  {} claude-only  {} codex-only",
            BOX_V,
            mcp_icon,
            mcp_synced.to_string().green(),
            mcp_claude_only.to_string().yellow(),
            mcp_codex_only.to_string().blue(),
        );
    }

    // Health summary with aggregate score
    let primary = &locations[0];
    let total = primary.skills.len();
    let aggregate_score = if total > 0 {
        let sum: u32 = primary.skills.values().map(|s| s.score() as u32).sum();
        (sum / total as u32) as u8
    } else {
        0
    };

    let health_issues = primary
        .skills
        .values()
        .filter(|s| !s.has_frontmatter || s.has_executable_code || s.line_count > 150)
        .count();

    let score_display = if aggregate_score >= 80 {
        format!("{}/100", aggregate_score).green().bold()
    } else if aggregate_score >= 60 {
        format!("{}/100", aggregate_score).yellow().bold()
    } else {
        format!("{}/100", aggregate_score).red().bold()
    };

    println!(
        "{} Health: {} {} skills  {} issues  score: {}",
        BOX_V,
        if health_issues == 0 {
            "\u{2713}".green()
        } else {
            "\u{26a0}".yellow()
        },
        total.to_string().white().bold(),
        health_issues.to_string().yellow(),
        score_display,
    );

    println!("{}", box_bottom().bold().cyan());
}
