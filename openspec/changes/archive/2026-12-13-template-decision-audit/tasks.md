## 1. SDD
- [x] 1.1 Validate delta; add `ADR014`/`ADR015` to rule enums in `schemas/` and `capabilities --json`.
- [x] 1.2 Depends on `configurable-adr-template` and `axiomatic-init` (frontmatter `decides`/`template`).

## 2. BDD
- [x] 2.1 `tests/features/audit_template.feature`: config drift, two live template ADRs, unknown template, empty section, legacy repo stays green, first template ADR enables enforcement, template-in-force by ID incl. superseded, out-of-order accept.

## 3. TDD
- [x] 3.1 Proptest: any supersede chain yields exactly one live template ADR or a finding.
- [x] 3.2 Implement in `audit/rules.rs`; extend `forbid_placeholders` from archetype text.
- [x] 3.3 Dogfood: adrkeep's own `docs/adr` must pass (it has no template ADR, so ADR014 is silent; adding one is Brandon's call).
- [x] 3.4 Gates: fmt, clippy, cargo test, pytest bdd, `audit --pre-merge`, `openspec validate --all --strict`.
