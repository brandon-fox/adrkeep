## ADDED Requirements

### Requirement: BOM and MADR 3/4 status parsing
Parsing MUST ignore a leading UTF-8 BOM and writers SHALL keep it. Format v2 `status` MUST normalize like Format v1: case-insensitive tokens and aliases, `superseded by NNNN` filling `superseded_by`, and `deprecated: reason` filling `deprecation_reason`.

#### Scenario: BOM file and capitalized status
- **WHEN** a BOM-prefixed v1 record, `status: Accepted` and `status: superseded by 0003` sit in records_dir
- **THEN** `adrkeep audit` exits `0` and `deprecate` on a BOM record keeps the BOM
