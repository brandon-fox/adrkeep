Feature: Writes keep modes and never reuse IDs
  In order to run adrkeep in shared checkouts and parallel agent loops
  As a platform owner
  I want normal file modes and unique IDs

  @issue-75 @req:dual-parser/writes-keep-file-modes
  Scenario: New and rewritten records keep normal file modes and read-only files are refused
    Given an initialized v2 repository
    Then file "docs/adr/0000-record-architecture-decisions.md" has the mode of a newly created file
    When I invoke the "adrkeep" entrypoint with args "propose 'Ro' --json"
    And I make file "docs/adr/XXXX-ro.md" read-only
    And I invoke the "adrkeep" entrypoint with args "accept XXXX-ro --json"
    Then the command exits with code 2
    And file "docs/adr/XXXX-ro.md" exists
    And file "docs/adr/0001-ro.md" does not exist
