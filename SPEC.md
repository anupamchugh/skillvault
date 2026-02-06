# Skillvault v0.2.0 Spec

**Status:** Draft
**Author:** Anupam + Claude Opus 4.6
**Created:** 2026-02-06

## What Shipped (v0.1.0)

- `scan` / `diff` / `sync` — bidirectional skill sync with SHA256 hashing
- `mcp diff` / `mcp sync` — MCP config sync between Claude and Codex (novel)
- `doctor` — skill health audit (frontmatter, tokens, Jesse compliance)
- `status` — one-command HUD
- 850KB Rust binary, zero runtime deps

## Competitive Landscape

| Tool | Stars | Language | MCP Sync | Doctor | Format Translation |
|------|-------|----------|----------|--------|--------------------|
| skillshare | 349 | Go | No | No | No |
| skillkit | 124 | TS | No | No | Yes (32 agents) |
| **skillvault** | 0 | Rust | **Yes** | **Yes** | No |

## v0.2.0 Goals (Next Session)

### P0: README + Discoverability

1. **Write README.md** with:
   - Problem statement (skill drift across CLIs)
   - Install (cargo install, brew, binary download)
   - Quick start (status → doctor → sync)
   - Feature comparison table vs competitors
   - GIF/screenshot of `status` and `doctor` output
2. **Add to awesome-agent-skills** (VoltAgent/awesome-agent-skills PR)
3. **HN Show post** (if README is strong)

### P1: Format Translation (Killer Feature)

The gap that makes skillvault worth using over skillshare:

```
skillvault translate --to cursor    # SKILL.md → .cursorrules/.mdc
skillvault translate --to copilot   # SKILL.md → .github/copilot-instructions.md
skillvault translate --to gemini    # SKILL.md → GEMINI.md
skillvault translate --to aider     # SKILL.md → .aider/conventions.md
```

**How it works:**
- Parse SKILL.md frontmatter + body
- Map to target format (each target has a template)
- Write to target's expected location
- Preserve round-trip (translate back without loss)

**Target formats:**

| Agent | Skill Location | Format |
|-------|---------------|--------|
| Claude Code | `.claude/skills/*/SKILL.md` | YAML frontmatter + markdown |
| Codex | `~/.codex/skills/*/SKILL.md` | Same as Claude |
| Cursor | `.cursor/rules/*.mdc` | MDC frontmatter + markdown |
| Copilot | `.github/copilot-instructions.md` | Plain markdown |
| Gemini CLI | `GEMINI.md` | Plain markdown |
| Aider | `.aider/conventions.md` | Plain markdown |
| Windsurf | `.windsurfrules` | YAML + markdown |

**Implementation approach:**
- `src/formats/mod.rs` — trait `SkillFormat` with `parse()` and `emit()`
- `src/formats/claude.rs` — YAML frontmatter parser/emitter
- `src/formats/cursor.rs` — MDC format
- `src/formats/copilot.rs` — flat markdown
- Each format impl is ~50-100 lines

### P2: Watch Mode

```
skillvault watch    # Auto-sync on file changes (fsnotify)
```

Uses `notify` crate. When a SKILL.md changes in any location:
1. Detect which skill changed
2. Check if newer than other locations
3. Auto-sync to all locations
4. Print one-line summary

Good for development: edit a skill in Claude, it auto-appears in Codex.

### P3: Doctor Improvements

- `skillvault doctor --fix` should also fix missing `name:` and `description:` fields
- Add `--strict` mode that fails on warnings too (for CI)
- Add `--json` output for machine consumption
- Score each skill 0-100 (frontmatter + size + compliance)

### P4: CI Integration

```yaml
# .github/workflows/skill-health.yml
- run: skillvault doctor --strict
```

Exit code 1 on critical issues, 2 on warnings with --strict. This lets teams enforce skill quality in CI.

## Architecture (Current → Target)

### Current (v0.1.0)
```
src/main.rs    # Everything in one file (997 lines)
```

### Target (v0.2.0)
```
src/
├── main.rs           # CLI entry point + clap
├── scan.rs           # Skill discovery + scanning
├── diff.rs           # Diff logic
├── sync.rs           # Sync logic
├── doctor.rs         # Health audit
├── status.rs         # HUD
├── mcp.rs            # MCP config handling
├── formats/
│   ├── mod.rs        # SkillFormat trait
│   ├── claude.rs     # SKILL.md (YAML frontmatter)
│   ├── cursor.rs     # .mdc format
│   ├── copilot.rs    # copilot-instructions.md
│   └── gemini.rs     # GEMINI.md
└── util.rs           # shellexpand, copy_dir, format_time
```

## Non-Goals

- Skill marketplace/registry (skillkit already does this)
- Team collaboration features (skillshare already does this)
- MCP tool execution (out of scope — we sync configs, not run tools)
- GUI (stay CLI-first)

## Success Metrics

- README gets the tool noticed (>10 stars in first week)
- Format translation works for Cursor + Copilot (most popular targets)
- `skillvault doctor` runs in CI for kite-trading-platform
- Watch mode eliminates manual sync entirely

## Open Questions

1. Should we support Cursor's `.cursor/rules/*.mdc` format fully? Need to investigate MDC spec.
2. Should `translate` be a separate command or integrated into `sync`?
3. Should we add `skillvault init` to bootstrap skill directories for new projects?
4. Is there value in a `skillvault lint` that's separate from `doctor`?
