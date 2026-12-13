//! Tier-3 built-in ADR archetypes embedded directly into the `adrkeep` binary.
//!
//! Ships ten ready-to-use archetypes: `default`, `legacy-madr2`, `madr-2`, `madr-3`, `madr-4`,
//! `madr-4-minimal`, `security-waiver`, `data-contract`, `vendor-eval`, and `rfc-lite`.

use crate::models::FormatVersion;

use super::schema::{
    default_forbidden_placeholders, ArchetypeSchema, FieldType, FrontmatterFieldConstraint,
    SectionConstraint,
};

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

fn fm(key: &str, field_type: FieldType, min_items: Option<usize>) -> FrontmatterFieldConstraint {
    FrontmatterFieldConstraint {
        key: key.to_string(),
        field_type,
        required: true,
        min_items,
    }
}

fn std_sections() -> Vec<SectionConstraint> {
    vec![
        sec("Context", &["Context and Problem Statement"]),
        sec("Decision", &["Decision Outcome"]),
        sec("Consequences", &[]),
    ]
}

fn madr_schema(description: &str, sections: Vec<SectionConstraint>) -> ArchetypeSchema {
    let mut schema = schema_with(description, None, Vec::new(), sections);
    schema
        .forbid_placeholders
        .extend(MADR_PLACEHOLDERS.iter().map(|t| (*t).to_string()));
    schema
}

fn madr_sections(include_options: bool) -> Vec<SectionConstraint> {
    let mut out = vec![sec("Context and Problem Statement", &["Context"])];
    if include_options {
        out.push(sec("Considered Options", &[]));
    }
    out.push(sec("Decision Outcome", &["Decision"]));
    out
}

