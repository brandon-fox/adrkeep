## ADDED Requirements

### Requirement: Writes keep file modes
Atomic writes MUST keep an existing file's permissions, give new files the default mode (`0666` minus umask on Unix), and refuse with an I/O error to replace a read-only file, leaving it untouched.

#### Scenario: Read-only draft is not replaced
- **WHEN** `XXXX-ro.md` is mode `0444` and `adrkeep accept XXXX-ro` runs
- **THEN** it exits `2`, `XXXX-ro.md` remains, and no `0001-ro.md` is written

### Requirement: ID allocation is serialized
`propose`, `accept`, `reject`, `supersede`, `deprecate` and `sync` MUST hold an exclusive `.adrkeep.lock` in records_dir while they pick IDs and write, and new numbered files SHALL be created without overwriting, so parallel runs never share an ID.

#### Scenario: Parallel accepts
- **WHEN** twelve drafts are accepted by concurrent processes
- **THEN** every resulting record has a distinct 4-digit ID and no lock file remains
