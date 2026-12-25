## ADDED Requirements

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
