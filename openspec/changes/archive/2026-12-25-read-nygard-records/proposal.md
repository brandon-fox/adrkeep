## Why

`adr-tools` records (the Nygard format) were a third of the public ADR repositories in our field review, and every one of them failed `audit` and `list` (#152). A team on `adr-tools` cannot try adrkeep without converting first.

## What Changes

- Records with a `## Status` section and a `Date:` line parse as `format_version = "nygard"`, with supersession links from the Status section. All reading commands work.
- `.adr-dir`, or the `adr-tools` default `doc/adr`, sets the records directory when no adrkeep or pyadr setting does.
- Commands that would rewrite such a record refuse it with `READ_ONLY_FORMAT`. File names are left to `adr-tools`.

## Impact

- Affected spec: `dual-parser`. Additive values `nygard` and `adr_dir` in two schemas. Experimental tier.
