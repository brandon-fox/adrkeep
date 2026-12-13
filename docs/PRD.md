# Product Charter: `adrkeep`

This page says what `adrkeep` is for and what it will not do. It owns no requirement, number or tier: behavior lives in [`openspec/specs/`](https://github.com/brandon-fox/adrkeep/tree/main/openspec/specs/), wire contracts in [`schemas/`](https://github.com/brandon-fox/adrkeep/tree/main/schemas/), scope in [ADR-0008](./adr/0008-scope-v0-1-to-the-pyadr-replacement-core.md) (tier list generated on the [home page](./index.md)), and stability rules in [Stability and Support](./reference/stability.md).

## Problem

Teams keep Architecture Decision Records in their repositories with `pyadr` and `git-adr`. Those tools have stalled:

* `pyadr` caps Python below 3.12, so it blocks interpreter upgrades.
* It pulls `GitPython`, `cleo`, `loguru` and `python-slugify` into every consuming lockfile.
* `deprecate`, `supersede` and `commit` were never finished, and its parser breaks on anything but strict MADR 2.1.2 ordering.
* Nothing checks ADR hygiene in CI beyond a basic repo check, and agents reading `docs/adr/` directly follow rejected or superseded decisions.

## What `adrkeep` is

A drop-in replacement for `pyadr` and `git-adr`: one Rust binary, also shipped as Python wheels with no runtime dependencies, that runs the same commands on the same files and adds a repository audit and a JSON output mode.

## Who it is for

* **Engineers in Python 3.12+ and polyglot repos** who want to swap out `pyadr` without editing their `.adr` config, MADR 2.1.2 history or CI calls.
* **Maintainers who gate ADRs in CI** with the audit (`ADR001`–`ADR011`), pre-commit hooks and grandfathering watermarks, so old records never break a build.
* **Scripts and coding agents** that read results through the `--json` envelope instead of parsing text. Agent-specific features (`context`, `mcp`, `init --agents`) are experimental.

Organization template packs are deferred; `migrate`, SARIF, fleet reporting and four extra archetypes were removed. See ADR-0008.

## Non-goals

* No database or server: Git and the files in the repository are the source of truth.
* No LLM calls or API keys: `adrkeep` is deterministic tooling that agents call.
* No network access during normal commands.
* No executable template plugins: templates are sandboxed Jinja (`minijinja`) with declarative `schema.yaml` rules.
* No web editor.
