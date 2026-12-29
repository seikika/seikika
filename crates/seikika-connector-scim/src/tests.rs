//! Every test speaks SCIM to the real handler, against a portal that is the real in-memory store
//! behind the two routes the connector uses.

use super::*;
use axum::Json;
use seikika_store::{OwnRecords, SharedMem, Store, StoreError};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

const OLD: &str = "idp";

/// The portal, and how it misbehaves next.
#[derive(Default)]
struct Fake {
    store: std::sync::Mutex<Arc<SharedMem>>,
    epoch: AtomicUsize,
    /// This many batches are refused.
    refuse: AtomicUsize,
    /// This many batches are stored, and the answer gets lost.
    lose: AtomicUsize,
    batches: std::sync::Mutex<Vec<Vec<Value>>>,
}

fn takes_one(count: &AtomicUsize) -> bool {
    let less = |n: usize| n.checked_sub(1);
    count
        .fetch_update(Ordering::SeqCst, Ordering::SeqCst, less)
        .is_ok()
}

impl Fake {
    fn store(&self) -> Arc<SharedMem> {
        self.store.lock().unwrap().clone()
    }

    /// The portal starts again with nothing in it.
    fn wipe(&self) {
        *self.store.lock().unwrap() = Arc::default();
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }

    /// The catalog records it holds, without the connector's memory.
    async fn catalog(&self) -> BTreeMap<String, Value> {
        let all = self.store().snapshot().await.unwrap().records;
        all.into_iter().map(|r| (r.external_id, r.data)).collect()
    }

    async fn members(&self, group: &str) -> Value {
        self.catalog().await[&format!("idp:group/{group}")]["members"].clone()
    }
}

