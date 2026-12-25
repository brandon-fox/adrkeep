# Dual Parser Specification

## Purpose

Resolves repository ADR configuration deterministically, enforces canonical path containment, and parses/writes both legacy MADR 2.1.2 (Format v1) and YAML-frontmatter (Format v2) records with exact 1-indexed spans.

## Requirements

### Requirement: Six-tier configuration precedence and config command

`ResolvedConfig::load` SHALL merge settings from CLI (`--repo-root`, `--records-dir`, setting `config_source = "cli"`), `ADR_*` env vars, `.adr.toml`, `pyproject.toml` `[tool.adr]`, `.adr` INI, `.git/config` INI, and defaults (`records_dir = "docs/adr"`, `id_strategy = "draft-xxxx"`/`"draft_xxxx"`). `adrkeep config [list|get|set]` MUST read or update config cleanly.

#### Scenario: Legacy INI overridden by .adr.toml and environment
- **WHEN** a repository defines `.adr` (`records-dir = doc/decisions`), `.adr.toml` (`records_dir = "docs/adr"`), and `ADR_RECORDS_DIR=arch/adr`
- **THEN** `adrkeep config --json` reports `records_dir = "arch/adr"` while `--records-dir` overrides all file/env tiers with `config_source = "cli"`

### Requirement: Format v2 YAML frontmatter parsing

When a record begins with `---`, the parser MUST deserialize frontmatter into `AdrFrontmatter`, validate strict calendar `YYYY-MM-DD` dates, and map Markdown sections via `pulldown-cmark` to exact 1-indexed `(line_start, line_end)` spans; malformed frontmatter or dates SHALL emit `ADR003`.

#### Scenario: Invalid calendar date emits line-accurate ADR003
- **WHEN** a Format v2 record specifies `date: 2026-02-30`
- **THEN** parsing fails with code `ADR003`, exit code `1`, and `line_start` pointing to the `date:` line

### Requirement: Format v1 MADR 2.1.2 compatibility

When no leading YAML fence exists, the parser MUST extract `# <Title>`, `* Status:`, `* Date:`, optional `* Deciders:`/`* Supersedes:` bullets, and inline supersession phrases (`superseded by NNNN`); missing required headers SHALL emit `ADR003`.

#### Scenario: Legacy MADR 2.1.2 record preserves metadata and relations
- **WHEN** `adrkeep inspect` parses a Format v1 record containing `* Status: accepted` and `* Supersedes: ADR-0001`
- **THEN** it emits `format_version = "v1_madr2"` and a `supersedes` link to `"0001"`

### Requirement: Idempotent Unicode slugification

`slug::slugify` MUST NFKD-normalize input, strip combining diacritics, fold to lowercase ASCII `[a-z0-9]`, collapse non-alphanumeric runs to single `-`, and trim edge hyphens so `slugify(slugify(x)) == slugify(x)`.

#### Scenario: Accented title normalizes deterministically
- **WHEN** `slugify` processes `"Café API v2 — Deprecate"`
- **THEN** it produces `"cafe-api-v2-deprecate"` with zero leading, trailing, or consecutive hyphens

### Requirement: Format-preserving atomic writes

Lifecycle mutations MUST preserve Format v1 bullet layout or Format v2 Markdown body (`I4`), convert v1 to v2 only via `adrkeep migrate`, and stage writes via a same-directory `NamedTempFile` persisted atomically. The Format v1 header region ends at the first section heading the Markdown reader recognises (ATX or Setext, never inside a code fence).

#### Scenario: Format v1 status update leaves prose untouched
- **WHEN** a Format v1 record transitions from `proposed` to `accepted`
- **THEN** only `* Status:` and `* Date:` update in-place while all body sections remain byte-identical

#### Scenario: Setext section heading bounds the v1 header
- **WHEN** a Format v1 record whose `Context` section uses a `-------` underline and contains `* Status: example in body` is accepted
- **THEN** the body line `* Status: example in body` is unchanged

