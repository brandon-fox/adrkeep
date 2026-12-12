## 1. SDD
- [x] 1.1 Validate this delta (`openspec validate --all --strict`); update `schemas/` for the `active` marker in `templates list`.
- [x] 1.2 (no schema file exists for templates list; `active` is additive) VERIFY by test: fetch MADR 2.1.2 / 3.0.0 / 4.0.0 templates from `raw.githubusercontent.com/adr/madr/<tag>/template/` and pin their headings in a fixture (3.0.0 has no minimal file; confirm 2.1.2 has none either).
- [ ] 1.3 ADR amending ADR-0008, folded into the #128 ADR (a proposed ADR fails ADR006 until Brandon accepts).

## 2. BDD
- [x] 2.1 `tests/features/templates.feature`: one scenario per archetype (render, fill, audit clean), unknown template, init flag, migrate MADR 2.1.2.

## 3. TDD
- [ ] 3.1 Golden test: `legacy-madr2` equals pyadr 0.19 `madr-template.md` (deferred to #65 fixtures).
- [x] 3.2 Add archetypes to `templates/builtins.rs`; `--template` to `init`; `active` to `templates list`; migrate target.
- [x] 3.3 fmt, clippy, cargo test, pytest bdd, `audit --pre-merge`, `openspec validate --all --strict`.
