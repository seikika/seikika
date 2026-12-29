//! Which connectors an assessment command has to run. One that nothing in scope reads, such as a
//! runner that tests every crate, then costs nothing.

use super::Check;
use std::collections::BTreeSet;

/// The connectors `assess check` leaves out: those `--skip` names, and every in-image connector
/// the output doesn't need. A slow one, such as a runner that tests every crate, then costs
/// nothing when no rubric's subjects or versions come from it.
///
/// - A listing needs what its rubrics read. A queue also routes reviews by the facts of the
///   reserved connectors and names each subject's `path`.
/// - Briefs carry every field of the entity, and a computed one can turn wrong without its source,
///   so they run them all. The ones no rubric reads are named first, with the option to skip them.
/// - A campaign's progress and gate read scorecards, so it runs them all.
pub(super) fn check_skip(options: &Check, m: &seikika_model::Manifest) -> Vec<String> {
    let mut skip = options.skip.clone();
    if options.fixtures || options.campaign.is_some() {
        return skip;
    }
    let Some(needed) = needed_connectors(m, options.queue) else {
        return skip;
    };
    let unneeded: Vec<String> = m
        .connectors
        .iter()
        .filter(|c| c.runtime == "in-image" && !needed.contains(&c.name))
        .filter(|c| !(options.queue && c.reserved) && !skip.contains(&c.name))
        .map(|c| c.name.clone())
        .collect();
    if unneeded.is_empty() {
        return skip;
    }
    if options.with_briefs {
        eprintln!(
            "seikika assess check: no rubric reads {}, but briefs can include \
             their facts. To save the time and do without those facts, and any computed from \
             them, add --skip {}",
            unneeded.join(", "),
            unneeded.join(",")
        );
        return skip;
    }
    eprintln!(
        "seikika assess check: not running {} (no rubric reads them)",
        unneeded.join(", ")
    );
    skip.extend(unneeded);
    skip
}

/// The connectors a rubric listing reads: those that create the entities of each rubric's kind
/// (`identityFrom`) and those that supply the fields its freshness depends on (the subject, the
/// scope field and each criterion's evidence fields), from the kind's `sources`. A computed field
/// needs what its expression reads. With `path`, also where a kind's `path` comes from.
///
/// Every rubric counts, whatever `--rubric` names, because each recorded assessment is checked
/// against its subject. `None` when the manifest can't tell (an undeclared field, or an expression
/// that reads related entities or an entity by index), so every connector runs.
fn needed_connectors(m: &seikika_model::Manifest, path: bool) -> Option<BTreeSet<String>> {
    let mut needed = BTreeSet::new();
    for r in &m.rubrics {
        let kind = m.kinds.iter().find(|k| k.name == r.kind)?;
        needed.extend(kind.identity_from.iter().filter_map(|id| connector_of(id)));
        let evidence = r
            .criteria
            .iter()
            .flat_map(|c| c.evidence_fields.iter().map(String::as_str));
        let path = (path && kind.fields.contains_key("path")).then_some("path");
        for field in std::iter::once(r.subject())
            .chain(r.scope_field.as_deref())
            .chain(path)
            .chain(evidence)
        {
            field_connectors(kind, field, 0, &mut needed)?;
        }
    }
    Some(needed)
}

fn connector_of(source: &str) -> Option<String> {
    source.strip_prefix("connector:").map(str::to_owned)
}