### Requirement: Canonical path containment, inspection, and discovery

`resolve_adr_target` and `discover_adr_files` MUST confine reads inside canonical `records_dir`, rejecting absolute paths, `..` traversal, or escaping symlinks with `PATH_TRAVERSAL` (exit `2`). `adrkeep inspect` and `adrkeep list` SHALL emit `AdrRecord` payloads matching `schemas/adr-record.schema.json`.

#### Scenario: Traversal outside records_dir is blocked before reading
- **WHEN** `adrkeep inspect ../../etc/passwd --json` or `adr_get` receives a path escaping `records_dir`
- **THEN** execution fails with `PATH_TRAVERSAL` and exit code `2` without reading external files

### Requirement: records_dir stays inside the repository root

`ResolvedConfig` MUST reject an effective `records_dir` (after CLI overrides, and any value given to `config set`) that is absolute, contains `..`, is a dangling symlink, or resolves through a symlink outside the canonical repository root, failing with `CONFIG_ERROR` (exit `2`) before any read or write. `--records-dir` and `config set` SHALL still work when the stored value is invalid, so it can be overridden or repaired.

#### Scenario: Config pointing records_dir outside the repository is refused
- **WHEN** `.adr.toml` sets `records_dir = "../victim"` and `adrkeep index --json` runs
- **THEN** execution fails with `CONFIG_ERROR` and exit code `2`, and nothing is written outside the repository

### Requirement: Repository root discovery
Without `--repo-root`, adrkeep SHALL use the nearest directory from the current one up to the git top-level that holds `.adr.toml`, `.adr`, or a `pyproject.toml` with `[tool.adr]`; else the git top-level; outside git, the current directory. An explicit `--repo-root` MUST win with no discovery.

#### Scenario: Command run from a subfolder uses the git top-level
- **WHEN** `adrkeep propose "From subdir"` runs in `src/m1` of a git repository initialized at its root
- **THEN** it writes `docs/adr/XXXX-from-subdir.md` at the root and nothing under `src/m1`

### Requirement: BOM and MADR 3/4 status parsing
Parsing MUST ignore a leading UTF-8 BOM and writers SHALL keep it. Format v2 `status` MUST normalize like Format v1: case-insensitive tokens and aliases, `superseded by NNNN` filling `superseded_by`, and `deprecated: reason` filling `deprecation_reason`.

#### Scenario: BOM file and capitalized status
- **WHEN** a BOM-prefixed v1 record, `status: Accepted` and `status: superseded by 0003` sit in records_dir
- **THEN** `adrkeep audit` exits `0` and `deprecate` on a BOM record keeps the BOM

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

### Requirement: Writes keep file modes
Atomic writes MUST keep the permissions of the file whose content they carry (the source of a rename or `sync` swap, else the file replaced), stay private until their content is written, give new files the default mode (`0666` minus umask on Unix), and refuse with an I/O error to replace a read-only file, leaving it untouched. `sync` SHALL stage every rename before persisting any, so a refused rename leaves all records unchanged.

#### Scenario: Read-only draft is not replaced
- **WHEN** `XXXX-ro.md` is mode `0444` and `adrkeep accept XXXX-ro` runs
- **THEN** it exits `2`, `XXXX-ro.md` remains, and no `0001-ro.md` is written

### Requirement: ID allocation is serialized
`propose`, `accept`, `reject`, `supersede`, `deprecate` and `sync` MUST hold an exclusive `.adrkeep.lock` in records_dir while they pick IDs and write, and new numbered files SHALL be created without overwriting, so parallel runs never share an ID. A lock file older than 60 seconds SHALL be treated as left by a process that died and be cleared.

#### Scenario: Parallel accepts
- **WHEN** twelve drafts are accepted by concurrent processes
- **THEN** every resulting record has a distinct 4-digit ID and no lock file remains

