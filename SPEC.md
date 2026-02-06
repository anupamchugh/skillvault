# Skillvault Spec

**Version:** 0.2.0
**Author:** Anupam + Claude Opus 4.6
**Updated:** 2026-02-06

## What Shipped

### v0.1.0
- `scan` / `diff` / `sync` — bidirectional skill sync with SHA256 hashing
- `mcp diff` / `mcp sync` — MCP config sync between Claude and Codex (novel)
- `doctor` — skill health audit (frontmatter, tokens, code detection)
- `status` — one-command HUD
- 850KB Rust binary, zero runtime deps

### v0.2.0
- **Modular architecture** — split 1400-line monolith into 10 modules (main, types, util, scan, diff, sync, mcp, doctor, status, init)
- **Per-skill scoring** — 0-100 score based on frontmatter, naming, size, token budget, prose-only compliance
- **Aggregate health score** — project-level score shown in `status` and `doctor`
- **Visual score bars** — sorted worst-first with color-coded progress bars
- **`doctor --strict`** — exit code 2 on warnings, designed for CI pipelines
- **`doctor --json`** — machine-readable output for automation
- **`skillvault init`** — bootstraps `.claude/skills/example/SKILL.md` with onramp
- **Tagline shift** — "cross-platform skill sync" → "the quality gate for AI coding skills"

## Competitive Landscape

| Tool | Stars | Language | MCP Sync | Doctor/Score | Format Translation |
|------|-------|----------|----------|-------------|-------------------|
| skillshare | 352 | Go | No | No | No (symlinks) |
| skillkit | 130 | TS | MCP server | No | Yes (32 agents) |
| skillfish | 36 | TS | No | No | No |
| **skillvault** | - | Rust | **Yes** | **Yes (0-100)** | Not yet |

**Positioning:** SkillKit owns format translation. Skillshare owns team sharing. SkillVault owns quality enforcement — the linter for AI skills.

## v0.3.0 Goals

### P0: README + Discoverability
1. **Write README.md** with:
   - Problem statement: "your skills are untested — skillvault is the linter"
   - Install (cargo install, brew, binary download)
   - Quick start: `init → doctor → sync`
   - Score badge screenshot
   - Comparison table vs competitors
2. **GitHub Actions workflow example** in README
3. **Add to awesome-agent-skills** (VoltAgent PR)

### P1: CI Integration (Viral Distribution)
```yaml
# .github/workflows/skill-health.yml
- run: skillvault doctor --strict --json
```
Exit code 1 on critical, 2 on warnings with --strict.

### P2: Format Translation (Table Stakes, Top 4 Only)
```
skillvault translate --to cursor    # SKILL.md → .mdc
skillvault translate --to copilot   # SKILL.md → copilot-instructions.md
skillvault translate --to gemini    # SKILL.md → GEMINI.md
skillvault translate --to aider     # SKILL.md → .aider/conventions.md
```
Implementation: `src/formats/` with `SkillFormat` trait.

### P3: Git-Backed Install (Sharing Without Infrastructure)
```
skillvault install github.com/user/skills-repo
```
Clone a repo's `.claude/skills/` into local skills. No registry, no server — just git.

### P4: Watch Mode
```
skillvault watch    # Auto-sync on file changes (notify crate)
```

## Architecture (v0.2.0 — Shipped)
```
src/
├── main.rs      (92)   CLI entry point + clap
├── types.rs     (57)   SkillEntry (with score()), SkillLocation, McpEntry
├── util.rs      (39)   shellexpand, format_time, box-drawing helpers
├── scan.rs      (203)  discover_locations, scan_directory, cmd_scan
├── diff.rs      (92)   cmd_diff
├── sync.rs      (214)  cmd_sync, copy_dir_recursive
├── mcp.rs       (365)  load/sync MCP configs, normalize names
├── doctor.rs    (278)  scoring, --strict, --json, visual bars
├── status.rs    (174)  compact HUD with aggregate score
└── init.rs      (122)  bootstrap example skill
                (1636 total)
```

## Non-Goals
- Skill marketplace/registry (skillkit does this)
- Team collaboration (skillshare does this)
- MCP tool execution (we sync configs, not run tools)
- GUI (CLI-first)

## Success Metrics
- `skillvault doctor --strict` runs in CI for at least 1 project
- README gets >10 stars first week
- Format translation works for Cursor + Copilot
- One external user installs via `cargo install`
