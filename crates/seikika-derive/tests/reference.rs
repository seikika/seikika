//! M1 exit criteria (docs/v1-spec.md §3): the Rust pipeline reproduces the reference model's
//! outputs byte for byte, every hand-written expectation passes, and plan diffs report changes.

use seikika_derive::{DerivedState, FullRecompute, plan};
use seikika_model::Manifest;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn portal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal")
}

fn manifest(doc: serde_json::Value) -> Manifest {
    let (m, errors) = seikika_model::validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    m.unwrap()
}

fn reference() -> (Manifest, seikika_store::InputSnapshot) {
    let src = seikika_model::load::load(&portal()).unwrap();
    let store = seikika_store::load_fixtures(&portal()).unwrap();
    (manifest(src.document), store.snapshot())
}

#[test]
fn outputs_are_byte_identical_to_the_reference_model() {
    let (m, snap) = reference();
    let d = FullRecompute.recompute(&m, &snap);
    assert!(d.diagnostics.is_empty(), "{:#?}", d.diagnostics);
    let mut files = d.reference_files();
    files.sort_unstable_by_key(|(rel, _)| *rel);
    assert_eq!(
        files.iter().map(|(rel, _)| *rel).collect::<Vec<_>>(),
        [
            "authz/tuples.expected.json",
            "expected/entities.json",
            "expected/options.json",
            "expected/orphans.json",
            "expected/scorecards.json",
        ]
    );
    for (rel, text) in files {
        let expected = std::fs::read_to_string(portal().join(rel)).unwrap();
        assert!(
            text == expected,
            "{rel} differs from the reference model's output"
        );
    }
}

