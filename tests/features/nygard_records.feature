Feature: Read adr-tools repositories
  In order to try adrkeep on decisions I already have
  As an adr-tools user
  I want my Nygard records listed and audited without converting them

  Background:
    Given an isolated repository directory with file "doc/adr/0001-use-2019-queue.md" containing:
      """
      # 1. Use the 2019 queue, don't build one

      Date: 2019-02-12

      ## Status

      Superceded by [2. Use Kafka](0002-use-kafka.md)

      ## Context

      We need a queue.

      ## Decision

      Use the old one.

      ## Consequences

      Nothing new to run.
      """
    And file "doc/adr/0002-use-kafka.md" containing:
      """
      # 2. Use Kafka

      Date: 2020-03-04

      ## Status

      Accepted

      Supercedes [1. Use the 2019 queue, don't build one](0001-use-2019-queue.md)

      ## Context

      The old queue is full.

      ## Decision

      Run Kafka.

      ## Consequences

      One more service.
      """

  @issue-152 @req:dual-parser/nygard-records-are-read-never-written
  Scenario: The records are listed, audited and linked as they are
    When I run "adrkeep audit --deny-warnings"
    Then the command exits with code 0
    When I run "adrkeep inspect 1 --json"
    Then JSON path "data.format_version" equals string "nygard"
    And JSON path "data.title" equals string "Use the 2019 queue, don't build one"
    And JSON path "data.frontmatter.superseded_by" equals string "0002"
    When I run "adrkeep list"
    Then stdout contains "0002 | accepted   | 2020-03-04 | Use Kafka"

  @issue-152 @req:dual-parser/nygard-records-are-read-never-written
  Scenario Outline: "<command>" leaves the records alone
    When I run "adrkeep <command>"
    Then the command exits with code <code>
    And the file "doc/adr/0002-use-kafka.md" contains "Accepted"
    And file "doc/adr/0001-use-2019-queue.md" exists

    Examples:
      | command                     | code |
      | deprecate 0002 'Too costly' | 2    |
      | sync                        | 0    |
      | link 0002 relates-to 0001   | 2    |

  @issue-121 @req:dual-parser/nygard-records-are-read-never-written
  Scenario: The amendments adr-tools writes are read
    Given file "doc/adr/0003-cap-kafka.md" containing:
      """
      # 3. Cap Kafka

      Date: 2021-01-01

      ## Status

      Accepted

      Amends [2. Use Kafka](0002-use-kafka.md)

      ## Decision

      Keep one week of messages.
      """
    When I run "adrkeep graph"
    Then stdout contains "ADR_0003 -->|amends| ADR_0002"

  @issue-152 @req:dual-parser/nygard-records-are-read-never-written
  Scenario: Superseding by hand is allowed after acceptance, changing the decision is not
    Given an empty git repository
    When I commit all files on branch "main"
    And I create and checkout git branch "feature"
    Given file "doc/adr/0002-use-kafka.md" containing:
      """
      # 2. Use Kafka

      Date: 2020-03-04

      ## Status

      Deprecated too costly

      Supercedes [1. Use the 2019 queue, don't build one](0001-use-2019-queue.md)

      ## Context

      The old queue is full.

      ## Decision

      Run Kafka.

      ## Consequences

      One more service.
      """
    When I run "adrkeep audit --base main"
    Then the command exits with code 0
    Given file "doc/adr/0002-use-kafka.md" containing:
      """
      # 2. Use Kafka

      Date: 2020-03-04

      ## Status

      Accepted

      ## Context

      The old queue is full.

      ## Decision

      Run RabbitMQ.
      """
    When I run "adrkeep audit --base main"
    Then the command exits with code 1
    And stdout contains "ADR013"

  @issue-152 @req:dual-parser/adr-tools-records-directory-is-found
  Scenario: .adr-dir names the directory unless adrkeep is configured
    Given file ".adr-dir" containing:
      """
      architecture/decisions
      """
    When I run "adrkeep config get records_dir"
    Then stdout contains "architecture/decisions"
    Given file ".adr.toml" containing:
      """
      records_dir = "doc/adr"
      """
    When I run "adrkeep config get records_dir"
    Then stdout contains "doc/adr"

  @issue-152 @req:dual-parser/adr-tools-records-directory-is-found
  Scenario: .adr-dir cannot point outside the repository
    Given file ".adr-dir" containing:
      """
      ../elsewhere
      """
    When I run "adrkeep list"
    Then the command exits with code 2
    And stderr contains "outside the repository root"
