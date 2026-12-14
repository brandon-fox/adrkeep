## Why

`init --agents` wires one repo at a time. Teams want adrkeep's skills and MCP server installed once per machine in the tools they use (#110): a Claude Code plugin and a Gemini CLI extension.

## What Changes

- `.claude-plugin/marketplace.json` at the repo root lists the `adrkeep` plugin in `integrations/claude-plugin/` (skills plus `.mcp.json`). No `version`, so Claude Code versions it by commit.
- `integrations/gemini-extension/` holds `gemini-extension.json` (MCP server) and the skills. It is not at the repo root, so this repo's contributor `GEMINI.md` never loads into users' sessions. Gemini installs extensions from a repo root or a local path only, so v1 installs from a local path.
- Packaged skills are copies of `AGENT_SKILLS`; a contract test fails on any drift, a wrong MCP entry, or a Gemini version that differs from the workspace version (release-please bumps it).
- No hooks, commands or agents.

## Impact

- Affected spec: `agent-context-mcp` (experimental tier per ADR-0008).
- Test: `crates/adrkeep-cli/tests/packaged_integrations.rs`. No schema change.
