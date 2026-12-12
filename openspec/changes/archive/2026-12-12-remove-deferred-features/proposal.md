## Why

ADR-0008 defers SARIF output, `migrate` and the four extra archetypes. They ship in the binary anyway, so they cost review and CI time and bots flag them as if they were supported (#71). The tree before removal is the `pre-deferred-removal` tag (commit `8ea1ab3`); restore from there when a tier is picked up.

## What Changes

- Remove `adrkeep migrate` and the Format v1 → v2 converter.
- Remove `audit --format sarif` (`text|json|github` remain) and the SARIF formats entry in `capabilities`.
- Remove the `security-waiver`, `data-contract`, `vendor-eval` and `rfc-lite` built-in archetypes. Repo-local archetypes still enforce `max_ttl_days`, so `ADR004`/`ADR008` scenarios move to a repo-local fixture.
- Withdraw the open `fleet-summarize` change.
- Unchanged: `audit`, the `default` and `legacy-madr2` archetypes, the org-pack tier, and the `pyadr`/`git-adr` personas.

## Impact

- Specs: `lifecycle-graph`, `dual-parser`, `templates-and-audit`, `agent-context-mcp`.
- Schema: `lifecycle-result.schema.json` drops `migrate` from `action`.
- Features: `m0_foundation`, `m2_lifecycle_workflows`, `m3_templates_and_reporters`, `audit_archetypes`, `m4_mcp_and_bootstrap`.
- Deferred tier, so not a breaking change under ADR-0019.