async fn ingest(State(fake): State<Arc<Fake>>, Json(batch): Json<Vec<Value>>) -> Response {
    let unavailable = || (StatusCode::SERVICE_UNAVAILABLE, "try again").into_response();
    if takes_one(&fake.refuse) {
        return unavailable();
    }
    fake.batches.lock().unwrap().push(batch.clone());
    match fake.store().ingest(OLD, &batch).await {
        Ok(_) if takes_one(&fake.lose) => unavailable(),
        Ok(version) => Json(json!({"input_version": version})).into_response(),
        Err(StoreError::Changed(why)) => (StatusCode::CONFLICT, why).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn records(
    State(fake): State<Arc<Fake>>,
    Query(q): Query<HashMap<String, String>>,
) -> Json<Value> {
    let store = fake.store();
    let version = store.input_version().await.unwrap();
    let query = OwnRecords {
        connector: OLD,
        kind: &q["kind"],
        since: q["since"].parse().unwrap(),
        after: &q["after"],
    };
    let records = store.own_records(query).await.unwrap();
    let epoch = fake.epoch.load(Ordering::SeqCst).to_string();
    Json(json!({"epoch": epoch, "version": version, "records": records}))
}

struct Test {
    fake: Arc<Fake>,
    url: String,
    app: Arc<App>,
}

impl Test {
    async fn new() -> Test {
        let fake = Arc::new(Fake::default());
        let router = Router::new()
            .route("/v1/ingest", axum::routing::post(ingest))
            .route("/v1/connectors/idp/records", get(records))
            .layer(axum::extract::DefaultBodyLimit::max(8 << 20))
            .with_state(fake.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let app = Self::connector(&url, false).await;
        Test { fake, url, app }
    }

    /// Another connector process on the same portal.
    async fn connector(url: &str, forget: bool) -> Arc<App> {
        let app = Arc::new(App {
            scim_token: None,
            keeper: Mutex::new(Keeper::new(Portal::new(url, OLD, None))),
            ready: watch::Sender::new(false),
        });
        get_ready(app.clone(), forget).await;
        app
    }

    async fn restart(&mut self) {
        self.app = Self::connector(&self.url, false).await;
    }

    /// Sends a request, and returns its status and what it says.
    async fn send(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        send(&self.app, method, path, body).await
    }

    /// Creates a resource and returns its id.
    async fn create(&self, endpoint: &str, body: Value) -> String {
        let (status, made) = self.send("POST", endpoint, body).await;
        assert_eq!(status, 201, "{made}");
        made["id"].as_str().unwrap().to_owned()
    }

    async fn user(&self, login: &str) -> String {
        self.create("Users", json!({"userName": login})).await
    }

    async fn group(&self, name: &str, members: &[&String]) -> String {
        let members: Vec<Value> = members.iter().map(|m| json!({"value": m})).collect();
        let group = json!({"displayName": name, "members": members});
        self.create("Groups", group).await
    }

    async fn patch(&self, path: &str, operations: Value) -> u16 {
        let body = json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": operations,
        });
        self.send("PATCH", path, body).await.0
    }

    async fn found(&self, query: &str) -> Vec<Value> {
        let (status, page) = self.send("GET", query, Value::Null).await;
        assert_eq!(status, 200, "{page}");
        page["Resources"].as_array().unwrap().clone()
    }
}

async fn send(app: &Arc<App>, method: &str, path: &str, body: Value) -> (u16, Value) {
    let uri = format!("/{path}").replace(' ', "%20").replace('"', "%22");
    let uri: axum::http::Uri = uri.replace('[', "%5B").replace(']', "%5D").parse().unwrap();
    let query = Query::try_from_uri(&uri).unwrap();
    let path = Path(uri.path()[1..].to_owned());
    let request = axum::http::Request::builder().method(method);
    let request = request.body(body.to_string().into()).unwrap();
    let answer = handle(State(app.clone()), path, query, request).await;
    let status = answer.status().as_u16();
    let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
    let body = serde_json::from_slice(&body.unwrap()).unwrap_or_default();
    (status, body)
}

#[test]
fn only_an_explicit_loopback_demo_can_omit_provisioning_credentials() {
    let local = "[::1]:9100".parse().unwrap();
    let shared = "0.0.0.0:9100".parse().unwrap();
    assert!(inbound_token(local, None, true).unwrap().is_none());
    assert!(inbound_token(local, None, false).is_err());
    assert!(inbound_token(shared, None, true).is_err());
    assert!(inbound_token(shared, Some(" ".into()), false).is_err());
    let given = inbound_token(shared, Some("test-token".into()), false);
    assert!(given.unwrap().is_some());
}

#[test]
fn only_the_configured_bearer_token_is_authorized() {
    let mut h = HeaderMap::new();
    assert!(authorized(None, &h));
    assert!(!authorized(Some("s3"), &h));
    for (presented, accepted) in [
        ("Bearer s3", true),
        ("bearer s3", true),
        ("Bearer other", false),
        ("Bearer ", false),
        ("Basic s3", false),
        ("s3", false),
    ] {
        h.insert("authorization", presented.parse().unwrap());
        assert_eq!(authorized(Some("s3"), &h), accepted, "{presented}");
    }
}

#[tokio::test]
async fn every_request_needs_the_token_whatever_it_asks_for() {
    let portal = Portal::new("http://127.0.0.1:1", OLD, None);
    let app = Arc::new(App {
        scim_token: Some("s3".into()),
        keeper: Mutex::new(Keeper::new(portal)),
        ready: watch::Sender::new(true),
    });
    for (method, path) in [
        ("GET", "ServiceProviderConfig"),
        ("GET", "Users"),
        ("POST", "Users"),
        ("PATCH", "Groups/1"),
        ("DELETE", "Users/1"),
        ("GET", "nothing"),
    ] {
        let (status, _) = send(&app, method, path, json!({})).await;
        assert_eq!(status, 401, "{method} {path}");
    }
}

#[tokio::test]
async fn a_request_that_is_too_large_is_refused_and_changes_nothing() {
    let t = Test::new().await;
    let named = |size: usize| json!({"userName": "ada", "x-padding": "x".repeat(size)});
    let (status, answer) = t.send("POST", "Users", named(32 << 20)).await;
    assert_eq!(status, 413, "{answer}");
    // The name is still free.
    assert_eq!(t.send("POST", "Users", named(1 << 20)).await.0, 201);
}

#[tokio::test(start_paused = true)]
async fn an_unread_directory_answers_try_again_rather_than_not_found() {
    let app = Arc::new(App {
        scim_token: None,
        keeper: Mutex::new(Keeper::new(Portal::new("http://127.0.0.1:1", OLD, None))),
        ready: watch::Sender::new(false),
    });
    let (status, _) = send(&app, "GET", "Users/1", Value::Null).await;
    assert_eq!(status, 503);
}

#[tokio::test]
async fn a_change_right_after_a_start_waits_for_the_directory() {
    let t = Test::new().await;
    let app = Arc::new(App {
        scim_token: None,
        keeper: Mutex::new(Keeper::new(Portal::new(&t.url, OLD, None))),
        ready: watch::Sender::new(false),
    });
    let start = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        get_ready(app.clone(), false).await;
    };
    let ada = json!({"userName": "ada"});
    let ((status, made), ()) = tokio::join!(send(&app, "POST", "Users", ada), start);
    assert_eq!(status, 201, "{made}");
}

