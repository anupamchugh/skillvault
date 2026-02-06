use crate::scan::discover_locations;
use crate::types::SkillEntry;
use crate::util::{box_bottom, box_top, BOX_V};
use colored::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn cmd_sync(dry_run: bool, from: Option<String>, to: Option<String>) {
    let locations = discover_locations();

    if locations.len() < 2 {
        println!("{}", "Need at least 2 skill locations to sync.".yellow());
        return;
    }

    let directional = from.is_some() && to.is_some();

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
        box_top(&format!("SKILLVAULT {}", header)).bold().cyan()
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
                        "{} {} {} \u{2192} {} (update)",
                        BOX_V,
                        "\u{2192}".cyan(),
                        skill_name.bold(),
                        to_name
                    );
                    update_count += 1;
                } else {
                    println!(
                        "{} {} {} \u{2192} {} (new)",
                        BOX_V,
                        "+".green(),
                        skill_name.bold(),
                        to_name
                    );
                    copy_count += 1;
                }

                if !dry_run {
                    copy_dir_recursive(&source_entry.path, &target_dir);
                }
            }
        } else {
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
                            "{} {} {} {} \u{2192} {}",
                            BOX_V,
                            "+".green(),
                            skill_name.bold(),
                            newest_loc.dimmed(),
                            loc_name.cyan()
                        );
                        copy_count += 1;
                        if !dry_run {
                            copy_dir_recursive(&newest_entry.path, &target_dir);
                        }
                    }
                    Some(existing) => {
                        if existing.hash != newest_entry.hash
                            && newest_entry.modified > existing.modified
                        {
                            println!(
                                "{} {} {} {} \u{2192} {} (newer)",
                                BOX_V,
                                "\u{2191}".cyan(),
                                skill_name.bold(),
                                newest_loc.dimmed(),
                                loc_name.cyan()
                            );
                            update_count += 1;
                            if !dry_run {
                                copy_dir_recursive(&newest_entry.path, &target_dir);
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

    println!("{}", BOX_V);
    println!(
        "{} {} {} copied  {} updated  {} unchanged",
        BOX_V,
        mode,
        copy_count.to_string().green().bold(),
        update_count.to_string().cyan().bold(),
        skip_count.to_string().dimmed()
    );

    if dry_run && (copy_count > 0 || update_count > 0) {
        println!(
            "{} {}",
            BOX_V,
            "Run without --dry-run to apply changes.".yellow()
        );
    }

    println!("{}", box_bottom().bold().cyan());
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
            copy_dir_recursive(&src, &dst);
        } else if src.is_file() {
            if let Err(e) = fs::copy(&src, &dst) {
                eprintln!("  Failed to copy {}: {}", src.display(), e);
            }
        }
    }
}