#### Scenario: Lock left by a killed process
- **WHEN** `.adrkeep.lock` is more than 60 seconds old and `adrkeep accept` runs
- **THEN** the stale lock is cleared and the command succeeds

### Requirement: Untrusted text stays inert
`propose` and `deprecate` MUST reject control characters (CR/LF, ESC, C1) in titles, reasons and list items with `INVALID_INPUT`, allowing newlines (a CR only as part of CRLF) and tabs only in body sections, and cap filename slugs at 80 characters. Human-readable output and GitHub annotations SHALL escape control characters read from ADR files, newlines included inside a single field such as a file name.

#### Scenario: Injected status line and escape sequence
- **WHEN** a title contains `\n* Status: accepted` and an on-disk title contains ESC
- **THEN** `propose` exits `2` with `INVALID_INPUT` and `list` prints the escape as `\u{1b}`

### Requirement: Frontmatter size and depth limits
Format v2 parsing MUST reject, with `ADR003` and before calling the YAML parser, frontmatter larger than 64 KiB or nesting `[`/`{` flow collections deeper than 64 levels (brackets in quoted or plain scalars and comments do not count), so one hostile file cannot stall discovery, audit, hooks or MCP.

#### Scenario: Deeply nested frontmatter
- **WHEN** `0002-deep.md` frontmatter nests flow sequences 100000 levels deep
- **THEN** `adrkeep audit` reports `ADR003` for it and exits `1` in well under a second

### Requirement: git-adr config in worktrees and submodules
When `.git` is a `gitdir:` pointer file (worktree or submodule), config loading MUST read git-adr settings from the shared config under `commondir`, else from the gitdir's own `config`, without spawning git.

#### Scenario: Worktree
- **WHEN** `git config adr.records-dir decisions-x` is set in the main clone and `adrkeep config get records_dir` runs inside a linked worktree
- **THEN** it prints `decisions-x`

### Requirement: Write-time containment re-check
Every lifecycle write MUST re-resolve the target's parent directory immediately before writing and refuse with `PATH_TRAVERSAL` (exit `2`) when it no longer sits inside the canonical repository root, narrowing the window after config validation to the write itself.

#### Scenario: records_dir swapped for a symlink
- **WHEN** `docs` is replaced by a symlink to an outside directory after config loads and `propose` runs
- **THEN** it exits `2` and writes no ADR outside the repository

### Requirement: Nygard records are read, never written

A record without frontmatter or a `* Status:` bullet but with a `## Status` section MUST parse as `format_version = "nygard"`: title without its `N.` prefix, `Date:` line, first known status word (superseded wins), and `Supersedes`/`Superseded by` links in either spelling. A missing date or unknown status SHALL emit `ADR003`. Commands that would rewrite the record MUST exit `2` with `READ_ONLY_FORMAT`; `sync` and `ADR002` SHALL leave its file name alone.

#### Scenario: An adr-tools repository is audited as it is
- **WHEN** `doc/adr/0001-*.md` is `Superceded by [2. Use Kafka](0002-use-kafka.md)` and `0002` is `Accepted` with `Supercedes [1. ...](0001-...)`
- **THEN** `adrkeep audit --deny-warnings` exits `0`, and `adrkeep deprecate 0002 reason` exits `2` with the file unchanged

### Requirement: adr-tools records directory is found

When no adrkeep or pyadr setting names a records directory, config loading SHALL use the path in `.adr-dir`, else `doc/adr` when it exists and `docs/adr` does not, reporting `config_source = "adr_dir"`. A `.adr-dir` file also marks the repository root. The containment rules for `records_dir` MUST apply.

#### Scenario: .adr-dir
- **WHEN** `.adr-dir` holds `architecture/decisions` and `adrkeep config get records_dir` runs
- **THEN** it prints `architecture/decisions`, and an `.adr.toml` with `records_dir` wins over it
