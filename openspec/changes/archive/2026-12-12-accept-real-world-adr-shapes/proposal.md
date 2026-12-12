## Why

Existing ADR logs fail adrkeep on shapes pyadr or MADR 3/4 accept: a UTF-8 BOM (#80), `status: Accepted` or `superseded by 0003` in frontmatter (#147), numbered H1s like `# ADR-0001: Use X` (#148), helper files such as `adr-template.md` and `TOC.md` (#145), non-Latin titles (#149), and MADR 2's one-sided `superseded by` (#78).

## What Changes

- Parsing ignores a leading BOM; lifecycle writes keep it.
- Format v2 normalizes `status` like Format v1 (case, aliases, `superseded by NNNN`, `deprecated: reason`).
- `ADR002` and `sync` ignore a leading `ADR-NNNN:` / `N.` H1 prefix.
- Discovery skips `TOC.md` and un-numbered `*template*.md` files.
- Slugs transliterate non-Latin letters with `deunicode` (same tables as pyadr's `unidecode`).
- `ADR009` accepts a missing back-link when the successor is Format v1; v2 stays symmetric.

## Impact

- Specs: `dual-parser`, `templates-and-audit`. New dependency `deunicode` (BSD-3-Clause, no `-sys`; release binary stays under 5 MB).
- BDD: `tests/features/parser_compat_fixes.feature`.
