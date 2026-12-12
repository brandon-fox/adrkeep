## ADDED Requirements

### Requirement: Non-Latin titles transliterate
`slugify` MUST transliterate non-Latin letters (CJK, Cyrillic, Greek) the way pyadr's `python-slugify` does, so `propose` never fails on an empty slug for a title with letters.

#### Scenario: Chinese and Cyrillic titles
- **WHEN** `adrkeep propose "数据库选择"` and `adrkeep propose "Привет мир"` run
- **THEN** they write `XXXX-shu-ju-ku-xuan-ze.md` and `XXXX-privet-mir.md`

### Requirement: Helper files are not records
Discovery SHALL skip `index.md`, `README.md`, `TOC.md`, and un-numbered `*template*.md` files; a numbered or `XXXX-` file is always a record.

#### Scenario: Template and TOC next to records
- **WHEN** records_dir holds `adr-template.md` with placeholder frontmatter and `TOC.md`
- **THEN** `adrkeep audit`, `list` and `index` exit `0`