#[tokio::test]
async fn a_person_becomes_a_record_with_the_best_name_and_address() {
    let t = Test::new().await;
    let entra = json!({
        "schemas": [scim::USER, scim::ENTERPRISE],
        "externalId": "0a21f0f2-8d2a-4f8e-bf98-7363c4aed4ef",
        "userName": "ada@example.com",
        "active": true,
        "emails": [
            {"type": "other", "value": "a@example.org"},
            {"primary": true, "type": "work", "value": "ada@example.com"},
        ],
        "name": {"givenName": "Ada", "familyName": "Lovelace"},
        "title": "Engineer",
        "roles": [],
        "preferredLanguage": "en",
        scim::ENTERPRISE: {"department": "Research", "manager": {"value": "x"}},
    });
    t.create("Users", entra).await;
    t.create(
        "Users",
        json!({"userName": "bob", "displayName": "Bob B", "password": "secret"}),
    )
    .await;
    let catalog = t.fake.catalog().await;
    let ada = json!({
        "login": "ada@example.com",
        "name": "Ada Lovelace",
        "email": "ada@example.com",
        "externalId": "0a21f0f2-8d2a-4f8e-bf98-7363c4aed4ef",
        "title": "Engineer",
        "department": "Research",
    });
    assert_eq!(catalog["idp:user/ada@example.com"], ada);
    let bob = json!({"login": "bob", "name": "Bob B", "email": ""});
    assert_eq!(catalog["idp:user/bob"], bob);
    let sent = format!("{:?}", t.fake.batches.lock().unwrap());
    assert!(!sent.contains("secret"), "a password is never stored");
}

#[tokio::test]
async fn a_deactivated_person_is_gone_from_the_portal_and_every_group() {
    let ways = [
        // Entra, with and without the flag for standard PATCH.
        json!([{"op": "Replace", "path": "active", "value": "False"}]),
        json!([{"op": "replace", "path": "active", "value": false}]),
        // Okta's integration network, and the same with full names.
        json!([{"op": "replace", "value": {"active": false}}]),
        json!([{"op": "replace", "value": {format!("{}:active", scim::USER): false}}]),
        // With an attribute the portal does not keep beside it.
        json!([
            {"op": "Add", "path": "nickName", "value": "A"},
            {"op": "Add", "path": "active", "value": "false"},
        ]),
    ];
    for way in ways {
        let t = Test::new().await;
        let (ada, bob) = (t.user("ada").await, t.user("bob").await);
        t.group("Core", &[&ada, &bob]).await;
        t.group("Ops", &[&ada]).await;
        t.fake.batches.lock().unwrap().clear();
        assert_eq!(t.patch(&format!("Users/{ada}"), way.clone()).await, 200);

        let catalog = t.fake.catalog().await;
        assert!(!catalog.contains_key("idp:user/ada"), "{way}");
        assert_eq!(t.fake.members("core").await, json!(["bob"]), "{way}");
        assert_eq!(t.fake.members("ops").await, json!([]), "{way}");
        // In one batch: there is no moment with half of it.
        assert_eq!(t.fake.batches.lock().unwrap().len(), 1);
        // The provider still finds them, so it does not create them again.
        let found = t.found("Users?filter=userName eq \"ada\"").await;
        assert_eq!(found[0]["active"], false);
    }
}

#[tokio::test]
async fn a_deactivated_person_comes_back_only_when_the_provider_says_so() {
    let t = Test::new().await;
    let ada = t.user("ada").await;
    let core = t.group("Core", &[&ada]).await;
    let (user, group) = (format!("Users/{ada}"), format!("Groups/{core}"));
    let put = |active: Value| json!({"userName": "ada", "active": active, "title": "x"});
    assert_eq!(t.send("PUT", &user, put(json!(false))).await.0, 200);

    // A replacement that does not say, one that says nothing, and joining a group again.
    assert_eq!(
        t.send("PUT", &user, json!({"userName": "ada"})).await.0,
        200
    );
    assert_eq!(t.send("PUT", &user, put(Value::Null)).await.0, 400);
    for bad in [
        json!([{"op": "remove", "path": "active"}]),
        json!([{"op": "replace", "path": "active", "value": null}]),
        json!([{"op": "replace", "path": "active", "value": "yes"}]),
    ] {
        assert_eq!(t.patch(&user, bad).await, 400);
    }
    let join = json!([{"op": "add", "path": "members", "value": [{"value": ada}]}]);
    assert_eq!(t.patch(&group, join).await, 204);
    assert!(!t.fake.catalog().await.contains_key("idp:user/ada"));
    assert_eq!(t.fake.members("core").await, json!([]));

    assert_eq!(t.send("PUT", &user, put(json!(true))).await.0, 200);
    assert!(t.fake.catalog().await.contains_key("idp:user/ada"));
    assert_eq!(t.fake.members("core").await, json!(["ada"]));
}

