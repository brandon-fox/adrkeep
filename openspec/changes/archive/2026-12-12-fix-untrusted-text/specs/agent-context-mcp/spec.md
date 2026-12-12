## ADDED Requirements

### Requirement: Unknown tool arguments are rejected
`tools/call` MUST answer JSON-RPC `-32602` naming the argument when `arguments` holds a key the tool's input schema does not declare, honoring `additionalProperties: false`.

#### Scenario: Undeclared argument
- **WHEN** `adr_propose` is called with `{"title":"y","template":"../../etc/passwd"}`
- **THEN** the response is error `-32602` mentioning `template` and nothing is written