#[test]
fn hand_written_expectations_pass() {
    let (m, snap) = reference();
    let d = Arc::new(FullRecompute.recompute(&m, &snap));
    let results = seikika_derive::testing::run(&portal(), &m.tests, d).unwrap();
    assert_eq!(results.len(), 23);
    let failed: Vec<_> = results.iter().filter(|r| !r.passed).collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn output_does_not_depend_on_arrival_order() {
    let (m, _) = reference();
    let (batches, native) = seikika_store::read_fixtures(&portal()).unwrap();
    let mut forward = seikika_store::MemStore::new();
    let mut backward = seikika_store::MemStore::new();
    for (c, b) in &batches {
        forward.ingest(c, b);
    }
    for (c, b) in batches.iter().rev() {
        let mut rev = b.clone();
        rev.reverse();
        backward.ingest(c, &rev);
    }
    forward.put_native(native.clone());
    backward.put_native(native);
    let (a, b) = (
        FullRecompute.recompute(&m, &forward.snapshot()),
        FullRecompute.recompute(&m, &backward.snapshot()),
    );
    assert_eq!(a.reference_files(), b.reference_files());
    let no_changes = plan::diff(&m, &a, &m, &b);
    assert!(no_changes.is_empty(), "{no_changes:#?}");
}

#[test]
fn reference_outputs_survive_interleaved_record_arrival() {
    let (m, snap) = reference();
    let expected = FullRecompute.recompute(&m, &snap);
    let (batches, native) = seikika_store::read_fixtures(&portal()).unwrap();
    let mut records = Vec::new();
    let mut keys = std::collections::BTreeSet::new();
    for (connector, batch) in &batches {
        for record in batch {
            assert_eq!(record["type"], "record");
            let key = (
                connector,
                record["kind"].as_str().expect("record kind"),
                record["externalId"].as_str().expect("record ID"),
            );
            assert!(
                keys.insert(key),
                "fixture must not overwrite the same record"
            );
            records.push((connector, record));
        }
    }
    assert!(records.len() > 2);

    // Alternate from opposite ends to interleave connectors, then rotate each
    // order. Every run ingests each unique record once, so only arrival changes.
    let interleaved: Vec<_> = (0..records.len())
        .map(|i| {
            if i % 2 == 0 {
                i / 2
            } else {
                records.len() - 1 - i / 2
            }
        })
        .collect();
    for offset in 0..records.len() {
        let mut store = seikika_store::MemStore::new();
        for i in 0..records.len() {
            let (connector, record) = records[interleaved[(i + offset) % records.len()]];
            store.ingest(connector, std::slice::from_ref(record));
        }
        store.put_native(native.clone());
        let actual = FullRecompute.recompute(&m, &store.snapshot());
        assert_eq!(
            actual.reference_files(),
            expected.reference_files(),
            "rotation {offset}"
        );
        assert!(
            plan::diff(&m, &expected, &m, &actual).is_empty(),
            "rotation {offset}"
        );
    }
}

#[test]
fn plan_lists_field_level_tuple_and_option_changes() {
    let (old_m, snap) = reference();
    let mut doc = serde_json::to_value(&old_m).unwrap();
    // Candidate: protect nothing about tier (drop the native source), approve sketchy-bot.
    let repository = doc["kinds"]
        .as_array_mut()
        .and_then(|ks| ks.iter_mut().find(|k| k["name"] == "Repository"))
        .expect("the reference portal declares Repository");
    repository["sources"]["fields"]["tier"] = serde_json::json!(["git:catalog-info"]);
    doc["policies"]["approvedApps"]["sketchy-bot"] = serde_json::json!({"steward": "group:platform", "reviewed": "2026-11-20",
        "permissions": {"contents": "write", "metadata": "read"}, "eligible": "true", "approval": "'none'"});
    let new_m = manifest(strip_nulls(doc));
    let (a, b) = (
        FullRecompute.recompute(&old_m, &snap),
        FullRecompute.recompute(&new_m, &snap),
    );
    let p = plan::diff(&old_m, &a, &new_m, &b);
    assert!(!p.is_empty());
    assert!(
        p.fields
            .iter()
            .any(|f| f.entity == "repository:platform-infra"
                && f.field == "tier"
                && f.after.is_none())
    );
    let ownership = p
        .scores
        .iter()
        .find(|s| s.scorecard == "ownership" && s.entity == "repository:platform-infra")
        .expect("the ownership score changes when the tier disappears");
    assert_eq!(
        ownership.rules.get("has-tier"),
        Some(&(Some("pass".into()), Some("fail".into())))
    );
    assert!(p.scores.iter().any(|s| s.scorecard == "github-app-hygiene"
        && s.entity == "repository:checkout-web"
        && s.level_after.as_deref() == Some("bronze")));
    assert!(
        p.options.iter().any(
            |o| o.entity == "repository:ledger" && o.after.contains(&"sketchy-bot".to_string())
        )
    );
    let review = p.markdown();
    assert!(review.contains("### Scorecards"));
    assert!(review.contains(&format!("| Scorecard changes | {} |", p.scores.len())));
    assert!(review.contains("### Fields"));
    assert!(!review.contains("### Access"));
    assert!(!review.contains("| Entities added | 0 |"));

    // Membership change through the manifest: blank the core's Group.members derivation → the
    // membership tuples are lost.
    let mut doc = serde_json::to_value(&old_m).unwrap();
    let members = doc["authz"]["tuples"]
        .as_array_mut()
        .and_then(|ts| {
            ts.iter_mut().find(|t| {
                t["emit"]
                    .as_str()
                    .is_some_and(|e| e.contains("entity.members.map"))
            })
        })
        .expect("the core derives Group membership");
    members["emit"] = serde_json::json!("[]");
    let no_members = manifest(strip_nulls(doc));
    let c = FullRecompute.recompute(&no_members, &snap);
    let p = plan::diff(&old_m, &a, &no_members, &c);
    assert!(
        p.tuples_removed
            .iter()
            .any(|t| t["user"] == "user:alice" && t["object"] == "group:payments")
    );
    assert!(
        p.markdown()
            .contains("- lost: `user:alice member group:payments`")
    );

    // And back: restoring the authority input grants exactly what was lost, and removes nothing.
    let back = plan::diff(&no_members, &c, &old_m, &a);
    assert!(back.tuples_removed.is_empty(), "{:#?}", back.tuples_removed);
    let sorted = |tuples: &[serde_json::Value]| {
        let mut v: Vec<String> = tuples.iter().map(|t| t.to_string()).collect();
        v.sort();
        v
    };
    assert_eq!(sorted(&back.tuples_added), sorted(&p.tuples_removed));
    assert!(back.tuples_added.iter().any(|t| t["user"] == "user:alice"
        && t["relation"] == "member"
        && t["object"] == "group:payments"));
    assert!(
        back.markdown()
            .contains("- gained: `user:alice member group:payments`")
    );
}

#[test]
fn plan_reports_provenance_changes_with_equal_values() {
    let (m, snap) = reference();
    let old = FullRecompute.recompute(&m, &snap);
    let mut new = old.clone();
    let id = "repository:platform-infra";
    let field = "tier";
    let entity = new.entities.get_mut(id).unwrap();
    let tier = entity.fields[field].clone();
    let prior_source = entity.provenance.insert(field.into(), "candidate".into());
    assert!(prior_source.is_some());
    assert_eq!(
        plan::diff(&m, &old, &m, &new),
        plan::PlanDiff {
            fields: vec![plan::FieldChange {
                entity: id.into(),
                field: field.into(),
                before: Some(tier.clone()),
                after: Some(tier),
                source_before: prior_source,
                source_after: Some("candidate".into()),
            }],
            ..plan::PlanDiff::default()
        }
    );
}

#[test]
fn plan_reports_action_and_promoted_tool_renames() {
    let (mut old_m, _) = reference();
    old_m.actions.truncate(1);
    let action = old_m.actions.first_mut().expect("reference action");
    action.name = "before-action".into();
    action.mcp = Some(serde_json::json!({"promote": "before_tool"}));
    let mut new_m = old_m.clone();
    new_m.actions[0].name = "after-action".into();
    new_m.actions[0].mcp = Some(serde_json::json!({"promote": "after_tool"}));
    let empty = seikika_derive::Derived::default();
    let changes = plan::diff(&old_m, &empty, &new_m, &empty);
    assert_eq!(changes.actions_added, ["after-action"]);
    assert_eq!(changes.actions_removed, ["before-action"]);
    assert_eq!(changes.mcp_tools_added, ["after_tool"]);
    assert_eq!(changes.mcp_tools_removed, ["before_tool"]);
    assert!(!changes.markdown().contains("### Scorecards"));
    assert!(!changes.markdown().contains("### Fields"));
}

/// Serialising the typed manifest writes `null` for absent options; the schema rejects those.
fn strip_nulls(v: serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::Object(m) => serde_json::Value::Object(
            m.into_iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k, strip_nulls(v)))
                .collect(),
        ),
        serde_json::Value::Array(a) => {
            serde_json::Value::Array(a.into_iter().map(strip_nulls).collect())
        }
        other => other,
    }
}

