## Why

The `templates-and-audit` scenario for `ADR004`/`ADR008` uses SARIF output and the `security-waiver` archetype, both deferred by ADR-0008, yet reads as normative (#96). `lifecycle-graph` already labels its deferred `migrate` scenario non-normative.

## What Changes

- Label the deferred parts of the semantic-rules scenario non-normative for v0.1. No behavior change.

## Impact

- Affected spec: `templates-and-audit`. No schema, feature or code change.