/// Add the connectors `field` of `kind` comes from; `None` when that can't be told.
fn field_connectors(
    kind: &seikika_model::manifest::Kind,
    field: &str,
    depth: u8,
    needed: &mut BTreeSet<String>,
) -> Option<()> {
    let declared = kind.fields.get(field)?;
    let Some(expr) = &declared.computed else {
        let sources = kind
            .sources
            .fields
            .get(field)
            .unwrap_or(&kind.sources.default);
        needed.extend(sources.iter().filter_map(|s| connector_of(s)));
        return Some(());
    };
    if depth > 8
        || ["inbound", "outbound", "related", "entity["]
            .iter()
            .any(|w| expr.contains(w))
    {
        return None;
    }
    for read in entity_reads(expr) {
        // `entity.meta.inReview` is the extension field `meta.inReview`, else a nested value.
        let name = if kind.fields.contains_key(read) {
            read
        } else {
            read.split('.').next().unwrap_or(read)
        };
        field_connectors(kind, name, depth + 1, needed)?;
    }
    Some(())
}

/// The `entity.<name>` and `entity.<namespace>.<name>` paths an expression reads.
fn entity_reads(expr: &str) -> Vec<&str> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut reads = Vec::new();
    for (at, _) in expr.match_indices("entity.") {
        if expr[..at].chars().next_back().is_some_and(word) {
            continue;
        }
        let rest = &expr[at + "entity.".len()..];
        let mut end = rest.find(|c: char| !word(c)).unwrap_or(rest.len());
        if rest[end..].starts_with('.') {
            let after = &rest[end + 1..];
            let more = after.find(|c: char| !word(c)).unwrap_or(after.len());
            end += 1 + more;
        }
        reads.push(&rest[..end]);
    }
    reads
}

/// The connectors `assess brief` and `assess refresh` leave out: those `--skip` names, and every
/// in-image connector that supplies nothing to the entities' kinds. A brief prints all of an entity's facts, so each
/// source of its kind runs, and so do those of the kinds whose relations its computed fields read.
pub(super) fn entity_skip(
    m: &seikika_model::Manifest,
    entities: &[String],
    rubric: Option<&str>,
    skip: &[String],
) -> Vec<String> {
    let mut skip = skip.to_vec();
    let Some(needed) = entity_connectors(m, entities, rubric) else {
        return skip;
    };
    let unneeded: Vec<String> = m
        .connectors
        .iter()
        .filter(|c| c.runtime == "in-image" && !needed.contains(&c.name))
        .filter(|c| !skip.contains(&c.name))
        .map(|c| c.name.clone())
        .collect();
    if !unneeded.is_empty() {
        eprintln!(
            "seikika assess: not running {} (they supply nothing to what the brief reads)",
            unneeded.join(", ")
        );
    }
    skip.extend(unneeded);
    skip
}

/// `None` when the manifest can't tell: an entity whose kind isn't known before its connector
/// runs, the portal itself (its brief reads every kind), or a kind any connector may supply.
fn entity_connectors(
    m: &seikika_model::Manifest,
    entities: &[String],
    rubric: Option<&str>,
) -> Option<BTreeSet<String>> {
    let (mut needed, mut seen) = (BTreeSet::new(), BTreeSet::new());
    for entity in entities {
        let kind = match rubric {
            Some(name) => &m.rubrics.iter().find(|r| r.name == name)?.kind,
            None => &named_kind(m, entity)?.name,
        };
        kind_connectors(m, kind, &mut seen, &mut needed)?;
    }
    Some(needed)
}

/// The kind an id's prefix names, when the portal follows that convention: `site-page:…` is a
/// `SitePage`. The prefix is the mapping's choice, so only a kind that has a rubric counts.
pub(super) fn named_kind<'m>(
    m: &'m seikika_model::Manifest,
    entity: &str,
) -> Option<&'m seikika_model::manifest::Kind> {
    let prefix = entity.split_once(':')?.0.replace('-', "");
    m.kinds.iter().find(|k| {
        k.name.eq_ignore_ascii_case(&prefix) && m.rubrics.iter().any(|r| r.kind == k.name)
    })
}

/// The connectors that create a kind's entities, set a field of them, or map records into them.
pub(super) fn suppliers(kind: &seikika_model::manifest::Kind) -> BTreeSet<String> {
    let sources = kind
        .identity_from
        .iter()
        .chain(&kind.sources.default)
        .chain(kind.sources.fields.values().flatten())
        .filter_map(|source| connector_of(source));
    let mapped = kind
        .map
        .iter()
        .filter_map(|rule| rule.from.split_once('/'))
        .map(|(connector, _)| connector.to_owned());
    sources.chain(mapped).collect()
}

