## MODIFIED Requirements

### Requirement: Idempotent agent and MCP workspace bootstrap

`adrkeep init --mcp` MUST merge an `adrkeep` server (`adrkeep mcp`) into `.mcp.json` keeping other servers; `adrkeep init --agents` SHALL imply `--mcp`, write the `adr-guardrails`, `adr-propose`, `adr-lifecycle` and `adr-review` skills under `.agents/skills/`, remove an unedited legacy `adr` skill, maintain the managed `AGENTS.md` block, import `AGENTS.md` from `GEMINI.md` and an existing `CLAUDE.md`, and merge it into `.gemini/settings.json`.

#### Scenario: Init --agents bootstraps skills, AGENTS.md, and .mcp.json idempotently
- **WHEN** `adrkeep init --format v2 --agents --json` runs twice in a repository
- **THEN** the four `.agents/skills/adr-*/SKILL.md` files, `AGENTS.md`, and `.mcp.json` exist with exactly one managed `adrkeep` block and preserved sibling entries

#### Scenario: Init --agents wires Gemini CLI and Claude Code
- **WHEN** `adrkeep init --agents --json` runs twice in a repository with an existing `.gemini/settings.json`
- **THEN** `GEMINI.md` imports `@./AGENTS.md` once, `.gemini/settings.json` keeps its servers and gains `adrkeep`, and the managed `AGENTS.md` block names the `.agents/skills/` skills for tools that do not load them

#### Scenario: Init --agents imports AGENTS.md into an existing CLAUDE.md
- **WHEN** `adrkeep init --agents --json` runs twice in a repository with a `CLAUDE.md` that does not import `AGENTS.md`
- **THEN** `CLAUDE.md` keeps its text and ends with `@AGENTS.md` exactly once; a repository without `CLAUDE.md` gets none
