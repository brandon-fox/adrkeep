## Why

`init --agents` writes one generic `adr` skill that covers reading decisions and nothing on writing or changing them (#116). Agents need task-shaped skills for the whole ADR lifecycle, and the skill text needs one owner so the per-repo copies and the coming Claude Code plugin and Gemini CLI extension (#110) cannot drift.

## What Changes

- `init --agents` writes four skills under `.agents/skills/`: `adr-guardrails`, `adr-propose`, `adr-lifecycle`, `adr-review`.
- The texts live once in `crates/adrkeep-core/skills/` and are embedded (`AGENT_SKILLS`); every emitter copies from there.
- Skills defer flags to `adrkeep capabilities --json` and `--help`.
- The legacy `.agents/skills/adr/SKILL.md` is removed only when byte-identical to what `init` wrote.

## Impact

- Affected spec: `agent-context-mcp` (experimental tier per ADR-0008, so not breaking).
- Feature: `tests/features/m4_mcp_and_bootstrap.feature`. No schema change.
