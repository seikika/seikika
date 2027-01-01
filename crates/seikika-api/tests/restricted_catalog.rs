//! A catalog with restricted entities over HTTP: what its model means for the API's
//! reads and actions, and that what it hides is named nowhere. Needs the `openfga` binary
//! (SEIKIKA_OPENFGA_BIN or PATH); skips otherwise, but in CI, which sets SEIKIKA_REQUIRE_OPENFGA.

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const ADA: &str = "ada@acme.example"; // platform, whose members are administrators
const JUN: &str = "jun@acme.example"; // payments, a team inside engineering
const SAM: &str = "sam@acme.example"; // no team; may create components; owns sandbox
const RESTRICTED: &str = "component:acme/fraud-rules";
const RESOURCE: &str = "resource:acme/payments-db";
const COMPONENT: &str = "component:acme/payments";
const SYSTEM: &str = "system:acme/commerce";

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/restricted-catalog")
}

async fn start() -> Option<Arc<seikika_api::AppState>> {
    start_with(seikika_api::Config::default()).await
}

async fn start_with(config: seikika_api::Config) -> Option<Arc<seikika_api::AppState>> {
    start_changed(config, |_| {}).await
}

async fn start_changed(
    config: seikika_api::Config,
    change: impl FnOnce(&mut seikika_model::Manifest),
) -> Option<Arc<seikika_api::AppState>> {
    let openfga = std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output();
    if openfga.is_err() {
        assert!(
            std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
            "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
        );
        eprintln!("skipping: openfga binary not found");
        return None;
    }
    let src = seikika_model::load::load(&example()).unwrap();
    let (manifest, problems) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    assert!(problems.is_empty());
    let mut manifest = manifest.unwrap();
    change(&mut manifest);
    let dsl = std::fs::read_to_string(example().join("authz/model.fga")).unwrap();
    let fga = seikika_authz::OpenFga::start(
        seikika_authz::Datastore::Memory,
        "seikika-acme",
        seikika_authz::fga_dsl::to_json(&dsl).unwrap(),
    )
    .await
    .unwrap();
    let store = seikika_store::load_fixtures(&example()).unwrap();
    let config = seikika_api::Config {
        debounce: Duration::from_millis(1),
        ..config
    };
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
        None,
    );
    let state = seikika_api::app_state_with(
        manifest,
        &src.document,
        Arc::new(seikika_store::SharedMem(Mutex::new(store))),
        None,
        config,
        authn,
        Some(Arc::new(fga)),
    );
    tokio::spawn(state.clone().run_snapshot_loop());
    state.wait_for(1, Duration::from_secs(20)).await.unwrap();
    Some(state)
}

