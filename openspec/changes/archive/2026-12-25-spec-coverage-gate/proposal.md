## Why

Nothing tied a requirement in `openspec/specs/` to a test. Mapping all of them found seven requirements with no scenario and one spec scenario that was false: `pyadr init` output does not equal pyadr 0.19's (recorded in `tests/fixtures/pyadr-golden/`).

## What Changes

- `tests/ci/test_spec_coverage.py` fails when a requirement has no running test tagged `@req:<capability>/<slug>`, when a tag names no requirement, or when a `spec.md` sits outside `openspec/` (#63).
- Every scenario is tagged, and new scenarios cover the uncovered requirements and the awkward records in #67.
- The `pyadr init` scenario says what the command writes.

## Impact

- Affected spec: `lifecycle-graph` (one scenario corrected). No behavior change.
