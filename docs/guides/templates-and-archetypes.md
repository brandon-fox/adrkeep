# Templates & Archetypes

An archetype is a named ADR template: a sandboxed Jinja2 template (`template.md.j2`, rendered with `minijinja`) plus an optional governance contract (`schema.yaml`) that `adrkeep audit` enforces as rule `ADR004`.

## Supported Archetypes (v0.1)

| Archetype | Format | Required Frontmatter | Required Sections (`##`) | Used For |
| :--- | :--- | :--- | :--- | :--- |
| `default` | Format v2 (YAML frontmatter) | `status`, `date` | `Context`, `Decision`, `Consequences` | New `.adr.toml` repositories |
| `legacy-madr2` | Format v1 (MADR 2.1.2) | `* Status:`, `* Date:` | `Context and Problem Statement`, `Decision Outcome` | `pyadr` repositories; auto-selected for Format v1 |

### MADR archetypes (experimental)

These render MADR section layouts inside Format v2 frontmatter and are experimental until ADR-0008 is amended to cover them.

| Archetype | Based on | Required Sections (`##`) |
| :--- | :--- | :--- |
| `madr-2` | MADR 2.1.2 | `Context and Problem Statement`, `Decision Outcome` |
| `madr-3` | MADR 3.0.0 full | `Context and Problem Statement`, `Considered Options`, `Decision Outcome` |
| `madr-4` | MADR 4.0.0 full (`Decision Drivers` appears when drivers are given) | same as `madr-3` |
| `madr-4-minimal` | MADR 4.0.0 minimal | same as `madr-3` |

MADR's bare variants are not shipped: their empty sections would fail the audit's placeholder rules. Unfilled MADR tokens such as `{short title` are rejected as `ADR005`.

Pick the project template when creating the repository with `adrkeep init --template <name>`, which records it as `default_archetype` (an unknown name exits `2` before any file is written).

### The template is an ADR

`adrkeep init` (Format v2) writes two accepted records: `0000` records the decision to use ADRs, and `0001` records the template you chose (`decides: template`, `template: <name>`). A repository that already has records is never renumbered, so it gets no `0001` until you propose one. The `pyadr` persona keeps pyadr's own output.

To change the template, propose it as a decision and accept it:

```bash
adrkeep propose --type template-decision --template madr-4-minimal
adrkeep accept
```

Accepting supersedes the previous template record and then updates `default_archetype` in `.adr.toml`. Each file is written atomically, but the three writes are not one transaction. If a run is interrupted, run `adrkeep accept` again to finish the switch.

Choose one explicitly with `adrkeep propose "Title" --type <archetype>`, or set `default_archetype` in [Configuration](../getting-started/configuration.md).

Inspect what is installed and which tier each archetype resolves from:

```bash
adrkeep templates list
adrkeep templates show default
```

!!! note "Deferred past v0.1"
    Organization template packs (`template_pack_dir`) are in the binary but outside the v0.1 contract per [ADR-0008](../adr/0008-scope-v0-1-to-the-pyadr-replacement-core.md), so they are not documented here. The `security-waiver`, `data-contract`, `vendor-eval` and `rfc-lite` archetypes were removed. If your ADRs use one, add it back as a repo-local archetype: create `docs/adr/.templates/<name>/template.md.j2` and `schema.yaml`, taking the template text (`TPL_<NAME>`) and schema fields (`all_builtins()`) from [`builtins.rs` at the `pre-deferred-removal` tag](https://github.com/brandon-fox/adrkeep/blob/pre-deferred-removal/crates/adrkeep-core/src/templates/builtins.rs). This repository does that for `vendor-eval`; copy its [`.templates/vendor-eval/`](https://github.com/brandon-fox/adrkeep/tree/main/docs/adr/.templates/vendor-eval) as the file layout.

---

## Sandboxed Template Variables

Templates run inside a `minijinja::Environment` with a fuel limit of `50_000` operations and no filesystem loader (runaway loops and `include`/`extends` escapes fail cleanly).

Available template context variables:

* `title`, `status`, `date`, `archetype`
* `owners`, `deciders`, `tags`, `affects` (lists of strings)
* `review_after` (optional `YYYY-MM-DD` string)
* `context`, `decision`, `consequences` (prose strings)
* `options` (considered options; defaults to the title) and `drivers` (decision drivers; the MADR section is omitted when empty), both lists of strings

---

## Repo-Local Overrides

A directory `<records_dir>/.templates/<name>/` containing `template.md.j2` (and optionally `schema.yaml`) takes precedence over the built-in archetype of the same name. Without a local `schema.yaml`, an override of a built-in name inherits the built-in schema. Overrides and brand-new custom archetypes work today but are not part of the v0.1 contract; treat them as experimental.
