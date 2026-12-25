# Auditing & CI Governance

`adrkeep audit` runs static checks across your ADR directory, archetype schemas, `affects:` path globs, and source code citations in a single `.gitignore`-aware pass.

## Rule Catalog

| Rule ID | Name | Default Severity | Grandfatherable? | What It Checks |
| :--- | :--- | :--- | :--- | :--- |
| `ADR001` | Duplicate ID | `error` | No | Two or more ADRs share the same 4-digit prefix (`0001`, etc.). |
| `ADR002` | Filename / Slug Drift | `error` | Slug drift only (`--fix`) | Prefix disagrees with status (`XXXX-` vs `NNNN-`) or filename slug mismatches `# <Title>`. |
| `ADR003` | Missing Core Metadata | `error` | No | Unclosed YAML fence, missing H1 title, unrecognized status, or invalid ISO-8601 `YYYY-MM-DD` date. |
| `ADR004` | Archetype Schema Violation | `error` | Yes | Unknown archetype, missing/empty required frontmatter key, `max_ttl_days` breach (`Invariant I5`), invalid glob, or missing required `##` heading. |
| `ADR005` | Unfilled Boilerplate | `error` | Yes | Template placeholders (`TBD`, `TODO`, `YYYY-MM-DD`, `[short title`, `[Describe`, `[option 1]`) outside fenced code blocks. An accepted record also fails on the prose `propose` writes when you give no context, decision or consequences. |
| `ADR006` | Proposed ADR on Protected Branch | `error` (`--pre-merge`) | No | Blocks merging `proposed` or `XXXX-` drafts under `--pre-merge` (`git adr pre-merge-checks`). |
| `ADR007` | Stale Proposal | `warning` | No | `proposed` ADR older than `max_proposed_age_days` (default `30`). |
| `ADR008` | Expired Decision or Waiver | `error` / `warning` | No | `accepted` record where `review_after < today` (`error` if archetype sets `max_ttl_days`, else `warning`). |
| `ADR009` | Broken or Cyclic Supersession Link | `error` | No | Missing target ID, asymmetric `superseded_by` / `supersedes` link, non-accepted successor, or cycle (`Invariant I2`). |
| `ADR010` | Dead `affects` Path Glob | `warning` | Yes | Frontmatter `affects:` glob pattern matches zero non-ignored repository files. |
| `ADR011` | Stale In-Code Reference | `warning` | No | Source comment matching `ADR-NNNN` cites a `rejected`, `deprecated`, `superseded`, or nonexistent ADR. |
| `ADR014` | Template Decision Drift | `error` | No | `default_archetype` differs from the live `decides: template` record, two are live, or the named template is unknown. Silent in a repository with no template record. Also reports `ADR004` for a record that ignores the template in force at its ID. |
| `ADR015` | Empty Required Section | `error` | Yes | An accepted Format v2 record has a required section with no text outside comments and code fences. |

---

## Execution Modes & Auto-Fix

```bash
# Full governance check (every rule except the ADR006 draft blocker)
adrkeep audit

# Pre-merge branch gate (enables ADR006; fails on proposed / XXXX- drafts)
adrkeep audit --pre-merge

# Legacy pyadr structural check (permits XXXX- drafts; checks ADR001/ADR002 prefix/ADR003/ADR009)
adrkeep audit --compat-pyadr

# Auto-fix ADR002 filename-slug drift before auditing
adrkeep audit --fix

# Pull request check: accepted records may not be edited in place (ADR013), and old findings
# in files the branch did not touch are left out
adrkeep audit --pre-merge --base origin/main --changed-only

# Fail CI (exit code 1) on non-grandfathered warnings too
adrkeep audit --pre-merge --deny-warnings
```

`--changed-only` still reports what a change in another file can cause: duplicate IDs, supersession links, dead `affects` globs, stale citations, index drift, edited accepted records and template drift (`ADR001`, `ADR009` to `ADR014`). A branch that changes the adrkeep config or a template gets the full audit. The output says how many findings were left out. In CI, check out with full history (`fetch-depth: 0`) so the base can be found.

---

## Progressive Rollout with Grandfathering

Historical ADRs do not need to be rewritten to adopt `adrkeep`. Configure watermarks in `.adr.toml` or `pyproject.toml`:

```toml
[audit]
enforce_strict_after_id = 45
# Optional date cutoff (YYYY-MM-DD):
enforce_strict_after_date = "2026-01-01"
```

When either threshold applies (`numeric_id <= enforce_strict_after_id` or `date <= enforce_strict_after_date`):

* `ADR002` (title-slug drift), `ADR004`, `ADR005`, and `ADR010` emit findings with `is_grandfathered: true`.
* Grandfathered findings remain visible in JSON output (`grandfathered_count`) without incrementing `error_count` or `warning_count` or failing CI.
* Structural integrity rules (`ADR001`, `ADR003`, `ADR008`, `ADR009`, `ADR011`) always stay enforced.

---

## Reporters & CI Integration

### Output Formats (`--format`)

SARIF output also exists in the binary but is deferred past v0.1 ([ADR-0008](../adr/0008-scope-v0-1-to-the-pyadr-replacement-core.md)).

| Format | Flag | Purpose |
| :--- | :--- | :--- |
| Human terminal | `--format text` | Concise `severity [RULE] file:line: message` lines (default) |
| Structured JSON | `--format json` | `CliEnvelope<AuditReport>` matching [`audit-report.schema.json`](https://github.com/brandon-fox/adrkeep/blob/main/schemas/audit-report.schema.json) |
| GitHub Annotations | `--format github` | Emits `::error` / `::warning` workflow annotations inline on pull requests |

### GitHub Action

```yaml
on: pull_request
permissions:
  contents: read
  pull-requests: write # only for `comment: true`
jobs:
  adr:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0 # the audit compares with the base branch
      - uses: brandon-fox/adrkeep@v0.1.2 # x-release-please-version
        with:
          comment: true
```

On a pull request it runs `adrkeep audit --pre-merge --base origin/<base> --changed-only --format github`, so findings show up on the changed lines. On any other event it audits everything. Inputs: `changed-only` (default `true`), `deny-warnings`, `version`, `package` (a pip requirement or wheel to install instead) and `comment`.

`comment: true` (experimental) keeps one comment on the pull request that lists the decisions covering the changed files, and the superseded ones not to follow. Pull requests from forks get a read-only token, so they get the audit but no comment.

Without the action, the same check is two lines:

```yaml
- run: pip install adrkeep
- run: adrkeep audit --pre-merge --format github
```

### `pre-commit` Hooks

Install the hook from PyPI with a `local` hook. This avoids building the Rust source, which is what happens when `pre-commit` installs a `language: python` hook straight from this Git repository:

```yaml
- repo: local
  hooks:
    - id: adrkeep-audit
      name: Audit ADRs (adrkeep)
      entry: adrkeep audit
      language: python
      additional_dependencies: ["adrkeep==0.1.2"] # x-release-please-version
      pass_filenames: false
      always_run: true
```

The pin is bumped by release-please on every release. Swap `entry` for `adrkeep audit --pre-merge` or `pyadr check-adr-repo` as needed.

Teams that do have a Rust toolchain can reference this repository directly. These are the hooks it publishes, included from [`.pre-commit-hooks.yaml`](https://github.com/brandon-fox/adrkeep/blob/main/.pre-commit-hooks.yaml):

```yaml
--8<-- ".pre-commit-hooks.yaml"
```
