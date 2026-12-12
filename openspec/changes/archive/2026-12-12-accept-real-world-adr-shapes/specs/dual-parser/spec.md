## ADDED Requirements

### Requirement: Real-world record shapes parse
Parsing MUST ignore a leading UTF-8 BOM and writers SHALL keep it. Format v2 `status` MUST normalize like Format v1: case-insensitive tokens and aliases, `superseded by NNNN` filling `superseded_by`, and `deprecated: reason` filling `deprecation_reason`. Discovery SHALL skip `index.md`, `README.md`, `TOC.md`, and un-numbered `*template*.md`.

#### Scenario: BOM and MADR 3/4 status spellings
- **WHEN** a records dir holds a BOM-prefixed v1 record, `status: Accepted`, `status: superseded by 0003`, and `adr-template.md`
- **THEN** `adrkeep audit` exits `0` and `deprecate` on the BOM record keeps the BOM

### Requirement: Non-Latin titles transliterate
`slugify` MUST transliterate non-Latin letters (CJK, Cyrillic, Greek) the way pyadr's `python-slugify` does, so `propose` never fails on an empty slug for a title with letters.

#### Scenario: Chinese and Cyrillic titles
- **WHEN** `adrkeep propose "数据库选择"` and `adrkeep propose "Привет мир"` run
- **THEN** they write `XXXX-shu-ju-ku-xuan-ze.md` and `XXXX-privet-mir.md`
