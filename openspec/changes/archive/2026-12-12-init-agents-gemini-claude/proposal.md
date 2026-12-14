## Why

`init --agents` serves tools that read `AGENTS.md`, `.agents/skills/` and `.mcp.json`. Gemini CLI reads none of `AGENTS.md` or `.mcp.json` by default, and Claude Code reads nothing under `.agents/` (#109, checked against both tools' docs 2026-12-12).

## What Changes

- `init --agents` creates `GEMINI.md` containing `@./AGENTS.md`, or appends that import once to an existing `GEMINI.md` that does not already import `AGENTS.md`.
- `init --agents` merges `mcpServers.adrkeep` into `.gemini/settings.json`, preserving other keys, with the `.mcp.json` idempotence rules. Comments are accepted as Gemini CLI does; a commented file that needs the entry is reported, not rewritten.
- Imports inside fenced code blocks do not count, and a `CLAUDE.md` or `GEMINI.md` symlinked to `AGENTS.md` is left alone.
- `init --agents` appends `@AGENTS.md` once to an existing `CLAUDE.md`, because Claude Code reads `AGENTS.md` natively only when no `CLAUDE.md` exists. A missing `CLAUDE.md` is not created.
- The managed `AGENTS.md` block names the four skills and tells tools that do not load `.agents/skills/` (Claude Code) to read the matching `SKILL.md`. No second copy under `.claude/skills/`.

## Impact

- Affected spec: `agent-context-mcp` (experimental tier per ADR-0008).
- Feature: `tests/features/m4_mcp_and_bootstrap.feature`. No schema change.