#[tokio::test]
async fn a_deleted_person_is_gone_and_no_late_request_brings_them_back() {
    let mut t = Test::new().await;
    let ada = t.user("ada").await;
    let core = t.group("Core", &[&ada]).await;
    let path = format!("Users/{ada}");
    assert_eq!(t.send("DELETE", &path, Value::Null).await.0, 204);
    for restarted in [false, true] {
        if restarted {
            t.restart().await;
        }
        assert!(!t.fake.catalog().await.contains_key("idp:user/ada"));
        assert_eq!(t.fake.members("core").await, json!([]));
        let late = json!({"userName": "ada", "active": true});
        assert_eq!(t.send("PUT", &path, late).await.0, 404);
        assert_eq!(t.send("DELETE", &path, Value::Null).await.0, 404);
        assert_eq!(t.send("GET", &path, Value::Null).await.0, 404);
    }
    // The next person with that login is somebody else, and in no group.
    let next = t.user("ada").await;
    assert_ne!(next, ada);
    assert_eq!(t.fake.members("core").await, json!([]));
    let (_, group) = t.send("GET", &format!("Groups/{core}"), Value::Null).await;
    assert_eq!(group["members"], json!([]), "a deleted person is no member");
}

#[tokio::test]
async fn a_member_that_is_removed_leaves_in_every_way_a_provider_writes_it() {
    let t = Test::new().await;
    let (ada, bob, cy) = (t.user("ada").await, t.user("bob").await, t.user("cy").await);
    let core = t.group("Core", &[]).await;
    let path = format!("Groups/{core}");
    let all = json!([&ada, &bob, &cy].map(|id| json!({"value": id})));
    let left = |ids: &[&String]| {
        ids.iter()
            .map(|id| json!({"value": id}))
            .collect::<Vec<_>>()
    };
    let ways = [
        // Entra: only the listed ones, although by the RFC this empties the group.
        (
            json!({"op": "Remove", "path": "members", "value": [{"value": ada}]}),
            json!(["bob", "cy"]),
        ),
        (
            json!({"op": "remove", "path": format!("members[value eq \"{ada}\"]")}),
            json!(["bob", "cy"]),
        ),
        (json!({"op": "remove", "path": "members"}), json!([])),
        (
            json!({"op": "replace", "path": "members", "value": left(&[&bob])}),
            json!(["bob"]),
        ),
        (
            json!({"op": "replace", "path": "members", "value": []}),
            json!([]),
        ),
        (
            json!({"op": "replace", "value": {"id": core, "displayName": "Core", "members": left(&[&cy])}}),
            json!(["cy"]),
        ),
        (
            json!({"op": "replace", "path": "members", "value": null}),
            json!([]),
        ),
    ];
    for (way, expected) in ways {
        let fill = json!([{"op": "Add", "path": "members", "value": all}]);
        assert_eq!(t.patch(&path, fill).await, 204);
        assert_eq!(t.fake.members("core").await, json!(["ada", "bob", "cy"]));
        assert_eq!(t.patch(&path, json!([way])).await, 204, "{way}");
        assert_eq!(t.fake.members("core").await, expected, "{way}");
    }
    let whole = json!({"displayName": "Core", "members": [{"value": bob, "display": "Bob"}]});
    assert_eq!(t.send("PUT", &path, whole).await.0, 200);
    assert_eq!(t.fake.members("core").await, json!(["bob"]));
    // A PUT without members has none, as Okta sends an empty group.
    assert_eq!(
        t.send("PUT", &path, json!({"displayName": "Core"})).await.0,
        200
    );
    assert_eq!(t.fake.members("core").await, json!([]));
}

#[tokio::test]
async fn a_patch_with_one_operation_that_cannot_be_read_changes_nothing() {
    let t = Test::new().await;
    let ada = t.user("ada").await;
    let core = t.group("Core", &[&ada]).await;
    let bad = [
        json!({"op": "remove", "path": "members", "value": [{"display": "ada"}]}),
        json!({"op": "remove", "path": "members[value pr]"}),
        json!({"op": "remove", "path": "members[display eq \"ada\"]"}),
        json!({"op": "remove", "path": "members[value eq 7]"}),
        json!({"op": "remove"}),
        json!({"op": "move", "path": "members"}),
        json!({"op": "remove", "path": "displayName"}),
        json!({"op": "replace", "path": "displayName", "value": " "}),
    ];
    for bad in bad {
        let rename = json!({"op": "replace", "path": "displayName", "value": "Other"});
        let both = json!([rename, bad]);
        assert_eq!(t.patch(&format!("Groups/{core}"), both).await, 400, "{bad}");
        assert_eq!(t.fake.members("core").await, json!(["ada"]));
    }
}

