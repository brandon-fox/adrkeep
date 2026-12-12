## ADDED Requirements

### Requirement: Untrusted text stays inert
`propose` and `deprecate` MUST reject control characters (CR/LF, ESC, C1) in titles, reasons and list items with `INVALID_INPUT`, allowing newlines (a CR only as part of CRLF) and tabs only in body sections, and cap filename slugs at 80 characters. Human-readable output and GitHub annotations SHALL escape control characters read from ADR files, newlines included inside a single field such as a file name.

#### Scenario: Injected status line and escape sequence
- **WHEN** a title contains `\n* Status: accepted` and an on-disk title contains ESC
- **THEN** `propose` exits `2` with `INVALID_INPUT` and `list` prints the escape as `\u{1b}`
