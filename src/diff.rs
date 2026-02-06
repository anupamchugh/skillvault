use crate::scan::discover_locations;
use crate::types::SkillEntry;
use crate::util::{box_bottom, box_top, BOX_V};
use colored::*;
use std::collections::BTreeMap;

pub fn cmd_diff() {
    let locations = discover_locations();

    if locations.len() < 2 {
        println!("{}", "Need at least 2 skill locations to diff.".yellow());
        return;
    }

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

    println!("{}", box_top("SKILLVAULT DIFF").bold().cyan());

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
                "{}   {} {} \u{2192} missing from {}",
                BOX_V,
                "\u{25b3}".yellow(),
                skill_name.bold(),
                missing_str.red()
            ));
        } else {
            let hashes: Vec<&str> = locations_map.values().map(|e| e.hash.as_str()).collect();
            if hashes.windows(2).all(|w| w[0] == w[1]) {
                synced_count += 1;
            } else {
                diverged_count += 1;
                let mut entries: Vec<(&String, &&SkillEntry)> = locations_map.iter().collect();
                entries.sort_by(|a, b| b.1.modified.cmp(&a.1.modified));
                diff_items.push(format!(
                    "{}   {} {} content differs (newest: {})",
                    BOX_V,
                    "\u{2260}".red(),
                    skill_name.bold(),
                    entries[0].0.green()
                ));
            }
        }
    }

    if diff_items.is_empty() {
        println!("{} {}", BOX_V, "All skills are in sync!".green().bold());
    } else {
        for item in &diff_items {
            println!("{}", item);
        }
    }

    println!("{}", BOX_V);
    println!(
        "{} {} synced  {} missing  {} diverged",
        BOX_V,
        synced_count.to_string().green().bold(),
        missing_count.to_string().yellow().bold(),
        diverged_count.to_string().red().bold(),
    );
    println!("{}", box_bottom().bold().cyan());
}
