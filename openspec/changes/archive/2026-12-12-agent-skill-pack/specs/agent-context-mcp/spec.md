## MODIFIED Requirements

### Requirement: Idempotent agent and MCP workspace bootstrap

`adrkeep init --mcp` MUST merge `"adrkeep": { "command": "adrkeep", "args": ["mcp"] }` into `.mcp.json` while preserving existing servers; `adrkeep init --agents` SHALL write the skills `adr-guardrails`, `adr-propose`, `adr-lifecycle` and `adr-review` under `.agents/skills/`, remove an unedited legacy `adr` skill, idempotently maintain the `<!-- adrkeep:agents:start -->` block in `AGENTS.md`, and imply `--mcp`.

#### Scenario: Init --agents bootstraps skills, AGENTS.md, and .mcp.json idempotently
- **WHEN** `adrkeep init --format v2 --agents --json` runs twice in a repository
- **THEN** the four `.agents/skills/adr-*/SKILL.md` files, `AGENTS.md`, and `.mcp.json` exist with exactly one managed `adrkeep` block and preserved sibling entries
