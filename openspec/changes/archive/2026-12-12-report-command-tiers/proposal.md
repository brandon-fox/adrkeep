## Why

ADR-0008 sorts commands into supported, experimental and deferred tiers, and tiers decide what semver covers. An agent cannot see them: `capabilities --json` reports every command as `ready`, and the tier lists are hand-written in ADR-0008, `README.md` and `docs/index.md`, which already differ (#97). `templates` is in no tier.

## What Changes

- Each `capabilities` command entry gains `tier` (`supported` | `experimental` | `deferred`), defined once in `adrkeep-core`.
- `templates` is experimental.
- The tier lists in `README.md` and `docs/index.md` are generated from that code and checked by `cargo test` (same pattern as the CLI reference). ADR-0008 stays the record of the decision.
- The schema count in the discovery requirement is corrected from 7 to 8.

## Impact

- Affected spec: `agent-context-mcp`.
- Schema: `schemas/capabilities.schema.json` (additive; `capabilities` is experimental under ADR-0008).
- Feature: `tests/features/m0_foundation.feature`.
