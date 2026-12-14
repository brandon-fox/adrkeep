## ADDED Requirements

### Requirement: Packaged agent integrations

The repository SHALL ship a Claude Code marketplace (`.claude-plugin/marketplace.json`) listing the `adrkeep` plugin in `integrations/claude-plugin/` and a Gemini CLI extension in `integrations/gemini-extension/`; each MUST carry byte-identical copies of the `init --agents` skills and the `adrkeep` MCP server entry `{ "command": "adrkeep", "args": ["mcp"] }`, and no context file of this repository.

#### Scenario: Packaged skills cannot drift from their owner
- **WHEN** `cargo test` runs after one packaged `SKILL.md` was edited by hand
- **THEN** the packaged integrations contract test fails and names the drifted file
