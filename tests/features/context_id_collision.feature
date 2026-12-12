Feature: context refuses an ambiguous record set
  In order to never give an agent a partial answer
  As an agent operator
  I want context to fail when two records share an ID

  @issue-106
  Scenario: Two records share numeric ID 0001
    Given an initialized v2 repository
    And an accepted ADR "0001" titled "Alpha"
    And an accepted ADR "0001" titled "Gamma"
    When I invoke the "adrkeep" entrypoint with args "context --json"
    Then the command exits with code 1
    And the JSON diagnostics contain code "ADR001"
    And JSON path "ok" equals boolean false