/// Add every connector that supplies `name`, and those that supply the kinds related to it through
/// a relation one of its computed fields reads.
fn kind_connectors(
    m: &seikika_model::Manifest,
    name: &str,
    seen: &mut BTreeSet<String>,
    needed: &mut BTreeSet<String>,
) -> Option<()> {
    if !seen.insert(name.to_owned()) {
        return Some(());
    }
    if name == "Portal" {
        return None;
    }
    let kind = m.kinds.iter().find(|k| k.name == name)?;
    let suppliers = suppliers(kind);
    if suppliers.iter().any(|name| name.contains('*')) {
        return None;
    }
    needed.extend(suppliers);
    for expr in kind.fields.values().filter_map(|f| f.computed.as_deref()) {
        for (side, relation) in relation_reads(expr)? {
            let mut found = false;
            for other in &m.kinds {
                let declared = other
                    .relations
                    .iter()
                    .filter(|(name, _)| names_relation(name, relation));
                for (_, edge) in declared {
                    found = true;
                    kind_connectors(m, &other.name, seen, needed)?;
                    // Its targets are the entities read; the other side's target is this kind.
                    let targets = edge.to.iter().filter(|_| side != "inbound");
                    for target in targets {
                        kind_connectors(m, target, seen, needed)?;
                    }
                }
            }
            if !found {
                return None;
            }
        }
    }
    Some(())
}

/// Whether the declared relation `declared`, which an extension prefixes with its namespace, is
/// the one an expression calls `read`.
fn names_relation(declared: &str, read: &str) -> bool {
    declared == read || declared.rsplit('.').next() == Some(read)
}