#[test]
fn competing_repository_claims_freeze_until_resolved() {
    let (m, mut snap) = reference();
    let id = "repository:payments-api";
    let claim = snap
        .records
        .iter()
        .find(|r| r.kind == "catalog-info" && r.data["repo"] == "payments-api")
        .unwrap()
        .clone();
    let owner_tuple = |t: &&serde_json::Value| t["object"] == id && t["relation"] == "owner";
    // An additional catalog file with no claim cannot erase the original,
    // and repeating the same claim is not a conflict.
    let mut extra = claim.clone();
    extra.external_id = "git:acme/metadata/catalog-info.yaml".into();
    extra.data["content"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("owner");
    snap.records.push(extra);
    for _ in 0..2 {
        let current = FullRecompute.recompute(&m, &snap);
        let owners: Vec<_> = current.tuples.iter().filter(owner_tuple).collect();
        assert_eq!(owners.len(), 1);
        assert_eq!(owners[0]["user"], "group:payments");
        snap.records.last_mut().unwrap().data = claim.data.clone();
    }
    let mut other = claim.clone();
    other.external_id = "git:acme/other/catalog-info.yaml".into();
    other.data["content"]["spec"]["owner"] = serde_json::json!("group:checkout");
    snap.records.push(other);
    for _ in 0..2 {
        let derived = FullRecompute.recompute(&m, &snap);
        let fields = &derived.entities[id].fields;
        assert_eq!(
            fields["ownership"],
            serde_json::json!({"status":"unverified"})
        );
        assert!(!fields.contains_key("ownerClaim"));
        assert_eq!(derived.tuples.iter().filter(owner_tuple).count(), 0);
        snap.records.reverse();
    }
    snap.records.pop();
    let restored = FullRecompute.recompute(&m, &snap);
    assert_eq!(restored.tuples.iter().filter(owner_tuple).count(), 1);
    assert_eq!(
        restored.entities[id].fields["ownership"]["owner"],
        "group:payments"
    );
}
