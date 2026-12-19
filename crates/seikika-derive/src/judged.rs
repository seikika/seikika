//! Which rules an agent's judgement decides. A rule is *judged* when its check reads, directly or
//! through computed fields, a relation to entities mapped from `assessment` records (`seikika
//! assess`, D79): its outcome moves when an assessor's verdict does. Every other rule is a
//! deterministic check of facts a connector or tool measured. Reports mark the two apart.

use seikika_model::Manifest;
use std::collections::BTreeSet;

/// The reserved `Assessment` kind, which the core feeds from the portal's assessment files.
pub fn assessment_kinds(m: &Manifest) -> BTreeSet<&str> {
    crate::model_kinds::model_kinds(m)
        .into_iter()
        .filter(|(_, part)| *part == crate::model_kinds::ModelPart::Assessment)
        .map(|(kind, _)| kind)
        .collect()
}

/// `(scorecard, rule)` for every judged rule in `m`.
pub fn judged_rules(m: &Manifest) -> BTreeSet<(String, String)> {
    let assessed = assessment_kinds(m);
    let mut out = BTreeSet::new();
    if assessed.is_empty() {
        return out;
    }
    for sc in &m.scorecards {
        for r in &sc.rules {
            if m.kinds
                .iter()
                .filter(|kind| sc.targets_kind(kind))
                .any(|kind| {
                    reads_judgement(m, &assessed, &kind.name, &r.check, &mut BTreeSet::new())
                })
            {
                out.insert((sc.name.clone(), r.name.clone()));
            }
        }
    }
    out
}

/// Whether `cel`, evaluated on a `kind` entity, reads an assessment relation, following computed
/// fields (`seen` stops cycles).
fn reads_judgement(
    m: &Manifest,
    assessed: &BTreeSet<&str>,
    kind: &str,
    cel: &str,
    seen: &mut BTreeSet<String>,
) -> bool {
    let Ok(a) = seikika_expr::analysis::analyse(cel) else {
        return false;
    };
    let Some(k) = m.kinds.iter().find(|k| k.name == kind) else {
        return false;
    };
    let inbound = cel.contains("inbound") && {
        m.kinds
            .iter()
            .filter(|s| assessed.contains(s.name.as_str()))
            .flat_map(|s| &s.relations)
            .any(|(name, rel)| rel.to.contains(kind) && a.selects.contains(name))
    };
    let outbound = k.relations.iter().any(|(name, rel)| {
        rel.to.iter().any(|kind| assessed.contains(kind)) && a.fields.contains(name)
    });
    if inbound || outbound {
        return true;
    }
    // A namespaced field (`entity.meta.reviewState`) is folded into the kind as `meta.reviewState`.
    let namespaced = a.entity_paths.iter().map(|(ns, f)| format!("{ns}.{f}"));
    a.fields.iter().cloned().chain(namespaced).any(|f| {
        let Some(field) = k.fields.get(&f) else {
            return false;
        };
        if !field.traverse.is_empty() {
            let mut reachable = BTreeSet::from([kind]);
            for step in &field.traverse {
                reachable = m.relation_step(&reachable, step);
                if !reachable.is_disjoint(assessed) {
                    return true;
                }
            }
        }
        let computed = field.computed.as_deref();
        match computed {
            Some(c) if seen.insert(f.clone()) => reads_judgement(m, assessed, kind, c, seen),
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTAL: &str = r"
apiVersion: seikika.com/v1alpha1
portal: {name: t, owner: group:a, seikika: '>=0.1'}
kinds:
  - name: Crate
    identityFrom: [connector:ws]
    sources: {default: [connector:ws]}
    fields:
      docs: {type: integer}
      reviewFailing:
        type: list
        computed: 'inbound.assesses.size() == 0 ? [] : inbound.assesses[0].failing'
      clean: {type: boolean, computed: entity.reviewFailing.size() == 0}
    map: [{from: ws/crate, id: record.id, set: record}]
  - name: Assessment
    reserved: true
    identityFrom: [connector:ws]
    sources: {default: [connector:ws]}
    fields:
      failing: {type: list}
      uncited: {type: list}
    relations:
      assesses: {to: Crate}
    map: [{from: ws/assessment, id: record.id, set: record}]
scorecards:
  - name: crate
    kind: Crate
    owner: group:a
    levels: [bronze]
    rules:
      - {name: documented, level: bronze, check: entity.docs > 0}
      - {name: reviewed, level: bronze, check: entity.reviewFailing.size() == 0}
      - {name: clean, level: bronze, check: entity.clean}
  - name: assessment
    kind: Assessment
    owner: group:a
    levels: [bronze]
    rules:
      - {name: cited, level: bronze, check: entity.uncited.size() == 0}
";

    #[test]
    fn judged_through_computed_fields_and_not_on_the_assessment_itself() {
        let m: Manifest = serde_norway::from_str(PORTAL).unwrap();
        let judged = judged_rules(&m);
        let names: Vec<String> = judged.iter().map(|(s, r)| format!("{s}/{r}")).collect();
        assert_eq!(names, ["crate/clean", "crate/reviewed"]);
    }

    #[test]
    fn assessment_via_declared_walk_is_judged() {
        let portal = PORTAL.replace(
            "computed: 'inbound.assesses.size() == 0 ? [] : inbound.assesses[0].failing'",
            "traverse: ['^assesses']\n        computed: paths.map(p,p[0].failing)",
        );
        let m: Manifest = serde_norway::from_str(&portal).unwrap();
        assert!(judged_rules(&m).contains(&("crate".into(), "reviewed".into())));
    }

    #[test]
    fn judged_through_a_namespaced_computed_field() {
        let portal = PORTAL
            .replace("      reviewFailing:\n", "      review.failing:\n")
            .replace(
                "computed: entity.reviewFailing.size() == 0}",
                "computed: entity.review.failing.size() == 0}",
            )
            .replace(
                "check: entity.reviewFailing.size() == 0}",
                "check: entity.review.failing.size() == 0}",
            );
        let mut m: Manifest = serde_norway::from_str(&portal).unwrap();
        let crate_kind = m.kinds.iter_mut().find(|k| k.name == "Crate").unwrap();
        crate_kind
            .fields
            .get_mut("review.failing")
            .unwrap()
            .namespace = Some("review".into());
        let names: Vec<String> = judged_rules(&m)
            .iter()
            .map(|(s, r)| format!("{s}/{r}"))
            .collect();
        assert_eq!(names, ["crate/clean", "crate/reviewed"]);
    }

    #[test]
    fn nothing_is_judged_without_the_reserved_assessment_kind() {
        let m: Manifest =
            serde_norway::from_str(&PORTAL.replace("    reserved: true\n", "")).unwrap();
        assert!(judged_rules(&m).is_empty());
    }

    #[test]
    fn absent_fields_and_invalid_expressions_cannot_identify_an_assessment() {
        let m: Manifest = serde_norway::from_str(PORTAL).unwrap();
        let assessed = assessment_kinds(&m);
        for (kind, source) in [
            ("Crate", "entity.unknown"),
            ("Unknown", "entity.title"),
            ("Crate", "entity."),
        ] {
            assert!(!reads_judgement(
                &m,
                &assessed,
                kind,
                source,
                &mut BTreeSet::new()
            ));
        }
    }
}
