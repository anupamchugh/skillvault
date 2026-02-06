mod diff;
mod doctor;
mod init;
mod mcp;
mod scan;
mod status;
mod sync;
mod types;
mod util;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "skillvault", version, about = "The quality gate for AI coding skills")]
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
    /// One-command overview: scan + diff + mcp diff + health score
    Status,
    /// Skill health audit with per-skill scoring (0-100)
    Doctor {
        /// Fix auto-fixable issues (missing frontmatter)
        #[arg(long)]
        fix: bool,
        /// Fail on warnings too (exit code 2) — use in CI
        #[arg(long)]
        strict: bool,
        /// Output as JSON for machine consumption
        #[arg(long)]
        json: bool,
    },
    /// Initialize skill directory with an example skill
    Init,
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

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Scan { verbose } => scan::cmd_scan(verbose),
        Commands::Diff => diff::cmd_diff(),
        Commands::Sync { dry_run, from, to } => sync::cmd_sync(dry_run, from, to),
        Commands::Mcp { action } => match action {
            McpAction::Diff => mcp::cmd_mcp_diff(),
            McpAction::Sync { dry_run } => mcp::cmd_mcp_sync(dry_run),
        },
        Commands::Status => status::cmd_status(),
        Commands::Doctor { fix, strict, json } => doctor::cmd_doctor(fix, strict, json),
        Commands::Init => init::cmd_init(),
    }
}
