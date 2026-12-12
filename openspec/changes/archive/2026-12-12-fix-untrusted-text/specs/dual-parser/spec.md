## ADDED Requirements

### Requirement: Untrusted text stays inert
`propose` and `deprecate` MUST reject control characters (CR/LF, ESC, C1) in titles, reasons and list items with `INVALID_INPUT`, allowing newlines and tabs only in body sections, and cap filename slugs at 80 characters. Human-readable output SHALL escape control characters read from ADR files.

#### Scenario: Injected status line and escape sequence
- **WHEN** a title contains `\n* Status: accepted` and an on-disk title contains ESC
- **THEN** `propose` exits `2` with `INVALID_INPUT` and `list` prints the escape as `\u{1b}`