#[tokio::test]
async fn a_rename_moves_the_record_and_the_memberships() {
    let t = Test::new().await;
    let ada = t.user("ada").await;
    let core = t.group("Core Team", &[&ada]).await;
    let platform = t.group("Platform", &[&core]).await;
    let path = format!("Users/{ada}");
    let rename = json!([{"op": "Replace", "path": "userName", "value": "ada.l"}]);
    assert_eq!(t.patch(&path, rename).await, 200);
    let rename = json!([{"op": "Replace", "path": "displayName", "value": "Base"}]);
    assert_eq!(t.patch(&format!("Groups/{core}"), rename).await, 204);

    let catalog = t.fake.catalog().await;
    let names: Vec<&String> = catalog.keys().collect();
    assert_eq!(
        names,
        ["idp:group/base", "idp:group/platform", "idp:user/ada.l"]
    );
    assert_eq!(t.fake.members("base").await, json!(["ada.l"]));
    assert_eq!(
        catalog["idp:group/platform"]["memberGroups"],
        json!(["base"])
    );

    let gone = t
        .send("DELETE", &format!("Groups/{core}"), Value::Null)
        .await;
    assert_eq!(gone.0, 204);
    let catalog = t.fake.catalog().await;
    assert_eq!(catalog["idp:group/platform"].get("memberGroups"), None);
    assert!(!catalog.contains_key("idp:group/base"));
    assert_eq!(
        t.send("GET", &format!("Groups/{platform}"), Value::Null)
            .await
            .0,
        200
    );
}

#[tokio::test]
async fn members_that_arrive_before_their_person_count_once_the_person_does() {
    let t = Test::new().await;
    let group = json!({"displayName": "Core", "members": [{"value": "u-1"}]});
    t.create("Groups", group).await;
    assert_eq!(t.fake.members("core").await, json!([]));
    let (status, _) = t.send("PUT", "Users/u-1", json!({"userName": "ada"})).await;
    assert_eq!(status, 200);
    assert_eq!(t.fake.members("core").await, json!(["ada"]));
}

#[tokio::test]
async fn a_name_that_is_taken_is_a_conflict_and_changes_nothing() {
    let t = Test::new().await;
    let (ada, bob) = (t.user("ada").await, t.user("bob").await);
    t.group("Core Team", &[&ada]).await;
    for (endpoint, body) in [
        ("Users", json!({"userName": "ADA"})),
        ("Groups", json!({"displayName": "core team"})),
        ("Groups", json!({"displayName": "core:team"})),
    ] {
        let (status, problem) = t.send("POST", endpoint, body).await;
        assert_eq!((status, &problem["scimType"]), (409, &json!("uniqueness")));
    }
    let take = json!([{"op": "replace", "path": "userName", "value": "ada"}]);
    assert_eq!(t.patch(&format!("Users/{bob}"), take).await, 409);
    assert_eq!(t.fake.members("core-team").await, json!(["ada"]));
    assert!(t.fake.catalog().await.contains_key("idp:user/bob"));
    // Also when the other one is deactivated: they could come back.
    let leave = json!([{"op": "replace", "path": "active", "value": false}]);
    assert_eq!(t.patch(&format!("Users/{ada}"), leave).await, 200);
    assert_eq!(
        t.send("POST", "Users", json!({"userName": "ada"})).await.0,
        409
    );
}

#[tokio::test]
async fn a_login_that_would_mean_everyone_or_a_group_is_refused() {
    let t = Test::new().await;
    for login in ["*", "user:*", "team:core#member", "a b", "", " "] {
        let (status, _) = t.send("POST", "Users", json!({"userName": login})).await;
        assert_eq!(status, 400, "{login:?}");
    }
    t.group("Ops: *all* #1", &[]).await;
    let catalog = t.fake.catalog().await;
    assert_eq!(
        catalog.keys().collect::<Vec<_>>(),
        ["idp:group/ops---all---1"]
    );
}

#[tokio::test]
async fn a_restart_loses_nothing() {
    let mut t = Test::new().await;
    let (ada, bob) = (t.user("ada").await, t.user("bob").await);
    let core = t.group("Core", &[&ada, &bob]).await;
    let before = t.fake.catalog().await;
    t.fake.batches.lock().unwrap().clear();
    t.restart().await;
    assert_eq!(t.fake.catalog().await, before);
    assert!(
        t.fake.batches.lock().unwrap().is_empty(),
        "nothing to store"
    );
    let remove = json!([{"op": "Remove", "path": "members", "value": [{"value": ada}]}]);
    assert_eq!(t.patch(&format!("Groups/{core}"), remove).await, 204);
    assert_eq!(t.fake.members("core").await, json!(["bob"]));
}

