## 1. SDD
- [x] 1.1 Validate delta; extend `schemas/lifecycle-result.schema.json` if `affected_files` shape changes (it should not).
- [x] 1.2 Axiom numbering decided by Brandon 2026-12-12: 0000/0001.
- [ ] 1.3 (draft at /mnt/project-files/adr-drafts/; a proposed ADR fails the dogfood audit, so Brandon proposes and accepts it) ADR via `adrkeep propose`: "Bootstrap every repo from two axiomatic ADRs".

## 2. BDD
- [x] 2.1 `tests/features/init.feature`: fresh init per template, re-init idempotent, existing-log init, pyadr byte parity, template switch.

## 3. TDD
- [x] 3.1 (covered by the init.feature outline per template) Unit: init output audits clean for each built-in template (parameterized).
- [x] 3.2 Implement in `lifecycle/mod.rs` (`init_repo`), `commands_lifecycle.rs`, `builtins.rs` (`template-decision`); ordered per-file atomic accept+config writes with crash-injection and idempotent re-run test.
- [x] 3.3 Gates: fmt, clippy, cargo test, pytest bdd, `audit --pre-merge`, `openspec validate --all --strict`.
