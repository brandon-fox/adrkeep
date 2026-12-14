## Why

Nothing answered "which files does this decision govern, and which cite it": `inspect` returned the globs, not the matches, and a superseded decision did not say what replaced it. Part of #99.

## What Changes

- `inspect <target> --impact [--json]` (experimental): glob matches (count plus first 50 files), citing comments with lines, and `governed_by` for superseded decisions.
- New `schemas/impact.schema.json` (`adrkeep schema impact`).
- Audit's citation scan is shared (`comment_citations`), so impact and `ADR011` use one rule.

## Impact

- Specs: `lifecycle-graph`. Schemas: new `impact`.
- BDD: `tests/features/decision_impact.feature`. Format v1 records have no `affects:`, so their impact is citations only.