#[tokio::test]
async fn a_change_the_portal_cannot_store_at_first_is_tried_again() {
    let t = Test::new().await;
    let ada = t.user("ada").await;
    let core = t.group("Core", &[&ada]).await;
    t.fake.refuse.store(2, Ordering::SeqCst);
    let gone = t.send("DELETE", &format!("Users/{ada}"), Value::Null).await;
    assert_eq!(gone.0, 204);
    assert_eq!(t.fake.members("core").await, json!([]));
    // The same when it was stored and only the answer got lost.
    for lost in ["DELETE", "GET"] {
        t.fake.lose.store(1, Ordering::SeqCst);
        let path = format!("Groups/{core}");
        let status = t.send("DELETE", &path, Value::Null).await.0;
        assert_eq!(status, if lost == "DELETE" { 204 } else { 404 });
    }
    t.fake.lose.store(1, Ordering::SeqCst);
    let bob = t.user("bob").await;
    assert_eq!(
        t.send("GET", &format!("Users/{bob}"), Value::Null).await.0,
        200
    );
    assert_eq!(t.found("Users").await.len(), 1);
}

#[tokio::test]
async fn two_connectors_on_one_portal_do_not_undo_each_other() {
    let t = Test::new().await;
    let (ada, bob, cy) = (t.user("ada").await, t.user("bob").await, t.user("cy").await);
    let core = t.group("Core", &[&ada, &bob]).await;
    let other = Test {
        fake: t.fake.clone(),
        url: t.url.clone(),
        app: Test::connector(&t.url, false).await,
    };
    let path = format!("Groups/{core}");
    let remove = json!([{"op": "Remove", "path": "members", "value": [{"value": ada}]}]);
    assert_eq!(t.patch(&path, remove).await, 204);
    // The other one read the group while Ada was in it.
    let add = json!([{"op": "Add", "path": "members", "value": [{"value": cy}]}]);
    assert_eq!(other.patch(&path, add).await, 204);
    assert_eq!(t.fake.members("core").await, json!(["bob", "cy"]));
    let answers = (0..20).map(|n| {
        let app = if n % 2 == 0 { &t.app } else { &other.app }.clone();
        let body = json!({"userName": format!("u{n}")});
        tokio::spawn(async move { send(&app, "POST", "Users", body).await.0 })
    });
    for answer in answers.collect::<Vec<_>>() {
        assert_eq!(answer.await.unwrap(), 201);
    }
    let users = t.fake.catalog().await;
    assert_eq!(
        users.keys().filter(|k| k.starts_with("idp:user/")).count(),
        23
    );
    assert_eq!(t.found("Users?count=1000").await.len(), 23);
}

#[tokio::test]
async fn a_portal_that_starts_empty_gets_everything_again() {
    let t = Test::new().await;
    let (ada, bob) = (t.user("ada").await, t.user("bob").await);
    t.group("Core", &[&ada, &bob]).await;
    t.send("DELETE", &format!("Users/{bob}"), Value::Null).await;
    let before = t.fake.catalog().await;
    t.fake.wipe();
    // Half of it arrives, then nothing for a moment.
    t.fake.refuse.store(1, Ordering::SeqCst);
    assert_eq!(t.send("GET", "Users", Value::Null).await.0, 503);
    assert_eq!(t.found("Users").await.len(), 1);
    assert_eq!(t.fake.catalog().await, before);
    let late = json!({"userName": "bob"});
    assert_eq!(t.send("PUT", &format!("Users/{bob}"), late).await.0, 404);
}

#[tokio::test]
async fn a_portal_restored_from_a_backup_counts_as_it_is_now() {
    let t = Test::new().await;
    t.user("ada").await;
    let backup = t.fake.store().0.lock().unwrap().clone();
    t.user("bob").await;
    let restore = || {
        let old = SharedMem(std::sync::Mutex::new(backup.clone()));
        *t.fake.store.lock().unwrap() = Arc::new(old);
    };
    restore();
    assert_eq!(t.found("Users").await.len(), 1);

    // The same when others stored more since the restore than was lost.
    t.user("bob").await;
    restore();
    for _ in 0..10 {
        t.fake.store().ingest("other", &[]).await.unwrap();
    }
    t.user("cy").await;
    let logins: Vec<Value> = t
        .found("Users")
        .await
        .iter()
        .map(|u| u["userName"].clone())
        .collect();
    assert_eq!(logins, ["ada", "cy"]);
    assert_eq!(t.fake.catalog().await.len(), 2);
}

#[tokio::test]
async fn records_of_an_earlier_release_stay_until_the_operator_says_so() {
    let mut t = Test::new().await;
    let old = json!([
        {"type": "record", "kind": "user", "externalId": "idp:user/ada", "data": {"login": "ada"}},
        {"type": "record", "kind": "user", "externalId": "idp:user/left", "data": {"login": "left"}},
        {"type": "record", "kind": "group", "externalId": "idp:group/core",
         "data": {"slug": "core", "members": ["ada", "left"]}},
    ]);
    t.fake.wipe();
    t.fake
        .store()
        .ingest(OLD, old.as_array().unwrap())
        .await
        .unwrap();
    // Asked too early, it removes nobody.
    for forget in [false, true] {
        t.app = Test::connector(&t.url, forget).await;
        assert_eq!(t.fake.catalog().await.len(), 3);
    }
    let ada = t.user("ada").await;
    t.group("Core", &[&ada]).await;
    assert_eq!(t.fake.members("core").await, json!(["ada"]));
    t.restart().await;
    assert!(t.fake.catalog().await.contains_key("idp:user/left"));

    t.app = Test::connector(&t.url, true).await;
    let catalog = t.fake.catalog().await;
    assert_eq!(
        catalog.keys().collect::<Vec<_>>(),
        ["idp:group/core", "idp:user/ada"]
    );
}

