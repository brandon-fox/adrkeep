## Why

A team that turns the audit on in CI gets every old finding on its first pull request. Grandfathering by ID or date helps, but competitors (ADR Guard, adr-kit) check only what a pull request changed (#198). `--base` already runs ADR013 over every record, so narrowing it would weaken existing gates.

## What Changes

- `audit --base <rev> --changed-only` leaves out findings about single files that did not change since the base. `--base` alone is unchanged.
- Findings that a change in another file can cause (duplicate IDs, supersession links, dead globs, stale citations, index, accepted edits, template decision) always stay, and a changed config or template turns the filter off.
- The report says how many findings were left out.
- Changed paths are read relative to the repository root and unquoted, so packages in a monorepo and non-ASCII file names match. `context --diff` gains the same fix.

## Impact

- Affected spec: `templates-and-audit`. Additive flag and an optional `unchanged_count` field in the audit report.