async fn call(
    state: &Arc<seikika_api::AppState>,
    user: &str,
    method: Method,
    uri: &str,
    body: &Value,
) -> (u16, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-seikika-user", user)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let r = seikika_api::routes::router(state.clone())
        .oneshot(request)
        .await
        .unwrap();
    let status = r.status().as_u16();
    let bytes = to_bytes(r.into_body(), 1 << 24).await.unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn get(state: &Arc<seikika_api::AppState>, user: &str, uri: &str) -> (u16, String) {
    call(state, user, Method::GET, uri, &Value::Null).await
}

fn refresh_of(id: &str) -> seikika_connect::hub::Request {
    seikika_connect::hub::Request {
        connector: "acme".into(),
        command: "refresh",
        kind: Some("backstage-component".into()),
        kinds: vec![],
        external_ids: vec![id.into()],
        reason: format!("refresh {id}"),
        priority: "interactive",
        timeout_ms: 60_000,
        selector: None,
        since: None,
        requested_by: format!("user:{JUN}"),
        body: None,
        idempotent: false,
        keep_records: false,
        accept_removals: None,
    }
}

async fn listed(state: &Arc<seikika_api::AppState>, user: &str, kind: &str) -> Vec<String> {
    let (status, body) = get(state, user, &format!("/v1/entities?kind={kind}")).await;
    assert_eq!(status, 200, "{body}");
    let body: Value = serde_json::from_str(&body).unwrap();
    let ids = body["items"].as_array().unwrap().iter();
    ids.map(|e| e["id"].as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn the_moved_policy_decides_what_each_person_reads_and_runs() {
    let Some(s) = start().await else { return };
    let all = [
        "component:acme/build-tools",
        RESTRICTED,
        COMPONENT,
        "component:acme/sandbox",
    ];
    assert_eq!(listed(&s, ADA, "Component").await, all);
    assert_eq!(listed(&s, JUN, "Component").await, all);
    assert_eq!(listed(&s, SAM, "Component").await, [all[0], all[2], all[3]]);
    assert_eq!(listed(&s, JUN, "Resource").await, [RESOURCE]);
    assert!(listed(&s, SAM, "Resource").await.is_empty());
    // A kind the model has no type for is visible to everyone signed in.
    assert_eq!(listed(&s, SAM, "Domain").await, ["domain:acme/retail"]);

    let create = json!({"entity": SYSTEM, "inputs": {"name": "ledger", "network": "internal"}});
    let retire = json!({"entity": COMPONENT, "inputs": {}});
    for (user, action, body, refused) in [
        (SAM, "create-component", &create, false),
        (JUN, "create-component", &create, true),
        (JUN, "retire-component", &retire, false),
        (SAM, "retire-component", &retire, true),
    ] {
        let uri = format!("/v1/actions/{action}/previews");
        let (status, answer) = call(&s, user, Method::POST, &uri, body).await;
        assert_eq!(status == 403, refused, "{user} {action}: {status} {answer}");
        let entity = body["entity"].as_str().unwrap();
        let (_, offers) = get(&s, user, &format!("/v1/actions?entity={entity}")).await;
        let offers: Value = serde_json::from_str(&offers).unwrap();
        let offers = offers["actions"].as_array().unwrap();
        let offer = offers.iter().find(|a| a["name"] == action).unwrap();
        assert_eq!(offer["allowed"], !refused, "{user} {action}");
    }
}

/// Gives the restricted component an id whose prefix is not the type of its kind.
fn slip(manifest: &mut seikika_model::Manifest) {
    for kind in manifest.kinds.iter_mut().filter(|k| k.name == "Component") {
        for rule in &mut kind.map {
            rule.id = format!(
                "record.slug == 'acme/fraud-rules' ? 'Component:acme/fraud-rules' : ({})",
                rule.id
            );
        }
    }
}

/// OpenFGA knows an entity by its id alone, so the id has to say the type of the entity's kind.
#[tokio::test]
async fn an_id_whose_prefix_is_not_its_kinds_type_is_hidden() {
    let Some(s) = start_changed(seikika_api::Config::default(), slip).await else {
        return;
    };
    let others = [
        "component:acme/build-tools",
        COMPONENT,
        "component:acme/sandbox",
    ];
    for user in [ADA, JUN, SAM] {
        assert_eq!(listed(&s, user, "Component").await, others, "{user}");
        for uri in ["/v1/entities/{}", "/v1/entities/{}/graph", "/e/{}"] {
            let uri = uri.replace("{}", "Component:acme%2Ffraud-rules");
            assert_eq!(get(&s, user, &uri).await.0, 404, "{user} {uri}");
        }
        let (_, found) = get(&s, user, "/v1/entities?q=fraud").await;
        assert!(!found.contains("fraud-rules"), "{user}: {found}");
    }
    let snapshot = s.snapshot().unwrap();
    let mut told = snapshot.derived.diagnostics.iter();
    assert!(told.any(|d| d.code == "map.id-wrong-prefix"));
    // The model has no type for a domain, so its own prefix is as open as before.
    assert_eq!(listed(&s, SAM, "Domain").await, ["domain:acme/retail"]);
}

/// The model would let its owner act on this one, by the rules of another type.
#[tokio::test]
async fn an_id_with_another_restricted_prefix_offers_no_action() {
    let wrong = "resource:acme/fraud-rules";
    let slip = |manifest: &mut seikika_model::Manifest| {
        slip(manifest);
        for kind in manifest.kinds.iter_mut().filter(|k| k.name == "Component") {
            for rule in &mut kind.map {
                // Not written as a prefix, which would choose that type.
                let id = "'resource' + ':acme/fraud-rules'";
                rule.id = rule.id.replace("'Component:acme/fraud-rules'", id);
            }
        }
        for action in &mut manifest.actions {
            action.permission = "can_refresh".into();
        }
    };
    let Some(s) = start_changed(seikika_api::Config::default(), slip).await else {
        return;
    };
    assert!(s.snapshot().unwrap().derived.entities.contains_key(wrong));
    let missing = "resource:acme/no-rules";
    for user in [ADA, JUN] {
        let preview = async |id: &str| {
            let body = json!({"entity": id, "inputs": {}});
            let uri = "/v1/actions/retire-component/previews";
            let (status, answer) = call(&s, user, Method::POST, uri, &body).await;
            (status, answer.replace(wrong, missing))
        };
        assert_eq!(preview(COMPONENT).await.0, 200, "{user}");
        let refused = preview(wrong).await;
        assert!(refused.0 >= 400, "{user}: {refused:?}");
        assert_eq!(refused, preview(missing).await, "{user}");
    }
}

#[tokio::test]
async fn what_the_policy_hides_is_named_nowhere() {
    let Some(s) = start().await else { return };
    let enc = |id: &str| id.replace('/', "%2F");
    for hidden in [RESTRICTED, RESOURCE] {
        let missing = hidden.replace("acme/", "acme/no-");
        for uri in [
            "/v1/entities/{}",
            "/v1/entities/{}/view",
            "/v1/entities/{}/scorecards",
            "/v1/entities/{}/graph",
            "/v1/entities/{}/explain?field=owner",
            "/v1/views/entity/{}",
            "/v1/views/entity/{}?view=tools",
            "/v1/actions?entity={}",
            "/e/{}",
        ] {
            // The same answer as for an entity that does not exist, so asking tells nothing.
            let (status, body) = get(&s, SAM, &uri.replace("{}", &enc(hidden))).await;
            let (none, nobody) = get(&s, SAM, &uri.replace("{}", &enc(&missing))).await;
            assert_eq!(status, none, "{uri}: {body}");
            assert_eq!(body.replace(hidden, &missing), nobody, "{uri}");
            let (owner, _) = get(&s, JUN, &uri.replace("{}", &enc(hidden))).await;
            assert_eq!(owner, 200, "{uri} for its owner");
        }
        for (method, uri, body) in [
            (
                Method::POST,
                format!("/v1/entities/{}/refresh", enc(hidden)),
                Value::Null,
            ),
            (
                Method::POST,
                "/v1/actions/retire-component/previews".into(),
                json!({"entity": hidden, "inputs": {}}),
            ),
        ] {
            let (status, answer) = call(&s, SAM, method.clone(), &uri, &body).await;
            let missing_uri = uri.replace(&enc(hidden), &enc(&missing));
            let mut missing_body = body.clone();
            if missing_body.is_object() {
                missing_body["entity"] = json!(missing);
            }
            let (none, nobody) = call(&s, SAM, method, &missing_uri, &missing_body).await;
            assert_eq!(
                (status, answer.replace(hidden, &missing)),
                (none, nobody),
                "{uri}"
            );
        }
    }
    // A native field's write, which answers before it looks at the field for a missing entity.
    let body = json!({"value": "x"});
    for hidden in [RESTRICTED, RESOURCE] {
        let uri = format!("/v1/entities/{}/native/title", enc(hidden));
        assert_eq!(call(&s, SAM, Method::PUT, &uri, &body).await.0, 404);
        assert_ne!(call(&s, JUN, Method::PUT, &uri, &body).await.0, 404);
    }
    // Another person's command, whose id can be guessed, says how it went and not what it read.
    let id = s.hub.enqueue(refresh_of(RESTRICTED));
    let (status, told) = get(&s, SAM, &format!("/v1/commands/{id}")).await;
    assert_eq!(status, 200, "{told}");
    assert!(told.contains("\"status\"") && !told.contains("fraud") && !told.contains(JUN));
    let (_, told) = get(&s, ADA, &format!("/v1/commands/{id}")).await;
    assert!(told.contains("fraud"), "{told}");
    // The lookup in a preview: the action's own command sees all four, Sam the three they may.
    let body = json!({"entity": SYSTEM, "inputs": {"name": "ledger", "network": "internal"}});
    let uri = "/v1/actions/create-component/previews";
    let (status, answer) = call(&s, SAM, Method::POST, uri, &body).await;
    assert_eq!(status, 200, "{answer}");
    assert!(!answer.contains("fraud"), "{answer}");
    let answer: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(answer["related"]["siblings"].as_array().unwrap().len(), 3);
    // A mistyped or missing target is refused without a list of what exists.
    for body in [json!({}), json!({"entity": "component:acme/none"})] {
        let uri = "/v1/actions/retire-component/previews";
        let (status, answer) = call(&s, SAM, Method::POST, uri, &body).await;
        assert_eq!(status, 422, "{answer}");
        assert!(answer.contains("component:acme/sandbox") && !answer.contains("fraud"));
    }
    for uri in [
        "/v1/actions".to_owned(),
        format!("/v1/actions?entity={}", enc(COMPONENT)),
        "/v1/entities?include=relations".to_owned(),
        "/v1/entities?q=fraud".to_owned(),
        "/v1/entities?filter=entity.owner%20%3D%3D%20'group:acme%2Fpayments'".to_owned(),
        format!("/v1/entities/{}", enc(SYSTEM)),
        format!("/v1/entities/{}/graph", enc(SYSTEM)),
        format!("/v1/entities/{}/graph", enc("group:acme/payments")),
        format!("/v1/views/entity/{}", enc(SYSTEM)),
        "/v1/views/home".to_owned(),
        "/v1/views/report".to_owned(),
        "/v1/snapshot".to_owned(),
    ] {
        let (status, body) = get(&s, SAM, &uri).await;
        assert_eq!(status, 200, "{uri}: {body}");
        for name in ["fraud", "payments-db"] {
            assert!(!body.to_lowercase().contains(name), "{uri} names {name}");
        }
    }
}

/// Who uses a component's API is listed on the component, without the users that a reader may not see.
#[tokio::test]
async fn the_users_of_a_components_api_are_those_its_reader_may_see() {
    let Some(s) = start().await else { return };
    let uri = format!("/v1/entities/{}/view", COMPONENT.replace('/', "%2F"));
    for (user, users) in [
        (JUN, json!([RESTRICTED, "component:acme/sandbox"])),
        (SAM, json!(["component:acme/sandbox"])),
    ] {
        let (status, body) = get(&s, user, &uri).await;
        assert_eq!(status, 200, "{body}");
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            body["relations"]["through"],
            json!([{"path": ["providesApi", "^consumesApi"], "label": "Used through its APIs",
                "direction": "in", "entities": users}]),
            "{user}"
        );
    }
}

/// The home page counts what its reader may see, not what there is.
#[tokio::test]
async fn home_counts_only_visible_entities() {
    let Some(s) = start().await else {
        return;
    };
    let counts = async |user: &str| {
        let (status, body) = get(&s, user, "/v1/views/home").await;
        assert_eq!(status, 200, "{body}");
        let home: Value = serde_json::from_str(&body).unwrap();
        let listed = get(&s, user, "/v1/entities?kind=Component&limit=200")
            .await
            .1;
        let listed: Value = serde_json::from_str(&listed).unwrap();
        assert_eq!(
            home["kinds"]["Component"],
            listed["items"].as_array().unwrap().len()
        );
        home["kinds"]["Component"].as_u64()
    };
    assert!(counts(SAM).await < counts(ADA).await);
}

/// A text search compares only what the caller may read.
#[tokio::test]
async fn a_restricted_title_is_found_by_who_may_read_it() {
    let restrict = |manifest: &mut seikika_model::Manifest| {
        let mut kinds = manifest.kinds.iter_mut();
        let component = kinds.find(|k| k.name == "Component").unwrap();
        component.fields.get_mut("title").unwrap().facet = Some("owner".into());
    };
    let Some(s) = start_changed(seikika_api::Config::default(), restrict).await else {
        return;
    };
    let found = async |user: &str, text: &str| {
        let (status, body) = get(&s, user, &format!("/v1/entities?q={text}")).await;
        assert_eq!(status, 200, "{body}");
        body.contains(&format!("\"id\":\"{COMPONENT}\""))
    };
    // Sam may view the component. Its title is `Payments API`, which its id does not contain.
    assert!(found(SAM, "acme/payments").await);
    assert!(!found(SAM, "payments%20api").await);
    assert!(found(JUN, "payments%20api").await);
}

/// Nothing that a filter does may depend visibly on an entity that the caller may not see.
#[tokio::test]
async fn a_slow_filter_tells_nothing_about_hidden_entities() {
    // Each page ends at the first chance.
    let config = seikika_api::Config {
        filter_page: Duration::ZERO,
        ..Default::default()
    };
    let Some(s) = start_with(config).await else {
        return;
    };
    let enc = |text: &str| {
        let bytes = text.bytes();
        bytes.map(|b| format!("%{b:02X}")).collect::<String>()
    };
    let turns = |n: usize| {
        let list = vec!["0"; n].join(",");
        format!("[{list}].all(a, [{list}].all(b, [{list}].all(c, true)))")
    };
    let list = async |user: &str, filter: &str, cursor: Option<&str>| {
        let mut uri = format!("/v1/entities?filter={}", enc(filter));
        if let Some(cursor) = cursor {
            uri += &format!("&cursor={}", enc(cursor));
        }
        get(&s, user, &uri).await
    };
    // Too much work for one entity: refused for who may see it, and unmentioned for who may not.
    let probe = format!("entity.id == '{RESTRICTED}' && {}", turns(24));
    let uri = format!("/v1/entities?q=fraud&filter={}", enc(&probe));
    assert_eq!(get(&s, ADA, &uri).await.0, 422);
    assert_eq!(get(&s, SAM, &uri).await.0, 200);
    let mut cursor = None;
    loop {
        let (status, body) = list(SAM, &probe, cursor.as_deref()).await;
        assert_eq!(status, 200, "{body}");
        let page: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(page["items"], json!([]));
        match page["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => break,
        }
    }
    // Nor can the time that a filter takes tell: none is evaluated on what Sam may not see, neither
    // on the entity nor on its scores, and also not to choose what to look at.
    let entity = get(&s, ADA, &format!("/v1/entities/{}", enc(RESTRICTED))).await;
    let entity: Value = serde_json::from_str(&entity.1).unwrap();
    let title = entity["fields"]["title"].as_str().unwrap();
    let asked = async |user: &str, name: &str, filter: &str| {
        let before = seikika_expr::asked();
        let uri = format!(
            "/v1/entities?kind=Component&q={name}&filter={}",
            enc(filter)
        );
        let (status, body) = get(&s, user, &uri).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body.contains("fraud"), user == ADA, "{body}");
        seikika_expr::asked() - before
    };
    for filter in [
        "true".to_owned(),
        format!("entity.id == '{RESTRICTED}'"),
        format!("entity.title == '{title}'"),
        "size(scores) >= 0".to_owned(),
    ] {
        assert_eq!(asked(SAM, "nothing-has-this-name", &filter).await, 0);
        assert_eq!(asked(SAM, "fraud", &filter).await, 0, "{filter}");
        assert_eq!(asked(ADA, "fraud", &filter).await, 1, "{filter}");
    }
    // The zero page budget forces pagination. Keep the successful filter well below the
    // per-entity CPU limit even in a debug build on a busy runner.
    let slow = turns(12);
    for (user, sees) in [(ADA, true), (SAM, false)] {
        let (_, whole) = get(&s, user, "/v1/entities?limit=1000").await;
        let whole: Value = serde_json::from_str(&whole).unwrap();
        let ids = |page: &Value| -> Vec<String> {
            let items = page["items"].as_array().unwrap();
            items
                .iter()
                .map(|e| e["id"].as_str().unwrap().to_owned())
                .collect()
        };
        let (mut seen, mut cursor, mut pages) = (Vec::new(), None::<String>, 0);
        loop {
            let (status, body) = list(user, &slow, cursor.as_deref()).await;
            assert_eq!(status, 200, "{body}");
            assert!(sees || !body.contains("fraud"), "{body}");
            let page: Value = serde_json::from_str(&body).unwrap();
            seen.extend(ids(&page));
            pages += 1;
            match page["next_cursor"].as_str() {
                Some(next) => cursor = Some(next.to_owned()),
                None => break,
            }
        }
        assert_eq!(seen, ids(&whole));
        assert_eq!(seen.contains(&RESTRICTED.to_owned()), sees);
        assert!(pages > 2, "{pages}");
    }
}

#[test]
fn the_tuples_its_model_tests_use_are_the_ones_it_derives() {
    let src = seikika_model::load::load(&example()).unwrap();
    let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let inputs = seikika_store::load_fixtures(&example()).unwrap().snapshot();
    use seikika_derive::DerivedState as _;
    let derived = seikika_derive::FullRecompute.recompute(&manifest.unwrap(), &inputs);
    let kept = std::fs::read(example().join("authz/tuples.expected.json")).unwrap();
    let kept: Vec<Value> = serde_json::from_slice(&kept).unwrap();
    assert_eq!(derived.tuples, kept);
}

mod graphql {
    use super::*;

    #[tokio::test]
    async fn batches_keep_order_visibility_and_independent_errors() {
        let _telemetry = seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
            mode: Some(seikika_telemetry::TelemetryMode::Local),
            prometheus: Some(true),
            ..Default::default()
        });
        let Some(s) = start().await else { return };
        let requests = json!([
            {"operationName":"PortalStatus"},
            {"operationName":"EntityHistory","variables":{"id":COMPONENT}},
            {"operationName":"EntityTools","variables":{"id":COMPONENT,"rated":false}},
            {"operationName":"Ownership","variables":{"id":RESTRICTED}},
            {"operationName":"PortalUnread"}
        ]);
        let (status, body) = call(&s, SAM, Method::POST, "/v1/graphql", &requests).await;
        assert_eq!(status, 200, "{body}");
        let results: Vec<Value> = serde_json::from_str(&body).unwrap();
        assert_eq!(results.len(), 5);
        let published = &results[0]["data"]["portalStatus"];
        assert_eq!(published["admin"], false);
        assert!(published["snapshot"].is_string());
        let entity = &results[2]["data"]["entity"];
        assert_eq!(entity["snapshot"], published["snapshot"]);
        assert_eq!(entity["actions"][0]["allowed"], false);
        assert!(entity.get("assigned").is_none());
        assert!(results[4]["data"]["unread"]["unread"].is_number());
        for index in [1, 3] {
            assert_eq!(results[index]["errors"][0]["extensions"]["status"], 404);
            assert!(results[index]["data"].is_null());
        }
        assert!(!body.contains(RESTRICTED));
        let mixed = json!([
            {"operationName":"EntityTools","variables":{"id":RESTRICTED}},
            {"operationName":"Ownership"},
            {"operationName":"PortalStatus"}
        ]);
        let (status, body) = call(&s, SAM, Method::POST, "/v1/graphql", &mixed).await;
        assert_eq!(status, 200, "{body}");
        let results: Vec<Value> = serde_json::from_str(&body).unwrap();
        assert_eq!(results[0], json!({"data":{"entity":null}}));
        assert!(results[1]["errors"].is_array());
        assert_eq!(results[2]["data"]["portalStatus"], *published);

        let unregistered = json!({"operationName":"NeverPublishThisName"});
        let (status, _) = call(&s, SAM, Method::POST, "/v1/graphql", &unregistered).await;
        assert_eq!(status, 400);
        let metrics = seikika_telemetry::metrics_text();
        assert!(!metrics.contains("NeverPublishThisName"));
        for (operation, outcome) in [
            ("EntityTools", "ok"),
            ("EntityHistory", "not_found"),
            ("Ownership", "graphql_error"),
        ] {
            let label = format!(
                r#"seikika_graphql_operations_total{{operation="{operation}",outcome="{outcome}"}} "#
            );
            assert!(
                metrics
                    .lines()
                    .any(|line| line.starts_with(&label) && !line.ends_with(" 0")),
                "{label}"
            );
        }
        assert!(!metrics.contains(RESTRICTED));
        assert!(!metrics.contains(SAM));
    }

    /// Alone and in a group, the answer is the one for an entity that does not exist.
    #[tokio::test]
    async fn an_id_with_the_wrong_prefix_reads_as_missing() {
        let Some(s) = start_changed(seikika_api::Config::default(), slip).await else {
            return;
        };
        let (hidden, missing) = ("Component:acme/fraud-rules", "Component:acme/no-rules");
        assert!(s.snapshot().unwrap().derived.entities.contains_key(hidden));
        let reads = |id: &str| {
            json!([
                {"operationName":"EntityTools","variables":{"id":id,"rated":true}},
                {"operationName":"EntityHistory","variables":{"id":id}},
                {"operationName":"Ownership","variables":{"id":id}},
                {"operationName":"PortalStatus"},
            ])
        };
        let ask = async |user: &str, body: &Value| {
            call(&s, user, Method::POST, "/v1/graphql", body).await
        };
        for user in [ADA, JUN, SAM] {
            let group = ask(user, &reads(hidden)).await;
            assert_eq!(group.0, 200, "{user}: {}", group.1);
            assert!(!group.1.contains("fraud"), "{user}: {}", group.1);
            let of_group: Vec<Value> = serde_json::from_str(&group.1).unwrap();
            let nobody = ask(user, &reads(missing)).await.1;
            let nobody: Vec<Value> = serde_json::from_str(&nobody).unwrap();
            assert_eq!(of_group[..3], nobody[..3], "{user}");
            assert_eq!(of_group[0], json!({"data":{"entity":null}}));
            assert!(of_group[3]["data"]["portalStatus"].is_object());
            for at in 0..3 {
                // A refusal repeats the id it was asked for.
                let (status, body) = ask(user, &reads(hidden)[at]).await;
                let alone = (status, body.replace(hidden, missing));
                assert_eq!(alone, ask(user, &reads(missing)[at]).await, "{user} {at}");
            }
            for name in ["Search", "PortalHome", "Radar"] {
                let body = json!({"operationName":name,"variables":{"q":"fraud"}});
                let (status, found) = ask(user, &body).await;
                assert_eq!(status, 200, "{user} {name}: {found}");
                assert!(!found.contains("fraud"), "{user} {name}: {found}");
            }
        }
    }

    #[tokio::test]
    async fn only_bounded_groups_of_registered_page_reads_are_accepted() {
        let Some(s) = start().await else { return };
        let status = json!({"operationName":"PortalStatus"});
        for request in [
            json!([status, status]),
            json!([status,{"operationName":"PortalHome","query":"query PortalHome { me }"}]),
            json!([status,{"operationName":"Unknown"}]),
            json!([status,{"operationName":"Search","variables":{"q":"test"}}]),
            json!([status,{"operationName":"PortalUnread"},{"operationName":"PortalHome"},
                {"operationName":"EntityTools"},{"operationName":"EntityHistory"},{"operationName":"Ownership"}]),
        ] {
            let (code, body) = call(&s, ADA, Method::POST, "/v1/graphql", &request).await;
            assert_eq!(code, 400, "{request} {body}");
            assert_eq!(
                serde_json::from_str::<Value>(&body).unwrap()["code"],
                "invalid-batch"
            );
        }
    }

    #[test]
    fn report_only_tokens_cannot_run_portal_operations() {
        use seikika_authz::authn::Scope;
        assert!(Scope::Read.allows("POST", "/v1/graphql"));
        assert!(!Scope::ReportRead.allows("POST", "/v1/graphql"));
        assert!(!Scope::Read.allows("POST", "/v1/rebellion"));
    }

    #[tokio::test]
    async fn portal_documents_select_only_the_requested_projection() {
        let Some(s) = start().await else { return };
        let run = async |name: &str, variables: Value| {
            let request = json!({"operationName": name, "variables": variables});
            let (status, body) = call(&s, SAM, Method::POST, "/v1/graphql", &request).await;
            assert_eq!(status, 200, "{name}: {body}");
            let answer: Value = serde_json::from_str(&body).unwrap();
            assert!(answer.get("errors").is_none(), "{name}: {answer}");
            answer["data"].clone()
        };
        let home = run("PortalHome", json!({})).await;
        let status = run("PortalStatus", json!({})).await;
        assert!(home["home"]["teams"].is_array());
        assert!(home["home"].get("kinds").is_none());
        assert_eq!(status["portalStatus"]["admin"], false);
        assert_eq!(status["portalStatus"]["snapshot"], home["home"]["snapshot"]);
        let default_tools = run("EntityTools", json!({"id": COMPONENT})).await;
        assert_eq!(
            default_tools,
            run("EntityTools", json!({"id": COMPONENT, "rated": true})).await
        );
        assert!(default_tools["entity"]["assigned"].is_boolean());
        let tools = run("EntityTools", json!({"id": COMPONENT,"rated":false})).await;
        assert!(tools["entity"].get("assigned").is_none());
        assert!(tools["entity"].get("fixes").is_none());
        let found = run("Search", json!({"q":"payments","cursor":null})).await;
        let rows = found["entities"]["items"].as_array().unwrap();
        assert!(rows.iter().any(|row| row["id"] == COMPONENT));
        assert!(rows.iter().all(|row| row.get("provenance").is_none()));
        let hidden = run("Search", json!({"q":RESTRICTED})).await;
        assert_eq!(hidden["entities"]["items"], json!([]));
        assert_eq!(
            run("Radar", json!({})).await["entities"]["items"],
            json!([])
        );

        for name in [
            "ScorecardHistory",
            "CampaignHistory",
            "Ownership",
            "EntityHistory",
        ] {
            let request = json!({"operationName":name, "variables":{"id":"missing", "days":30}});
            let (status, body) = call(&s, SAM, Method::POST, "/v1/graphql", &request).await;
            assert_eq!(status, 404, "{name}: {body}");
        }
    }

    #[tokio::test]
    async fn rejects_untrusted_documents_and_bad_variables() {
        let Some(s) = start().await else { return };
        let bad = json!({"operationName":"EntityTools","variables":{"rated":true}});
        let (status, body) = call(&s, SAM, Method::POST, "/v1/graphql", &bad).await;
        assert_eq!(status, 200);
        let response: Value = serde_json::from_str(&body).unwrap();
        assert!(response["errors"].is_array());
        assert!(response["data"].is_null());
        let huge = json!({"operationName":"Search","variables":{"q":"x".repeat(8192)}});
        assert_eq!(
            call(&s, SAM, Method::POST, "/v1/graphql", &huge).await.0,
            413
        );
        let mutation = json!({"query":"mutation { remove }"});
        let (status, body) = call(&s, SAM, Method::POST, "/v1/graphql", &mutation).await;
        if cfg!(feature = "graphql-poc") {
            assert_eq!(status, 200);
            assert!(serde_json::from_str::<Value>(&body).unwrap()["errors"].is_array());
        } else {
            assert_eq!(status, 400);
        }
    }

    #[cfg(feature = "graphql-poc")]
    async fn query(state: &Arc<seikika_api::AppState>, user: &str, id: &str, query: &str) -> Value {
        let request = json!({"query": query, "variables": {"id": id}});
        let (status, body) = call(state, user, Method::POST, "/v1/graphql", &request).await;
        assert_eq!(status, 200, "{body}");
        serde_json::from_str(&body).unwrap()
    }

    #[tokio::test]
    async fn tools_match_the_entity_page_and_visible_assignments() {
        let root = tempfile::tempdir().unwrap();
        let policy = json!({"adopter":"acme", "assignments":[{
            "id":"private", "issuer":"org", "standard":"release", "revision":"r1",
            "scope":COMPONENT, "scorecard":"private", "rule":"check", "delegates":[JUN]
        }]});
        std::fs::write(
            root.path().join("rebellion-policy.json"),
            policy.to_string(),
        )
        .unwrap();
        let config = seikika_api::Config {
            report_root: Some(root.path().into()),
            ..Default::default()
        };
        let private = |m: &mut seikika_model::Manifest| {
            m.scorecards.push(
                serde_json::from_value(json!({
                    "name":"private", "kind":"Component", "owner":"group:acme/platform",
                    "levels":["ready"], "facets":{"summary":"operator","details":"operator"},
                    "rules":[{"name":"check","level":"ready","check":"true","fix":"internal"}]
                }))
                .unwrap(),
            );
        };
        let Some(s) = start_changed(config, private).await else {
            return;
        };
        let tools =
            json!({"operationName":"EntityTools","variables":{"id":COMPONENT,"rated":true}});
        for (user, assigned) in [(SAM, false), (JUN, true), (ADA, true)] {
            let (_, page) = get(&s, user, "/v1/views/entity/component:acme%2Fpayments").await;
            let page: Value = serde_json::from_str(&page).unwrap();
            let (_, decisions) = get(&s, user, "/v1/rebellion").await;
            let decisions: Value = serde_json::from_str(&decisions).unwrap();
            assert_eq!(
                decisions["assignments"].as_array().unwrap().len(),
                usize::from(assigned)
            );
            let restricted = if user == ADA {
                json!({})
            } else {
                let marker = &page["scorecards"]["private"]["level"];
                assert_eq!(marker["redacted"], true);
                json!({"private": marker})
            };
            let (status, body) = call(&s, user, Method::POST, "/v1/graphql", &tools).await;
            assert_eq!(status, 200, "{body}");
            let (status, projection) = get(
                &s,
                user,
                "/v1/views/entity/component:acme%2Fpayments?view=tools",
            )
            .await;
            assert_eq!(status, 200, "{projection}");
            assert_eq!(
                serde_json::from_str::<Value>(&projection).unwrap(),
                serde_json::from_str::<Value>(&body).unwrap()["data"]["entity"]
            );
            assert_eq!(
                serde_json::from_str::<Value>(&body).unwrap(),
                json!({"data":{"entity":{
                    "snapshot":page["snapshot"], "refreshable":page["refreshable"],
                    "assigned":assigned, "restricted":restricted,
                    "actions":page["actions"], "freshness":page["freshness"]
                }}})
            );
        }
    }

    #[tokio::test]
    async fn registered_operations_apply_the_same_access_checks() {
        let Some(s) = start_with(seikika_api::Config {
            auth_mode: "token".into(),
            ..Default::default()
        })
        .await
        else {
            return;
        };
        for id in [RESTRICTED, "component:acme/missing"] {
            let request = json!({"operationName":"EntityTools","variables":{"id":id}});
            let (status, body) = call(&s, SAM, Method::POST, "/v1/graphql", &request).await;
            assert_eq!(status, 200);
            assert_eq!(
                serde_json::from_str::<Value>(&body).unwrap(),
                json!({"data":{"entity":null}})
            );
        }
        for request in [
            json!({"operationName":"PortalHome","query":"{ me }"}),
            json!({"operationName":"Other"}),
        ] {
            assert_eq!(
                call(&s, ADA, Method::POST, "/v1/graphql", &request).await.0,
                400
            );
        }
        let ops = json!({"operationName":"PortalOperations"});
        assert_eq!(
            call(&s, SAM, Method::POST, "/v1/graphql", &ops).await.0,
            403
        );
        assert_eq!(
            call(&s, ADA, Method::POST, "/v1/graphql", &ops).await.0,
            200
        );
    }

    #[cfg(feature = "graphql-poc")]
    #[tokio::test]
    async fn callers_choose_fields_but_cannot_discover_hidden_entities() {
        let Some(s) = start().await else { return };
        let narrow = "query($id: String!) { entity(id: $id) { actions { allowed } } }";
        for (user, allowed) in [(SAM, false), (JUN, true)] {
            assert_eq!(
                query(&s, user, COMPONENT, narrow).await,
                json!({"data":{"entity":{"actions":[{"allowed":allowed}]}}})
            );
        }
        for id in [RESTRICTED, "component:acme/missing"] {
            assert_eq!(
                query(&s, SAM, id, narrow).await,
                json!({"data":{"entity":null}})
            );
        }
        let invalid = "query($id: String!) { entity(id: $id) { unknownField } }";
        let answer = query(&s, SAM, COMPONENT, invalid).await;
        assert!(
            answer["errors"][0]["message"]
                .as_str()
                .unwrap()
                .contains("unknownField")
        );
    }
}