fn schema_with(
    description: &str,
    max_ttl_days: Option<u32>,
    required_frontmatter: Vec<FrontmatterFieldConstraint>,
    required_sections: Vec<SectionConstraint>,
) -> ArchetypeSchema {
    ArchetypeSchema {
        description: Some(description.to_string()),
        max_ttl_days,
        forbid_placeholders: default_forbidden_placeholders(),
        required_frontmatter,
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

const TPL_TEMPLATE_DECISION: &str = "\
---
status: {{ status }}
date: {{ date }}
archetype: {{ archetype }}
decides: template
template: {{ template }}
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

// Unfilled MADR skeleton tokens: a record that still carries one is an unproven gap.
const MADR_PLACEHOLDERS: &[&str] = &[
    "{short title",
    "{Describe",
    "{title of option",
    "{decision driver",
    "{list everyone",
    "{YYYY-MM-DD",
];

// Optional v2 metadata shared by every MADR archetype so `propose` flags (owners, tags,
// affects, review_after) survive rendering instead of being silently dropped.
macro_rules! madr_meta {
    () => {
        "{% if owners %}owners:\n{% for o in owners %}  - {{ o | tojson }}\n{% endfor %}{% endif %}\
{% if tags %}tags:\n{% for t in tags %}  - {{ t | tojson }}\n{% endfor %}{% endif %}\
{% if affects %}affects:\n{% for a in affects %}  - {{ a | tojson }}\n{% endfor %}{% endif %}\
{% if review_after %}review_after: {{ review_after }}\n{% endif %}"
    };
}

const TPL_MADR2: &str = concat!(
    "\
---
status: {{ status }}
date: {{ date }}
archetype: madr-2
{% if deciders %}deciders:
{% for d in deciders %}  - {{ d | tojson }}
{% endfor %}{% endif %}",
    madr_meta!(),
    "---

# {{ title }}

## Context and Problem Statement

{{ context }}
{% if drivers %}
## Decision Drivers

{% for d in drivers %}* {{ d }}
{% endfor %}{% endif %}
## Considered Options

{% for o in options %}* {{ o }}
{% endfor %}
## Decision Outcome

{{ decision }}

### Positive Consequences

{{ consequences }}
"
);

const TPL_MADR3: &str = concat!(
    "\
---
status: {{ status }}
date: {{ date }}
archetype: madr-3
{% if deciders %}deciders:
{% for d in deciders %}  - {{ d | tojson }}
{% endfor %}{% endif %}",
    madr_meta!(),
    "---

# {{ title }}

## Context and Problem Statement

{{ context }}
{% if drivers %}
## Decision Drivers

{% for d in drivers %}* {{ d }}
{% endfor %}{% endif %}
## Considered Options

{% for o in options %}* {{ o }}
{% endfor %}
## Decision Outcome

{{ decision }}

### Consequences

{{ consequences }}
"
);

const TPL_MADR4: &str = concat!(
    "\
---
status: {{ status }}
date: {{ date }}
archetype: madr-4
{% if deciders %}decision-makers:
{% for d in deciders %}  - {{ d | tojson }}
{% endfor %}{% endif %}",
    madr_meta!(),
    "---

# {{ title }}

## Context and Problem Statement

{{ context }}
{% if drivers %}
## Decision Drivers

{% for d in drivers %}* {{ d }}
{% endfor %}{% endif %}
## Considered Options

{% for o in options %}* {{ o }}
{% endfor %}
## Decision Outcome

{{ decision }}

### Consequences

{{ consequences }}
"
);

const TPL_MADR4_MINIMAL: &str = concat!(
    "\
---
status: {{ status }}
date: {{ date }}
archetype: madr-4-minimal
{% if deciders %}decision-makers:
{% for d in deciders %}  - {{ d | tojson }}
{% endfor %}{% endif %}",
    madr_meta!(),
    "---

# {{ title }}

## Context and Problem Statement

{{ context }}

## Considered Options

{% for o in options %}* {{ o }}
{% endfor %}
## Decision Outcome

{{ decision }}

### Consequences

{{ consequences }}
"
);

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

const TPL_SECURITY_WAIVER: &str = "\
---
status: {{ status }}
date: {{ date }}
archetype: security-waiver
review_after: {{ review_after }}
owners:
{% for o in owners %}  - {{ o | tojson }}
{% endfor %}---

# {{ title }}

## Context

{{ context }}

## Decision

{{ decision }}

## Consequences

{{ consequences }}

## Security Risk & Mitigations

Document residual risk, compensating controls, and sunset plan before expiry.
";

const TPL_DATA_CONTRACT: &str = "\
---
status: {{ status }}
date: {{ date }}
archetype: data-contract
owners:
{% for o in owners %}  - {{ o | tojson }}
{% endfor %}affects:
{% for a in affects %}  - {{ a | tojson }}
{% endfor %}---

# {{ title }}

## Context

{{ context }}

## Decision

{{ decision }}

## Schema & Compatibility

Specify wire/storage schema evolution guarantees and consumer SLAs.

## Consequences

{{ consequences }}
";

const TPL_VENDOR_EVAL: &str = "\
---
status: {{ status }}
date: {{ date }}
archetype: vendor-eval
---

# {{ title }}

## Context

{{ context }}

## Decision

{{ decision }}

## Evaluated Alternatives

Summarize benchmark scores, TCO, and lock-in exit strategy.

## Consequences

{{ consequences }}
";

const TPL_RFC_LITE: &str = TPL_DEFAULT;

/// Returns all ten Tier-3 built-in ADR archetypes in canonical order.
pub fn all_builtins() -> Vec<BuiltinArchetype> {
    let waiver_sections = vec![
        sec("Context", &["Context and Problem Statement"]),
        sec("Decision", &["Decision Outcome"]),
        sec("Consequences", &[]),
        sec("Security Risk & Mitigations", &[]),
    ];
    let contract_sections = vec![
        sec("Context", &["Context and Problem Statement"]),
        sec("Decision", &["Decision Outcome"]),
        sec("Schema & Compatibility", &[]),
        sec("Consequences", &[]),
    ];
    let vendor_sections = vec![
        sec("Context", &["Context and Problem Statement"]),
        sec("Decision", &["Decision Outcome"]),
        sec("Evaluated Alternatives", &[]),
        sec("Consequences", &[]),
    ];

    vec![
        BuiltinArchetype {
            name: "default",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_DEFAULT,
            schema: schema_with(
                "Standard Format v2 YAML frontmatter ADR",
                None,
                Vec::new(),
                std_sections(),
            ),
        },
        BuiltinArchetype {
            name: "legacy-madr2",
            format: FormatVersion::V1Madr2,
            template_j2: TPL_LEGACY_MADR2,
            schema: schema_with(
                "Legacy MADR 2.1.2 bullet metadata ADR (pyadr compatible)",
                None,
                Vec::new(),
                vec![
                    sec("Context and Problem Statement", &["Context"]),
                    sec("Decision Outcome", &["Decision"]),
                ],
            ),
        },
        BuiltinArchetype {
            name: "madr-2",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_MADR2,
            schema: madr_schema(
                "MADR 2.1.2 sections in Format v2 frontmatter (migration target for MADR 2.1.2 records)",
                madr_sections(false),
            ),
        },
        BuiltinArchetype {
            name: "madr-3",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_MADR3,
            schema: madr_schema("MADR 3.0.0 full template", madr_sections(true)),
        },
        BuiltinArchetype {
            name: "madr-4",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_MADR4,
            schema: madr_schema("MADR 4.0.0 full template", madr_sections(true)),
        },
        BuiltinArchetype {
            name: "madr-4-minimal",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_MADR4_MINIMAL,
            schema: madr_schema("MADR 4.0.0 minimal template", madr_sections(true)),
        },
        BuiltinArchetype {
            name: "security-waiver",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_SECURITY_WAIVER,
            schema: schema_with(
                "Time-bounded security exception waiver (max 180-day TTL)",
                Some(180),
                vec![
                    fm("owners", FieldType::ListStr, Some(1)),
                    fm("review_after", FieldType::Date, None),
                ],
                waiver_sections,
            ),
        },
        BuiltinArchetype {
            name: "data-contract",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_DATA_CONTRACT,
            schema: schema_with(
                "Producer/consumer data contract requiring code scope globs",
                None,
                vec![
                    fm("owners", FieldType::ListStr, Some(1)),
                    fm("affects", FieldType::ListGlob, Some(1)),
                ],
                contract_sections,
            ),
        },
        BuiltinArchetype {
            name: "vendor-eval",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_VENDOR_EVAL,
            schema: schema_with(
                "Build-vs-buy vendor and technology evaluation record",
                None,
                Vec::new(),
                vendor_sections,
            ),
        },
        BuiltinArchetype {
            name: "template-decision",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_TEMPLATE_DECISION,
            schema: schema_with(
                "Records the ADR template in force (decides: template)",
                None,
                vec![fm("template", FieldType::String, None)],
                std_sections(),
            ),
        },
        BuiltinArchetype {
            name: "rfc-lite",
            format: FormatVersion::V2Frontmatter,
            template_j2: TPL_RFC_LITE,
            schema: schema_with(
                "Lightweight engineering RFC ADR",
                None,
                Vec::new(),
                std_sections(),
            ),
        },
    ]
}

/// Looks up a built-in archetype by exact lowercase name.
pub fn find_builtin(name: &str) -> Option<BuiltinArchetype> {
    all_builtins().into_iter().find(|b| b.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn madr_archetypes_are_registered_with_madr_placeholders() {
        for name in ["madr-2", "madr-3", "madr-4", "madr-4-minimal"] {
            let arch = find_builtin(name).expect("madr archetype");
            assert_eq!(arch.format, FormatVersion::V2Frontmatter, "{name}");
            assert!(
                arch.schema
                    .forbid_placeholders
                    .iter()
                    .any(|t| t == "{short title"),
                "{name} forbids MADR skeleton tokens"
            );
            assert!(
                arch.template_j2.contains(&format!("archetype: {name}")),
                "{name} template names itself"
            );
        }
    }

    #[test]
    fn madr_two_requires_only_the_two_sections_real_records_always_have() {
        let schema = find_builtin("madr-2").expect("madr-2").schema;
        let headings: Vec<_> = schema
            .required_sections
            .iter()
            .map(|s| s.heading.as_str())
            .collect();
        assert_eq!(
            headings,
            ["Context and Problem Statement", "Decision Outcome"]
        );
    }

    #[test]
    fn builtin_names_are_unique_and_safe() {
        let all = all_builtins();
        let mut names: Vec<_> = all.iter().map(|b| b.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
        assert!(names
            .iter()
            .all(|n| crate::templates::is_safe_archetype_name(n)));
    }
}
