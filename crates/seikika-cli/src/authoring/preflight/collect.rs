//! Which connectors a path lookup needs (D01M9BVQAFQE5Y28QEK0QM8VC4M). Preflight answers for the
//! subjects at one path, so it collects in two rounds: the connectors that can establish a subject
//! there, then the connectors whose records reach the subjects' scores. A connector outside both
//! cannot change the answer, so it neither delays nor breaks the lookup.
use seikika_model::Manifest;
use std::collections::BTreeSet;
use std::path::Path;

/// Round one: connectors that can put a subject at `path`. Those with path selectors
/// (`PATH_RECORDS`) name a record by its path; a runner can when a kind may take its `path` field
/// from it, which is how `observed_subjects` recognises a runner's subject. For a definition file,
/// the runners that describe the portal's own definitions do too. A subject exists only once its
/// kind's identity sources report it, so those connectors join the round as well.
pub(super) fn observers(
    m: &Manifest,
    path: &Path,
    portal: &Path,
    skip: &[String],
) -> BTreeSet<String> {
    let mut found: BTreeSet<String> = m
        .connectors
        .iter()
        .filter(|c| {
            super::path_records(&c.package).is_some()
                || (c.package == "builtin:runner" && sets_path(m, &c.name))
        })
        .map(|c| c.name.clone())
        .collect();
    if super::standards::definition_path(path) {
        found.extend(
            super::standards::catalog_sources(m, portal, skip)
                .into_iter()
                .map(|(connector, _)| connector),
        );
    }
    let identity: Vec<String> = m
        .kinds
        .iter()
        .filter(|k| k.map.iter().any(|r| found.contains(r.from_parts().0)))
        .flat_map(|k| &k.identity_from)
        .filter_map(|source| source.strip_prefix("connector:"))
        .map(str::to_owned)
        .collect();
    found.extend(identity);
    found
}

fn sets_path(m: &Manifest, connector: &str) -> bool {
    let label = format!("connector:{connector}");
    m.kinds.iter().any(|k| {
        let sources = k.sources.fields.get("path").unwrap_or(&k.sources.default);
        k.fields.contains_key("path")
            && sources.contains(&label)
            && k.map
                .iter()
                .any(|r| r.from_parts().0 == connector && r.source_label() == label)
    })
}

/// Round two: connectors whose records can reach the scores, campaigns and rubrics of entities of
/// `subjects`. A score reads its entity and policy; the entity's computed fields read the entities
/// related to it; CODEOWNERS authority reads groups; a scorecard over `cards` reads every other
/// scorecard; and a campaign's progress reads each scorecard it includes. Everything those kinds
/// map from is collected, so their entities are the ones a full report would have.
pub(super) fn feeding(m: &Manifest, subjects: &BTreeSet<String>) -> BTreeSet<String> {
    // Kinds whose scores matter, and kinds whose base fields are read through relations.
    let mut scored: BTreeSet<&str> = BTreeSet::new();
    let mut based: BTreeSet<&str> = BTreeSet::new();
    let mut queue: Vec<&str> = subjects.iter().map(String::as_str).collect();
    let kind_of = |name: &str| {
        m.scorecards
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.kind.as_str())
    };
    while let Some(kind) = queue.pop() {
        if !scored.insert(kind) {
            continue;
        }
        let cards: Vec<_> = m.scorecards.iter().filter(|s| s.kind == kind).collect();
        if cards.iter().any(|s| seikika_derive::reads_cards(s)) {
            queue.extend(
                m.scorecards
                    .iter()
                    .filter(|s| !seikika_derive::reads_cards(s))
                    .map(|s| s.kind.as_str()),
            );
        }
        for c in m.campaigns.iter().filter(|c| {
            c.includes
                .iter()
                .any(|i| kind_of(&i.scorecard) == Some(kind))
        }) {
            queue.extend(c.includes.iter().filter_map(|i| kind_of(&i.scorecard)));
        }
        let Some(k) = m.kinds.iter().find(|k| k.name == kind) else {
            continue;
        };
        if k.fields.values().any(|f| f.computed.is_some()) {
            based.extend(
                m.kinds
                    .iter()
                    .filter(|from| from.relations.values().any(|r| r.to == kind))
                    .map(|from| from.name.as_str()),
            );
        }
        if k.fields.values().any(|f| f.authority.is_some()) {
            based.insert("Group");
        }
    }
    let mut connectors: BTreeSet<String> = m
        .kinds
        .iter()
        .filter(|k| scored.contains(k.name.as_str()) || based.contains(k.name.as_str()))
        .flat_map(|k| &k.map)
        .map(|r| r.from_parts().0.to_owned())
        .collect();
    connectors.extend(
        m.scorecards
            .iter()
            .filter(|s| scored.contains(s.kind.as_str()))
            .flat_map(|s| &s.rules)
            .filter_map(|r| r.data_from.clone()),
    );
    connectors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn portal() -> Manifest {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.seikika");
        let source = seikika_model::load::load(&root).unwrap();
        crate::portal::manifest_from(&source).unwrap()
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_file_needs_neither_coverage_nor_review_nor_tests() {
        let m = portal();
        let first = observers(
            &m,
            Path::new("npm/report-ui/src/lib/standing.ts"),
            Path::new(".seikika"),
            &[],
        );
        assert!(first.contains("workspace") && first.contains("maintainer"));
        // A runner that owns paths can name the file; one that only adds facts to a kind cannot.
        assert!(first.contains("maintainer-shell") && first.contains("maintainer-task-runner"));
        let needed = feeding(&m, &set(&["File"]));
        for slow in [
            "rust-coverage",
            "js-coverage",
            "maintainer-review",
            "runner",
            "ci-lint",
        ] {
            assert!(
                !first.contains(slow) && !needed.contains(slow),
                "{slow} cannot change a File's standards"
            );
        }
    }

    #[test]
    fn a_crate_collects_its_coverage() {
        let needed = feeding(&portal(), &set(&["Crate"]));
        assert!(needed.contains("rust-coverage"), "{needed:?}");
    }

    #[test]
    fn a_scorecard_over_cards_reads_every_constituent() {
        let m = portal();
        let Some(aggregate) = m.scorecards.iter().find(|s| seikika_derive::reads_cards(s)) else {
            return;
        };
        let needed = feeding(&m, &set(&[aggregate.kind.as_str()]));
        let every: BTreeSet<String> = m
            .kinds
            .iter()
            .filter(|k| {
                m.scorecards
                    .iter()
                    .any(|s| s.kind == k.name && !seikika_derive::reads_cards(s))
            })
            .flat_map(|k| &k.map)
            .map(|r| r.from_parts().0.to_owned())
            .collect();
        assert!(
            every.is_subset(&needed),
            "{:?}",
            every.difference(&needed).collect::<Vec<_>>()
        );
    }
}
