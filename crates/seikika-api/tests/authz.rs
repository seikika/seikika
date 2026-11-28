//! M3 exit criteria with an in-memory OpenFGA (tuples synced from each snapshot): A3/A4 facet
//! shaping, A10 action authorization, admin-only operator endpoints, and revocation within 60 s.
//! Needs the `openfga` binary (SEIKIKA_OPENFGA_BIN or PATH); skips otherwise.

use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn portal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal")
}

async fn start() -> Option<String> {
    start_with(None, |_| {}).await
}

async fn start_with(root: Option<PathBuf>, edit: impl FnOnce(&mut Value)) -> Option<String> {
    if std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output()
        .is_err()
    {
        // CI sets SEIKIKA_REQUIRE_OPENFGA, so a missing binary fails there instead of passing.
        assert!(
            std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
            "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
        );
        eprintln!("skipping: openfga binary not found");
        return None;
    }
    let mut src = seikika_model::load::load(&portal()).unwrap();
    edit(&mut src.document);
    let (m, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let m = m.unwrap();
    let dsl = std::fs::read_to_string(portal().join("authz/model.fga")).unwrap();
    let fga = seikika_authz::OpenFga::start(
        seikika_authz::Datastore::Memory,
        "seikika-acme",
        seikika_authz::fga_dsl::to_json(&dsl).unwrap(),
    )
    .await
    .unwrap();
    let store = Arc::new(SharedMem(Mutex::new(
        seikika_store::load_fixtures(&portal()).unwrap(),
    )));
    let config = seikika_api::Config {
        debounce: Duration::from_millis(50),
        report_root: root,
        ..Default::default()
    };
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
        None,
    );
    let state = seikika_api::app_state_with(
        m,
        &src.document,
        store,
        None,
        config,
        authn,
        Some(Arc::new(fga)),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(seikika_api::serve(state, listener));
    let c = reqwest::Client::new();
    for _ in 0..100 {
        if c.get(format!("{url}/readyz"))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
        {
            return Some(url);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server not ready");
}

async fn get(url: &str, user: &str) -> (u16, Value) {
    let r = reqwest::Client::new()
        .get(url)
        .header("x-seikika-user", user)
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn facets_actions_and_revocation() {
    let Some(url) = start().await else { return };

    // A3: erin (no team) sees levels, not rule details, with a marker naming who can.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:checkout-web/scorecards"),
        "erin",
    )
    .await;
    assert_eq!(r["scorecards"]["ownership"]["level"], "bronze");
    assert_eq!(r["scorecards"]["github-app-hygiene"]["level"], "none");
    assert_eq!(r["scorecards"]["ownership"]["rules"]["redacted"], true);
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["requires"],
        "can_view_details"
    );
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["visible_to"],
        "members of group:checkout and portal admins"
    );

    // A4: bob (checkout) sees the failing rules and their fixes.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:checkout-web/scorecards"),
        "bob",
    )
    .await;
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["branch-protected"]["outcome"],
        "fail"
    );
    assert!(
        r["scorecards"]["ownership"]["rules"]["branch-protected"]["fix"]
            .as_str()
            .unwrap()
            .contains("ruleset")
    );
    assert_eq!(
        r["scorecards"]["github-app-hygiene"]["rules"]["only-approved-apps"]["outcome"],
        "fail"
    );

    // Contact facet (User.email) is owner-only: hidden from erin for other users, but admins see it.
    let (_, r) = get(&format!("{url}/v1/entities/user:alice"), "erin").await;
    assert_eq!(r["fields"]["email"]["redacted"], true);
    assert_eq!(r["fields"]["displayName"], "Alice Ng");
    let (_, r) = get(&format!("{url}/v1/entities/user:alice"), "dave").await;
    assert_eq!(r["fields"]["email"], "alice@acme.example");

    // Unverified ownership confers nothing: alice can't see ledger's details; dave (admin) can.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:ledger/scorecards"),
        "alice",
    )
    .await;
    assert_eq!(r["scorecards"]["ownership"]["rules"]["redacted"], true);
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["visible_to"],
        "portal admins"
    );
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:ledger/scorecards"),
        "dave",
    )
    .await;
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["has-owner"]["outcome"],
        "fail"
    );

    // A10: erin can't preview install-approved-app; the 403 names the missing relation.
    let c = reqwest::Client::new();
    let body = json!({"entity": "repository:checkout-web", "inputs": {"app": "snyk-security", "justification": "Need scanning before the audit"}});
    let r = c
        .post(format!("{url}/v1/actions/install-approved-app/previews"))
        .header("x-seikika-user", "erin")
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(
        r.headers()["x-seikika-missing-relation"],
        "can_install_apps"
    );
    assert!(r.text().await.unwrap().contains("can_install_apps"));
    // bob administers checkout-web in GitHub: the Seikika preview passes validation.
    let r = c
        .post(format!("{url}/v1/actions/install-approved-app/previews"))
        .header("x-seikika-user", "bob")
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let p: Value = r.json().await.unwrap();
    assert_eq!(p["approval"]["required"], false);
    assert_eq!(p["related"]["installation"][0]["id"], "installation:4413");
    // An option not offered for this repository is rejected.
    let bad = json!({"entity": "repository:checkout-web", "inputs": {"app": "renovate", "justification": "Already there, but try"}});
    let r = c
        .post(format!("{url}/v1/actions/install-approved-app/previews"))
        .header("x-seikika-user", "bob")
        .json(&bad)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 422);
    let (_, actions) = get(
        &format!("{url}/v1/actions?entity=repository:checkout-web"),
        "erin",
    )
    .await;
    assert_eq!(actions["actions"][0]["allowed"], false);

    // Operator export is admin-only.
    assert_eq!(get(&format!("{url}/v1/ops/derived"), "erin").await.0, 403);
    assert_eq!(get(&format!("{url}/v1/ops/derived"), "dave").await.0, 200);

    // Revocation: remove alice from payments through the IdP feed; details disappear within 60 s.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:payments-api/scorecards"),
        "alice",
    )
    .await;
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["claim-verified"]["outcome"],
        "pass"
    );
    let group = json!({"type": "record", "kind": "group", "externalId": "idp:group/payments",
        "data": {"slug": "payments", "displayName": "Payments", "parent": "engineering", "githubTeam": "acme/payments", "members": []}});
    let started = Instant::now();
    let r = c
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "idp")
        .json(&vec![group])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 202);
    loop {
        let (_, r) = get(
            &format!("{url}/v1/entities/repository:payments-api/scorecards"),
            "alice",
        )
        .await;
        if r["scorecards"]["ownership"]["rules"]["redacted"] == true {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "revocation took longer than 60 s"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    eprintln!("revocation enforced after {:?}", started.elapsed());
}

#[tokio::test]
async fn a_filter_cannot_probe_a_hidden_facet() {
    let Some(url) = start().await else { return };
    let list = |user: &'static str| {
        let url = url.clone();
        async move {
            let r = reqwest::Client::new()
                .get(format!("{url}/v1/entities"))
                .query(&[
                    ("kind", "User"),
                    ("filter", "entity.email == 'alice@acme.example'"),
                ])
                .header("x-seikika-user", user)
                .send()
                .await
                .unwrap();
            let v: Value = r.json().await.unwrap();
            v["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    // User.email is owner-only: erin can't see alice's, so her filter on it matches nothing.
    assert!(list("erin").await.is_empty());
    // A portal admin sees the facet, so the same filter finds alice.
    assert_eq!(list("dave").await, vec!["user:alice".to_owned()]);
}

#[tokio::test]
async fn a_decision_never_outlives_its_snapshot() {
    let Some(url) = start().await else { return };
    let c = reqwest::Client::new();
    let members = |m: &[&str]| {
        json!([{"type": "record", "kind": "group", "externalId": "idp:group/payments",
            "data": {"slug": "payments", "displayName": "Payments", "parent": "engineering",
                     "githubTeam": "acme/payments", "members": m}}])
    };
    let details = |version: u64| {
        let url = url.clone();
        async move {
            let (_, r) = get(
                &format!(
                    "{url}/v1/entities/repository:payments-api/scorecards?min_snapshot={version}"
                ),
                "alice",
            )
            .await;
            r["scorecards"]["ownership"]["rules"]["redacted"] != true
        }
    };
    let ingest = |body: Value| {
        let (c, url) = (c.clone(), url.clone());
        async move {
            let r = c
                .post(format!("{url}/v1/ingest"))
                .header("x-seikika-connector", "idp")
                .json(&body)
                .send()
                .await
                .unwrap();
            r.json::<Value>().await.unwrap()["input_version"]
                .as_u64()
                .unwrap()
        }
    };
    // Read twice so the second answer can come from a kept decision.
    assert!(details(0).await && details(0).await);
    // The first read at the next snapshot already reflects each change: no TTL to wait out.
    let v = ingest(members(&[])).await;
    assert!(!details(v).await, "revoked membership still allowed");
    let v = ingest(members(&["alice"])).await;
    assert!(details(v).await, "restored membership still denied");
}

async fn assert_decision_projections(url: &str, actor: &str) -> Value {
    let (_, decisions) = get(&format!("{url}/v1/rebellion"), actor).await;
    let rpc: Value = reqwest::Client::new().post(format!("{url}/mcp")).header("x-seikika-user", actor)
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"standard_decisions","arguments":{}}}))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(rpc["result"]["structuredContent"], decisions);
    let (status, report) = get(&format!("{url}/v1/views/report?partial=true"), actor).await;
    assert_eq!(status, 200, "{report}");
    let rows = report["rebellion"]["assignments"].as_array().unwrap();
    let historical = report["rebellion"]["historicalAssignments"]
        .as_array()
        .unwrap();
    let ids = |rows: &[Value], path: &str| -> std::collections::BTreeSet<String> {
        rows.iter()
            .map(|r| r.pointer(path).unwrap().as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        ids(rows, "/id"),
        ids(decisions["assignments"].as_array().unwrap(), "/binding/id")
    );
    let cases: Vec<_> = rows
        .iter()
        .chain(historical)
        .flat_map(|r| r["cases"].as_array().unwrap().iter().cloned())
        .collect();
    assert_eq!(
        ids(&cases, "/caseId"),
        ids(decisions["cases"].as_array().unwrap(), "/caseId")
    );
    report
}

