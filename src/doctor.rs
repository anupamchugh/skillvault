use crate::scan::discover_locations;
use crate::util::{box_bottom, box_top, BOX_V};
use colored::*;
use std::fs;

#[derive(serde::Serialize)]
struct DoctorReport {
    total: usize,
    healthy: usize,
    score: u8,
    critical: usize,
    warnings: usize,
    fixed: usize,
    total_tokens: usize,
    avg_tokens: usize,
    skills: Vec<SkillReport>,
}

#[derive(serde::Serialize)]
struct SkillReport {
    name: String,
    score: u8,
    issues: Vec<String>,
}

pub fn cmd_doctor(fix: bool, strict: bool, json: bool) {
    let locations = discover_locations();

    if locations.is_empty() {
        if json {
            println!("{{\"error\":\"no skill locations found\"}}");
        } else {
            println!("{}", "No skill locations found.".red());
        }
        return;
    }

    let primary = &locations[0];
    let mut issues_critical = Vec::new();
    let mut issues_warning = Vec::new();
    let mut fixed_count = 0;
    let mut skill_reports: Vec<SkillReport> = Vec::new();

    for (name, entry) in &primary.skills {
        let mut skill_issues = Vec::new();

        if !entry.has_frontmatter {
            if fix {
                let skill_file = if entry.path.join("SKILL.md").exists() {
                    entry.path.join("SKILL.md")
                } else {
                    entry.path.join("skill.md")
                };
                if let Ok(content) = fs::read_to_string(&skill_file) {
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
                        continue;
                    }
                }
            }
            issues_critical.push(format!("{}: missing frontmatter (---)", name));
            skill_issues.push("missing frontmatter".into());
        } else {
            if !entry.has_name {
                issues_critical.push(format!("{}: missing 'name:' in frontmatter", name));
                skill_issues.push("missing name".into());
            }
            if !entry.has_description {
                issues_critical.push(format!("{}: missing 'description:' in frontmatter", name));
                skill_issues.push("missing description".into());
            }
        }

        if entry.has_executable_code {
            issues_warning.push(format!(
                "{}: contains executable code in code blocks (skills should be prose-only)",
                name
            ));
            skill_issues.push("executable code detected".into());
        }

        if entry.line_count > 150 {
            issues_warning.push(format!("{}: {} lines (target: <150)", name, entry.line_count));
            skill_issues.push(format!("{} lines", entry.line_count));
        }

        if entry.token_estimate > 1500 {
            issues_warning.push(format!(
                "{}: ~{} tokens (target: <1500)",
                name, entry.token_estimate
            ));
            skill_issues.push(format!("~{} tokens", entry.token_estimate));
        }

        skill_reports.push(SkillReport {
            name: name.clone(),
            score: entry.score(),
            issues: skill_issues,
        });
    }

    let total = primary.skills.len();
    let healthy = total - issues_critical.len();
    let total_tokens: usize = primary.skills.values().map(|s| s.token_estimate).sum();
    let avg_tokens = if total > 0 { total_tokens / total } else { 0 };

    // Aggregate score: average of all skill scores
    let aggregate_score = if total > 0 {
        let sum: u32 = primary.skills.values().map(|s| s.score() as u32).sum();
        (sum / total as u32) as u8
    } else {
        0
    };

    if json {
        let report = DoctorReport {
            total,
            healthy,
            score: aggregate_score,
            critical: issues_critical.len(),
            warnings: issues_warning.len(),
            fixed: fixed_count,
            total_tokens,
            avg_tokens,
            skills: skill_reports,
        };
        println!("{}", serde_json::to_string_pretty(&report).unwrap());

        // Exit codes for CI
        if !issues_critical.is_empty() {
            std::process::exit(1);
        }
        if strict && !issues_warning.is_empty() {
            std::process::exit(2);
        }
        return;
    }

    // Human-readable output
    println!("{}", box_top("SKILLVAULT DOCTOR").bold().cyan());

    // Aggregate score badge
    let score_color = if aggregate_score >= 80 {
        format!("{}/100", aggregate_score).green().bold()
    } else if aggregate_score >= 60 {
        format!("{}/100", aggregate_score).yellow().bold()
    } else {
        format!("{}/100", aggregate_score).red().bold()
    };
    println!("{} Skill Health: {}", BOX_V, score_color);
    println!("{}", BOX_V);

    // Per-skill scores (sorted worst-first)
    let mut sorted_reports = skill_reports;
    sorted_reports.sort_by(|a, b| a.score.cmp(&b.score));

    let show_count = sorted_reports.len().min(10);
    for report in sorted_reports.iter().take(show_count) {
        let bar_len = (report.score as usize) / 5;
        let bar = "\u{2588}".repeat(bar_len);
        let empty = "\u{2591}".repeat(20 - bar_len);
        let score_str = format!("{:>3}", report.score);

        let colored_bar = if report.score >= 80 {
            format!("{}{}", bar.green(), empty.dimmed())
        } else if report.score >= 60 {
            format!("{}{}", bar.yellow(), empty.dimmed())
        } else {
            format!("{}{}", bar.red(), empty.dimmed())
        };

        let issues_str = if report.issues.is_empty() {
            String::new()
        } else {
            format!(" ({})", report.issues.join(", ")).dimmed().to_string()
        };

        println!(
            "{} {} {} {}{}",
            BOX_V,
            score_str.dimmed(),
            colored_bar,
            report.name.bold(),
            issues_str
        );
    }

    if sorted_reports.len() > 10 {
        println!(
            "{} {} ...and {} more",
            BOX_V,
            "".dimmed(),
            sorted_reports.len() - 10
        );
    }

    // Critical issues
    if !issues_critical.is_empty() {
        println!("{}", BOX_V);
        println!(
            "{} {} Critical ({}):",
            BOX_V,
            "\u{2717}".red(),
            issues_critical.len()
        );
        for item in &issues_critical {
            println!("{}   {} {}", BOX_V, "\u{2717}".red(), item.bold());
        }
    }

    // Warnings
    if !issues_warning.is_empty() {
        println!("{}", BOX_V);
        println!(
            "{} {} Warnings ({}):",
            BOX_V,
            "\u{26a0}".yellow(),
            issues_warning.len()
        );
        for item in &issues_warning {
            println!("{}   {} {}", BOX_V, "\u{26a0}".yellow(), item);
        }
    }

    // Summary
    println!("{}", BOX_V);
    println!(
        "{} {}/{} healthy  {} critical  {} warnings",
        BOX_V,
        healthy.to_string().green().bold(),
        total,
        issues_critical.len().to_string().red().bold(),
        issues_warning.len().to_string().yellow().bold(),
    );

    if fixed_count > 0 {
        println!(
            "{} {} {} issues auto-fixed",
            BOX_V,
            "\u{2713}".green(),
            fixed_count
        );
    }

    if !issues_critical.is_empty() && !fix {
        println!(
            "{} {}",
            BOX_V,
            "Run with --fix to auto-fix frontmatter issues.".yellow()
        );
    }

    println!(
        "{} Token budget: {} total  {} avg/skill",
        BOX_V,
        total_tokens.to_string().white().bold(),
        avg_tokens.to_string().white().bold()
    );

    println!("{}", box_bottom().bold().cyan());

    // Exit codes for CI
    if !issues_critical.is_empty() {
        std::process::exit(1);
    }
    if strict && !issues_warning.is_empty() {
        std::process::exit(2);
    }
}
