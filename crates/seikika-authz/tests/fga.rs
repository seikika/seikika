//! The DSL converter matches `fga model transform`, and the reference portal's `.fga.yaml` passes
//! through the Authorizer (M3 exit criterion). Needs the `openfga` binary (SEIKIKA_OPENFGA_BIN or
//! PATH); skips with a message when it isn't available.

use seikika_authz::{Authorizer, fga_dsl, fgatest};
use std::path::Path;

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn dsl_matches_fga_cli_for_the_reference_model() {
    let dsl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-portal/authz/model.fga"),
    )
    .unwrap();
    let ours = fga_dsl::to_json(&dsl).unwrap();
    let cli: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture("reference-model.json")).unwrap())
            .unwrap();
    assert_eq!(ours, cli);
}

#[test]
fn dsl_matches_fga_cli_for_all_operators() {
    let ours = fga_dsl::to_json(&std::fs::read_to_string(fixture("operators-model.fga")).unwrap())
        .unwrap();
    let cli: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture("operators-model.json")).unwrap())
            .unwrap();
    assert_eq!(ours, cli);
}

#[test]
fn dsl_rejects_unsupported_features() {
    assert!(
        fga_dsl::to_json(
            "model\n  schema 1.1\ntype a\n  relations\n    define r: [user with cond]\n"
        )
        .is_err()
    );
    assert!(
        fga_dsl::to_json("model\n  schema 1.1\ntype a\n  relations\n    define r: x or y and z\n")
            .is_err()
    );
}

fn openfga_available() -> bool {
    std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output()
        .is_ok()
}

#[tokio::test]
async fn reference_fga_tests_pass_through_the_authorizer() {
    if !openfga_available() {
        // CI sets SEIKIKA_REQUIRE_OPENFGA, so a missing binary fails there instead of passing.
        assert!(
            std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
            "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set (set SEIKIKA_OPENFGA_BIN)"
        );
        eprintln!("skipping: openfga binary not found (set SEIKIKA_OPENFGA_BIN)");
        return;
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/reference-portal/authz/model.fga.yaml");
    let r = fgatest::run_file(&path).await.unwrap();
    assert!(r.ok(), "{:#?}", r.failures);
    assert_eq!((r.tests, r.checks, r.list_objects), (3, 16, 3));
}

#[tokio::test]
async fn retrying_tuple_publication_converges_after_partial_progress() {
    if !openfga_available() {
        assert!(std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none());
        return;
    }
    let model = fga_dsl::to_json(
        "model\n  schema 1.1\ntype user\ntype doc\n  relations\n    define reader: [user]\n",
    )
    .unwrap();
    let engine = seikika_authz::OpenFga::start(seikika_authz::Datastore::Memory, "retry", model)
        .await
        .unwrap();
    let tuples: Vec<_> = (0..102)
        .map(|i| {
            (
                "user:alice".to_owned(),
                "reader".to_owned(),
                format!("doc:{i}"),
            )
        })
        .collect();
    assert_eq!(
        engine.stored_tuples().await.unwrap(),
        Some(Default::default())
    );
    engine.write_tuples(&tuples[..100], &[]).await.unwrap();
    engine.write_tuples(&tuples, &[]).await.unwrap();
    assert_eq!(
        engine.stored_tuples().await.unwrap(),
        Some(tuples.iter().cloned().collect())
    );
    assert!(
        engine
            .check("user:alice", "reader", "doc:101")
            .await
            .unwrap()
    );
    engine.write_tuples(&[], &tuples[..100]).await.unwrap();
    engine.write_tuples(&[], &tuples).await.unwrap();
    assert!(
        !engine
            .check("user:alice", "reader", "doc:101")
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn offline_checks_match_openfga_for_distinct_user_id_case() {
    if !openfga_available() {
        assert!(std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none());
        eprintln!("skipping: openfga binary not found (set SEIKIKA_OPENFGA_BIN)");
        return;
    }
    let model = fga_dsl::to_json(
        "model\n  schema 1.1\ntype user\ntype group\n  relations\n    define member: [user]\n",
    )
    .unwrap();
    let fga = seikika_authz::OpenFga::start(
        seikika_authz::Datastore::Memory,
        "case-sensitive-users",
        model.clone(),
    )
    .await
    .unwrap();
    fga.write_tuples(
        &[("user:alice".into(), "member".into(), "group:team".into())],
        &[],
    )
    .await
    .unwrap();
    let tuples = vec![
        serde_json::json!({"user": "user:alice", "relation": "member", "object": "group:team"}),
    ];
    let local = seikika_authz::local::Local::new(&model, &tuples);
    for user in ["user:alice", "user:Alice"] {
        let server = fga.check(user, "member", "group:team").await.unwrap();
        assert_eq!(
            local.check(user, "member", "group:team").unwrap(),
            server,
            "{user}"
        );
    }
}

#[tokio::test]
async fn one_tuple_that_openfga_refuses_does_not_keep_the_others_out() {
    use seikika_authz::Authorizer as _;
    if !openfga_available() {
        assert!(std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none());
        return;
    }
    let tuple =
        |user: &str, object: &str| (user.to_owned(), "reader".to_owned(), object.to_owned());
    let mut added: Vec<_> = (0..250)
        .map(|i| tuple("user:ann", &format!("doc:{i}")))
        .collect();
    added.insert(120, tuple("Team Payments", "doc:1"));
    added.push(tuple("user:ann", "doc:has space"));
    for (relations, kept) in [("[user]", true), ("[user] but not blocked", false)] {
        let model = format!(
            "model\n  schema 1.1\ntype user\ntype doc\n  relations\n    define blocked: [user]\n    define reader: {relations}\n"
        );
        let model = fga_dsl::to_json(&model).unwrap();
        let memory = seikika_authz::Datastore::Memory;
        let engine = seikika_authz::OpenFga::start(memory, "refused", model)
            .await
            .unwrap();
        let synced = engine.sync_tuples(&added, &[]).await;
        assert_eq!(synced.is_ok(), kept, "{synced:?}");
        if kept {
            assert_eq!(engine.stored_tuples().await.unwrap().unwrap().len(), 250);
            // The refused ones were never stored, and going away is no fault either.
            engine.sync_tuples(&[], &added).await.unwrap();
            assert!(engine.stored_tuples().await.unwrap().unwrap().is_empty());
        }
    }
}
