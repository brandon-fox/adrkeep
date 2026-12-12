//! Tier-3 built-in ADR archetypes embedded directly into the `adrkeep` binary.
//!
//! Ships two archetypes: `default` and `legacy-madr2`. The four extra archetypes
//! deferred by ADR-0008 were removed; they remain at the `pre-deferred-removal` tag.

use crate::models::FormatVersion;

use super::schema::{default_forbidden_placeholders, ArchetypeSchema, SectionConstraint};

/// Embedded built-in archetype template and its companion [`ArchetypeSchema`].
#[derive(Debug, Clone)]
pub struct BuiltinArchetype {
    pub name: &'static str,
    pub format: FormatVersion,
    pub template_j2: &'static str,
    pub schema: ArchetypeSchema,
}

fn sec(heading: &str, aliases: &[&str]) -> SectionConstraint {
    SectionConstraint {
        heading: heading.to_string(),
        required: true,
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn std_sections() -> Vec<SectionConstraint> {
    vec![
        sec("Context", &["Context and Problem Statement"]),
        sec("Decision", &["Decision Outcome"]),
        sec("Consequences", &[]),
    ]
}

fn schema_with(description: &str, required_sections: Vec<SectionConstraint>) -> ArchetypeSchema {
    ArchetypeSchema {
        description: Some(description.to_string()),
        max_ttl_days: None,
        forbid_placeholders: default_forbidden_placeholders(),
        required_frontmatter: Vec::new(),
        required_sections,
    }
}

const TPL_DEFAULT: &str = "\
---
status: {{ status }}
date: {{ date }}
archetype: {{ archetype }}
{% if owners %}owners:
{% for o in owners %}  - {{ o | tojson }}
{% endfor %}{% endif %}{% if deciders %}deciders:
{% for d in deciders %}  - {{ d | tojson }}
{% endfor %}{% endif %}{% if tags %}tags:
{% for t in tags %}  - {{ t | tojson }}
{% endfor %}{% endif %}{% if affects %}affects:
{% for a in affects %}  - {{ a | tojson }}
{% endfor %}{% endif %}{% if review_after %}review_after: {{ review_after }}
{% endif %}---

# {{ title }}

## Context

{{ context }}

## Decision

{{ decision }}

## Consequences

{{ consequences }}
";

const TPL_LEGACY_MADR2: &str = "\
# {{ title }}

* Status: {{ status }}
{% if deciders %}* Deciders: {{ deciders | join(\", \") }}
{% endif %}* Date: {{ date }}

## Context and Problem Statement

{{ context }}

## Decision Outcome

{{ decision }}

## Consequences

{{ consequences }}
";

/// Returns the Tier-3 built-in ADR archetypes in canonical order.
pub fn all_builtins() -> Vec<BuiltinArchetype> {
    vec![
        BuiltinArchetype {
            name: "default",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_DEFAULT,
            schema: schema_with("Standard Format v2 YAML frontmatter ADR", std_sections()),
        },
        BuiltinArchetype {
            name: "legacy-madr2",
            format: FormatVersion::V1Madr2,
            template_j2: TPL_LEGACY_MADR2,
            schema: schema_with(
                "Legacy MADR 2.1.2 bullet metadata ADR (pyadr compatible)",
                vec![
                    sec("Context and Problem Statement", &["Context"]),
                    sec("Decision Outcome", &["Decision"]),
                ],
            ),
        },
    ]
}

/// Looks up a built-in archetype by exact lowercase name.
pub fn find_builtin(name: &str) -> Option<BuiltinArchetype> {
    all_builtins().into_iter().find(|b| b.name == name)
}
