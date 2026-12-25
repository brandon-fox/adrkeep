## ADDED Requirements

### Requirement: Typed links between decisions
> **Tier:** experimental.

`adrkeep link FROM amends|relates-to TO` SHALL add TO's number to that frontmatter list of FROM and change no other record. It MUST exit `2`, writing nothing, when both name one record, TO has no number, or FROM is a MADR 2.1.2 record, and `1` when `amends` names a decision that is not accepted. The graph and Mermaid SHALL show `amends` edges. `ADR009` MUST report a link to a missing record: an error for `amends`, a warning for `relates_to`.

#### Scenario: Amend a decision
- **WHEN** `adrkeep link 0003 amends 0002` runs on two accepted records
- **THEN** `0003` lists `amends: ['0002']`, `0002` is unchanged, and `adrkeep graph --json` holds `0003 amends 0002`