#[tokio::test]
async fn catalog_records_that_differ_are_corrected_at_the_start() {
    let mut t = Test::new().await;
    let ada = t.user("ada").await;
    t.group("Core", &[&ada]).await;
    t.restart().await;
    let before = t.fake.catalog().await;
    let half = json!([
        {"type": "record", "kind": "user", "externalId": "idp:user/left", "data": {"login": "left"}},
        {"type": "record", "kind": "group", "externalId": "idp:group/core",
         "data": {"slug": "core", "members": ["ada", "left"]}},
    ]);
    t.fake
        .store()
        .ingest(OLD, half.as_array().unwrap())
        .await
        .unwrap();
    t.restart().await;
    assert_eq!(t.fake.catalog().await, before);
}

#[tokio::test]
async fn a_change_of_many_groups_takes_away_before_it_gives() {
    // 60 groups of 4,000 people: more than one batch holds.
    let t = Test::new().await;
    let long = "x".repeat(40);
    let mut messages = Vec::new();
    let entry = |attributes: Value, members: &[String]| json!({"attributes": attributes, "members": members, "created": "", "modified": ""});
    let ids: Vec<String> = (0..4000).map(|n| format!("u{n}")).collect();
    for id in &ids {
        let data = entry(json!({"userName": format!("{id}-{long}")}), &[]);
        messages.push(json!({"type": "record", "kind": "connector-memory", "externalId": format!("idp:Users/{id}"), "data": data}));
    }
    for n in 0..60 {
        let data = entry(json!({"displayName": format!("g{n}")}), &ids);
        messages.push(json!({"type": "record", "kind": "connector-memory", "externalId": format!("idp:Groups/g{n}"), "data": data}));
    }
    t.fake.store().ingest(OLD, &messages).await.unwrap();
    let t = Test {
        app: Test::connector(&t.url, false).await,
        ..t
    };
    assert_eq!(t.fake.catalog().await.len(), 4060);
    t.fake.batches.lock().unwrap().clear();
    assert_eq!(t.send("DELETE", "Users/u7", Value::Null).await.0, 204);
    let batches = t.fake.batches.lock().unwrap().clone();
    assert!(batches.len() > 1, "{} batches", batches.len());
    assert_eq!(batches[0][0]["type"], "delete");
    for batch in &batches {
        assert!(json!(batch).to_string().len() < 8 << 20);
    }
    let gone = format!("u7-{long}");
    for (id, data) in t.fake.catalog().await {
        let listed = data["members"].as_array().into_iter().flatten();
        assert!(!listed.into_iter().any(|m| m == &json!(gone)), "{id}");
    }
}

#[tokio::test]
async fn lookups_find_people_and_groups_the_way_providers_ask() {
    let t = Test::new().await;
    let user = json!({
        "userName": "Ada@example.com", "externalId": "X-1",
        "emails": [{"type": "work", "value": "ada@example.com"}],
    });
    let ada = t.create("Users", user).await;
    t.user("bob").await;
    let core = t.group("Core Team", &[&ada]).await;
    let member = format!("Groups?filter=members eq \"{ada}\"");
    let both = format!("Groups?filter=id eq \"{core}\" and members eq \"{ada}\"");
    for (query, hits) in [
        ("Users?filter=userName eq \"ada@EXAMPLE.com\"", 1),
        ("Users?filter=userName Eq bob", 1),
        ("Users?filter=externalId eq \"X-1\"", 1),
        ("Users?filter=externalId eq \"x-1\"", 0),
        (
            "Users?filter=emails[type eq \"work\"].value eq \"ada@example.com\"",
            1,
        ),
        ("Users?filter=nickName eq \"ada\"", 0),
        ("Users?filter=userName eq \"3a1f4b52-none\"", 0),
        ("Groups?filter=displayName eq \"core team\"", 1),
        (
            "Groups?excludedAttributes=members&filter=displayName eq \"Core Team\"",
            1,
        ),
        (member.as_str(), 1),
        (both.as_str(), 1),
    ] {
        assert_eq!(t.found(query).await.len(), hits, "{query}");
    }
    let light = t.found("Groups?excludedAttributes=members").await;
    assert_eq!(light[0].get("members"), None);
    for refused in [
        "userName co \"a\"",
        "userName",
        "userName eq \"a\" or id eq \"b\"",
        "(id eq \"b\")",
    ] {
        let (status, problem) = t
            .send("GET", &format!("Users?filter={refused}"), Value::Null)
            .await;
        assert_eq!(
            (status, &problem["scimType"]),
            (400, &json!("invalidFilter")),
            "{refused}"
        );
    }
}

