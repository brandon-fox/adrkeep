# Packaging and Compatibility Delta

## ADDED Requirements

### Requirement: Prebuilt install channels keep the launchers beside adrkeep
Every package-manager channel that installs the prebuilt release archives (Homebrew tap, winget, mise) SHALL install `adrkeep`, `pyadr` and `git-adr` from the archive whose SHA-256 is listed in the release's `SHA256SUMS.txt`, and SHALL put the three binaries in one directory, because `pyadr` and `git-adr` run their sibling `adrkeep`.

#### Scenario: Homebrew formula installs all three binaries from checksummed archives
- **WHEN** the release workflow renders the Homebrew formula for a release
- **THEN** each macOS and Linux CPU block points at that release's `adrkeep-<version>-<target>.tar.gz` with its `SHA256SUMS.txt` checksum, the formula installs `adrkeep`, `pyadr` and `git-adr` into one `bin`, and `brew test` runs `--version` on all three

#### Scenario: A release missing an archive gets no formula
- **WHEN** `SHA256SUMS.txt` lacks the archive for any formula platform
- **THEN** rendering fails and the tap is not updated