/// The relations an expression reads as `inbound.NAME` or `outbound.NAME`; `None` when it reads
/// related entities in a way that doesn't name the relation.
fn relation_reads(expr: &str) -> Option<Vec<(&str, &str)>> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut reads = Vec::new();
    for side in ["inbound", "outbound", "related", "paths"] {
        for (at, _) in expr.match_indices(side) {
            let after = &expr[at + side.len()..];
            if expr[..at]
                .chars()
                .next_back()
                .is_some_and(|c| word(c) || c == '.')
                || after.starts_with(word)
            {
                continue;
            }
            let name = after.strip_prefix('.')?;
            reads.push((
                side,
                &name[..name.find(|c: char| !word(c)).unwrap_or(name.len())],
            ));
        }
    }
    Some(reads)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(criterion_fields: &str, flag: &str) -> seikika_model::Manifest {
        let yaml = format!(
            "apiVersion: seikika.com/v1\nportal: {{name: t, owner: group:t, seikika: \">=0.1\"}}\nconnectors:\n  - {{name: files, package: builtin:workspace, runtime: in-image, records: [doc]}}\n  - {{name: slow, package: builtin:runner, runtime: in-image, records: [test]}}\nkinds:\n  - name: Doc\n    identityFrom: [connector:files]\n    fields:\n      hash: {{type: string}}\n      tests: {{type: object}}\n      inScope: {{type: boolean, computed: \"{flag}\"}}\n    sources:\n      default: [connector:files]\n      fields: {{tests: [connector:slow]}}\nrubrics:\n  - name: doc-review\n    kind: Doc\n    scopeField: inScope\n    criteria:\n      - {{name: clear, question: Is it clear?{criterion_fields}}}\n"
        );
        serde_norway::from_str(&yaml).unwrap_or_else(|e| panic!("{e}\n{yaml}"))
    }

    #[test]
    fn a_listing_needs_only_the_connectors_its_subjects_and_versions_come_from() {
        let m = manifest("", "entity.hash != ''");
        let needed = needed_connectors(&m, false).unwrap();
        assert_eq!(needed, BTreeSet::from(["files".to_owned()]));
    }

    #[test]
    fn evidence_fields_bring_in_their_connector() {
        let m = manifest(", evidenceFields: [hash, tests]", "entity.hash != ''");
        let needed = needed_connectors(&m, false).unwrap();
        assert_eq!(
            needed,
            BTreeSet::from(["files".to_owned(), "slow".to_owned()])
        );
        // A computed scope field needs what it reads.
        let m = manifest("", "has(entity.tests)");
        assert!(needed_connectors(&m, false).unwrap().contains("slow"));
    }

    #[test]
    fn a_queue_needs_the_connector_that_supplies_the_path() {
        let mut m = manifest("", "entity.hash != ''");
        let kind = m.kinds.iter_mut().find(|k| k.name == "Doc").unwrap();
        let tests = kind.fields["tests"].clone();
        kind.fields.insert("path".into(), tests);
        let slow = vec!["connector:slow".to_owned()];
        kind.sources.fields.insert("path".into(), slow);
        assert!(!needed_connectors(&m, false).unwrap().contains("slow"));
        assert!(needed_connectors(&m, true).unwrap().contains("slow"));
    }

    #[test]
    fn what_the_manifest_cannot_tell_runs_every_connector() {
        let m = manifest("", "inbound.reviews.size() > 0");
        assert_eq!(needed_connectors(&m, false), None);
        let m = manifest("", "entity['tests'] != null");
        assert_eq!(needed_connectors(&m, false), None);
        let m = manifest(", evidenceFields: [notDeclared]", "true");
        assert_eq!(needed_connectors(&m, false), None);
    }

    #[test]
    fn reads_plain_and_namespaced_entity_fields() {
        let reads = entity_reads("entity.portal == 'x' && entity.meta.inReview && myentity.y");
        assert_eq!(reads, ["portal", "meta.inReview"]);
        assert_eq!(entity_reads("size(entity.tags)"), ["tags"]);
    }

    #[test]
    fn a_brief_needs_every_source_of_its_kind_and_of_the_kinds_it_reads() {
        let entity = ["doc:a".to_owned()];
        let m = manifest("", "true");
        let needed = entity_connectors(&m, &entity, None).unwrap();
        assert_eq!(
            needed,
            BTreeSet::from(["files".to_owned(), "slow".to_owned()])
        );
        // A relation it follows outward brings in what supplies the target.
        let mut m = manifest("", "outbound.uses.size() > 0");
        let mut tool = m.kinds[0].clone();
        tool.name = "Tool".into();
        tool.identity_from = vec!["connector:tools".into()];
        tool.fields.remove("inScope");
        let to = r#"{"to": "Tool"}"#;
        let uses = serde_json::from_str(to).unwrap();
        m.kinds[0].relations.insert("uses".into(), uses);
        m.kinds.push(tool);
        let needed = entity_connectors(&m, &entity, None).unwrap();
        assert!(needed.contains("tools"));
        // A relation nobody declares, an unknown kind and the portal can't be narrowed.
        let m = manifest("", "inbound.reviews.size() > 0");
        assert_eq!(entity_connectors(&m, &entity, None), None);
        for id in ["other:a", "portal:t", "plain"] {
            assert_eq!(entity_connectors(&m, &[id.to_owned()], None), None, "{id}");
        }
    }

    #[test]
    fn an_expression_names_the_relations_it_reads() {
        let read = |expr| relation_reads(expr);
        assert_eq!(
            read("inbound.assesses.size() == 0 ? '' : outbound.uses[0].inbound"),
            Some(vec![("inbound", "assesses"), ("outbound", "uses")])
        );
        assert_eq!(read("entity.inbound + entity.relatedCount"), Some(vec![]));
        assert_eq!(read("inbound['assesses'].size()"), None);
    }
}
