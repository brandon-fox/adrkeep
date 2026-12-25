## ADDED Requirements

### Requirement: Context names amendments

An active decision in the context bundle SHALL list the accepted decisions that amend it in `amended_by`, in JSON and in text, and MUST NOT list drafts or retired ones.

#### Scenario: Amended decision
- **WHEN** accepted `0003` amends `0002` and `adrkeep context` returns `0002`
- **THEN** its `amended_by` is `["0003"]`