#[tokio::test]
async fn dissent_requires_both_score_facets_or_an_explicit_grant() {
    let root = std::env::temp_dir().join(format!("seikika-fga-decisions-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let binding = |id: &str| {
        json!({"id":id,"issuer":"org","standard":"release","revision":"r1",
        "scope":"repository:checkout-web","scorecard":id,"rule":"has-owner","publish":true,"delegates":["alice"]})
    };
    let mut bindings = [
        "ownership",
        "private-summary",
        "public-control",
        "missing-card",
        "missing-rule",
        "stale-pin",
    ]
    .map(binding);
    bindings[4]["scorecard"] = json!("public-control");
    bindings[4]["rule"] = json!("missing");
    bindings[5]["scorecard"] = json!("public-control");
    bindings[5]["ruleDigest"] = json!(format!("sha256:{}", "0".repeat(64)));
    let write_policy = |bindings: &[Value]| {
        std::fs::write(
            root.join("rebellion-policy.json"),
            json!({"adopter":"checkout","assignments":bindings}).to_string(),
        )
        .unwrap()
    };
    write_policy(&bindings);
    let configure = |doc: &mut Value, publish_successor: bool| {
        let cards = doc["scorecards"].as_array_mut().unwrap();
        let index = cards
            .iter()
            .position(|card| card["name"] == "ownership")
            .unwrap();
        let mut restricted = cards[index].clone();
        restricted["name"] = json!("private-summary");
        restricted["facets"] =
            json!({"summary":if publish_successor {"public"} else {"operator"},"details":"public"});
        let mut public = cards[index].clone();
        public["name"] = json!("public-control");
        public["facets"] = json!({"summary":"public","details":"public"});
        cards[index]["facets"] = json!({"summary":"public","details":"operator"});
        cards.extend([restricted, public]);
    };
    let Some(url) = start_with(Some(root.clone()), |doc| configure(doc, false)).await else {
        std::fs::remove_dir_all(root).unwrap();
        return;
    };
    let client = reqwest::Client::new();
    for b in &bindings {
        let id = b["id"].as_str().unwrap();
        let response = client
            .post(format!("{url}/v1/rebellion"))
            .header("x-seikika-user", "alice")
            .json(
                &json!({"assignment":id,"revision":"r1","caseId":id,"eventId":"initial",
            "action":"reject","reason":"Incorrect applicability"}),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{id}");
    }
    let endpoint = format!("{url}/v1/rebellion");
    let (_, owner) = get(&endpoint, "bob").await;
    assert_eq!(owner["assignments"].as_array().unwrap().len(), 1, "{owner}");
    assert_eq!(owner["cases"][0]["caseId"], "public-control");
    let (_, observer) = get(&endpoint, "erin").await;
    assert_eq!(observer["assignments"], owner["assignments"]);
    let (_, admin) = get(&endpoint, "dave").await;
    assert_eq!(admin["assignments"].as_array().unwrap().len(), 3);
    let (_, delegate) = get(&endpoint, "alice").await;
    assert_eq!(delegate["cases"].as_array().unwrap().len(), bindings.len());
    let (status, _) = get(&format!("{endpoint}/ownership/history"), "bob").await;
    assert_eq!(status, 404);
    let report = assert_decision_projections(&url, "bob").await;
    assert_eq!(report["rebellionSummary"]["activeRejections"], 1);
    assert_decision_projections(&url, "alice").await;
    bindings[1]["revision"] = json!("r2");
    bindings[2]["revision"] = json!("r2");
    write_policy(&bindings);
    let (_, observer) = get(&endpoint, "bob").await;
    assert_eq!(observer["assignments"].as_array().unwrap().len(), 1);
    assert_eq!(observer["cases"], json!([]));
    let (status, _) = get(&format!("{endpoint}/public-control/history"), "bob").await;
    assert_eq!(status, 404);
    let (_, delegate) = get(&endpoint, "alice").await;
    assert_eq!(delegate["cases"].as_array().unwrap().len(), bindings.len());
    let successor_url = start_with(Some(root.clone()), |doc| configure(doc, true))
        .await
        .unwrap();
    let report = assert_decision_projections(&successor_url, "bob").await;
    assert_eq!(
        report["rebellion"]["assignments"].as_array().unwrap().len(),
        2
    );
    assert_eq!(report["rebellion"]["historicalAssignments"], json!([]));
    assert_eq!(report["rebellionSummary"]["activeRejections"], 0);
    assert_eq!(report["rebellionSummary"]["everRejectedAssignments"], 0);
    let delegated = assert_decision_projections(&successor_url, "alice").await;
    assert_eq!(
        delegated["rebellion"]["historicalAssignments"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let operator = assert_decision_projections(&successor_url, "dave").await;
    assert_eq!(
        operator["rebellion"]["historicalAssignments"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // An operator explicitly publishing this charter can still export both historical revisions.
    let mut src = seikika_model::load::load(&portal()).unwrap();
    configure(&mut src.document, true);
    let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let decisions = seikika_api::report::rebellion::LocalDecisions::load(&root, 1).unwrap();
    let offline = decisions
        .publication(&Default::default(), &manifest.unwrap(), |_, _| true)
        .unwrap();
    assert_eq!(
        offline["historicalAssignments"],
        delegated["rebellion"]["historicalAssignments"]
    );
    std::fs::remove_dir_all(root).unwrap();
}
