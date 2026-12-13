## REMOVED Requirements

### Requirement: MADR 2.1.2 migration target
**Reason**: `adrkeep migrate` was removed under ADR-0008 (#71).
**Migration**: Write MADR 2.1.2 records with `archetype: madr-2` directly, or restore `migrate` from the `pre-deferred-removal` tag.
