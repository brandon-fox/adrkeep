## 1. SDD
- [x] 1.1 Delta specs for `dual-parser` and `templates-and-audit`.

## 2. BDD
- [x] 2.1 `tests/features/parser_compat_fixes.feature` (#80, #147, #148, #145, #149, #78), red on main.

## 3. TDD
- [x] 3.1 Unit tests in `parser/mod.rs` and `slug.rs`; fixes in parser, writer, slug, audit rules, sync.
- [x] 3.2 Gates: fmt, clippy, cargo test, pytest bdd, `audit --pre-merge`, `openspec validate --all --strict`.