#[tokio::test]
async fn pages_cover_everyone_once() {
    let t = Test::new().await;
    for n in 0..7 {
        t.user(&format!("u{n}")).await;
    }
    let mut seen = Vec::new();
    for start in [1, 4, 7, 10] {
        let (_, page) = t
            .send(
                "GET",
                &format!("Users?startIndex={start}&count=3"),
                Value::Null,
            )
            .await;
        assert_eq!(
            (&page["totalResults"], &page["startIndex"]),
            (&json!(7), &json!(start))
        );
        let users = page["Resources"].as_array().unwrap();
        assert_eq!(page["itemsPerPage"], users.len());
        seen.extend(
            users
                .iter()
                .map(|u| u["userName"].as_str().unwrap().to_owned()),
        );
    }
    seen.sort();
    assert_eq!(seen, ["u0", "u1", "u2", "u3", "u4", "u5", "u6"]);
    assert_eq!(t.found("Users?count=0").await.len(), 0);
    assert_eq!(t.found("Users?startIndex=0&count=-1").await.len(), 0);
}

#[tokio::test]
async fn a_request_can_ask_for_parts_of_a_resource() {
    let t = Test::new().await;
    let user = json!({
        "userName": "ada", "title": "Engineer",
        "name": {"givenName": "Ada", "familyName": "L"},
        scim::ENTERPRISE: {"department": "Research"},
    });
    let ada = t.create("Users", user).await;
    let read = |query: String| {
        let t = &t;
        let path = format!("Users/{ada}?{query}");
        async move { t.send("GET", &path, Value::Null).await.1 }
    };
    let part = read("attributes=name.givenName,active".into()).await;
    let expected =
        json!({"schemas": [scim::USER], "id": ada, "name": {"givenName": "Ada"}, "active": true});
    assert_eq!(part, expected);
    let without = format!(
        "excludedAttributes=meta,name.familyName,{}:department",
        scim::ENTERPRISE
    );
    let part = read(without).await;
    let expected = json!({
        "schemas": [scim::USER], "id": ada, "userName": "ada", "title": "Engineer",
        "name": {"givenName": "Ada"}, "active": true,
    });
    assert_eq!(part, expected);
}

#[tokio::test]
async fn what_this_endpoint_can_do_is_described_and_read_only() {
    let t = Test::new().await;
    let (status, config) = t.send("GET", "ServiceProviderConfig", Value::Null).await;
    assert_eq!((status, &config["patch"]["supported"]), (200, &json!(true)));
    assert_eq!(t.found("ResourceTypes").await.len(), 2);
    assert_eq!(t.found("Schemas").await.len(), 4);
    let one = t
        .send("GET", &format!("Schemas/{}", scim::USER), Value::Null)
        .await;
    assert_eq!(one.1["id"], scim::USER);
    for (method, path, expected) in [
        ("POST", "Schemas", 405),
        ("GET", "Schemas/none", 404),
        ("DELETE", "Users", 405),
        ("POST", "Users/1", 405),
        ("GET", "Widgets", 404),
        ("DELETE", "Users/none", 404),
        ("PATCH", "Groups/none", 404),
    ] {
        let body = json!({"Operations": [{"op": "remove", "path": "members"}]});
        assert_eq!(
            t.send(method, path, body).await.0,
            expected,
            "{method} {path}"
        );
    }
}

#[tokio::test]
async fn work_addresses_change_the_way_entra_writes_them() {
    let t = Test::new().await;
    let ada = t.user("ada").await;
    let path = format!("Users/{ada}");
    let work = "emails[type eq \"work\"].value";
    for (operation, expected) in [
        (
            json!({"op": "Replace", "path": work, "value": "a@example.com"}),
            "a@example.com",
        ),
        (
            json!({"op": "Replace", "path": work, "value": "b@example.com"}),
            "b@example.com",
        ),
        (
            json!({"op": "Add", "value": {work: "c@example.com", "name.givenName": "Ada"}}),
            "c@example.com",
        ),
        (json!({"op": "Remove", "path": work}), ""),
    ] {
        assert_eq!(t.patch(&path, json!([operation])).await, 200, "{operation}");
        let catalog = t.fake.catalog().await;
        assert_eq!(catalog["idp:user/ada"]["email"], expected, "{operation}");
    }
}
