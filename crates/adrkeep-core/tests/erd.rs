//! Keeps the data-model diagram in `docs/ERD.md` generated from `src/models.rs`.
//!
//! Every `pub struct` in `models.rs` becomes an entity, every `pub` field an attribute,
//! and every field whose type is another of those structs a relationship. The test
//! rewrites the block between the `BEGIN GENERATED: erd` and `END GENERATED: erd`
//! markers and fails when the committed page differs. Regenerate with:
//!
//! ```text
//! UPDATE_DOCS=1 cargo test -p adrkeep-core --test erd
//! ```

use std::path::{Path, PathBuf};

const BEGIN: &str = "<!-- BEGIN GENERATED: erd";
const END: &str = "<!-- END GENERATED: erd -->";

struct Field {
    name: String,
    ty: String,
}

struct Entity {
    name: String,
    fields: Vec<Field>,
}

/// Public structs with named fields, in source order.
fn parse_structs(src: &str) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut current: Option<Entity> = None;
    for line in src.lines() {
        if let Some(rest) = line.strip_prefix("pub struct ") {
            // Only one-line named-field declarations are supported. Fail on any other
            // form (tuple, unit, `where` clause, brace on the next line) rather than
            // leave a public model out of the diagram silently.
            assert!(
                rest.trim_end().ends_with('{'),
                "erd.rs cannot parse `pub struct {rest}`; extend parse_structs for this form"
            );
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            current = Some(Entity {
                name,
                fields: Vec::new(),
            });
            continue;
        }
        let Some(entity) = current.as_mut() else {
            continue;
        };
        if line == "}" {
            out.extend(current.take());
        } else if let Some(field) = line.strip_prefix("    pub ") {
            if let Some((name, ty)) = field.trim_end_matches(',').split_once(": ") {
                entity.fields.push(Field {
                    name: name.to_owned(),
                    ty: ty.to_owned(),
                });
            }
        }
    }
    out
}

fn strip<'a>(ty: &'a str, wrapper: &str) -> Option<&'a str> {
    ty.strip_prefix(wrapper)?
        .strip_prefix('<')?
        .strip_suffix('>')
}

fn scalar(ty: &str) -> &str {
    match ty {
        "String" => "string",
        "bool" => "bool",
        "u8" | "u32" | "usize" | "i32" => "int",
        other => other,
    }
}

/// The mermaid `erDiagram` body, without the code fence.
fn render(entities: &[Entity]) -> String {
    let is_entity = |ty: &str| entities.iter().any(|e| e.name == ty);
    let mut blocks = String::from("erDiagram\n");
    let mut links = String::new();
    for entity in entities {
        blocks.push_str(&format!("    {} {{\n", entity.name));
        for field in &entity.fields {
            let (inner, optional) = match strip(&field.ty, "Option") {
                Some(inner) => (inner, true),
                None => (field.ty.as_str(), false),
            };
            let (inner, many) = match strip(inner, "Vec") {
                Some(inner) => (inner, true),
                None => (inner, false),
            };
            if is_entity(inner) {
                let card = match (many, optional) {
                    (true, _) => "o{",
                    (false, true) => "o|",
                    (false, false) => "||",
                };
                links.push_str(&format!(
                    "    {} ||--{card} {inner} : {}\n",
                    entity.name, field.name
                ));
                continue;
            }
            let ty = format!("{}{}", scalar(inner), if many { "[]" } else { "" });
            let note = if optional { " \"optional\"" } else { "" };
            blocks.push_str(&format!("        {ty} {}{note}\n", field.name));
        }
        blocks.push_str("    }\n");
    }
    blocks + &links
}

/// Replaces the lines between the markers in `doc`.
fn rewrite(doc: &str, body: &str) -> Option<String> {
    let start = doc.find(BEGIN)?;
    let after_marker = start + doc[start..].find('\n')? + 1;
    let end = after_marker + doc[after_marker..].find(END)?;
    Some(format!(
        "{}```mermaid\n{body}```\n{}",
        &doc[..after_marker],
        &doc[end..]
    ))
}

fn repo_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

#[test]
fn erd_matches_models() {
    let src = std::fs::read_to_string(repo_path("src/models.rs")).expect("read models.rs");
    let body = render(&parse_structs(&src));
    let path = repo_path("../../docs/ERD.md");
    let actual = std::fs::read_to_string(&path)
        .expect("read docs/ERD.md")
        .replace("\r\n", "\n");
    let expected =
        rewrite(&actual, &body).unwrap_or_else(|| panic!("docs/ERD.md lacks the erd markers"));
    if actual == expected {
        return;
    }
    if std::env::var_os("UPDATE_DOCS").is_some() {
        std::fs::write(&path, expected).expect("write docs/ERD.md");
        return;
    }
    panic!(
        "docs/ERD.md is out of date with crates/adrkeep-core/src/models.rs.\n\
         Regenerate it: UPDATE_DOCS=1 cargo test -p adrkeep-core --test erd"
    );
}

#[test]
#[should_panic(expected = "cannot parse")]
fn unsupported_struct_forms_fail_loudly() {
    parse_structs("pub struct Id(String);\n");
}

#[test]
fn render_maps_types_and_relations() {
    let src = "pub struct A {\n    pub id: String,\n    pub n: Option<usize>,\n    pub tags: Vec<String>,\n    pub bs: Vec<B>,\n}\n\npub struct B {\n    pub ok: bool,\n}\n";
    assert_eq!(
        render(&parse_structs(src)),
        "erDiagram\n    A {\n        string id\n        int n \"optional\"\n        string[] tags\n    }\n    B {\n        bool ok\n    }\n    A ||--o{ B : bs\n"
    );
}
