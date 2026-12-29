//! Permission checks answered from a snapshot's own tuples show a caller exactly what OpenFGA
//! would, and never what a newer publication has taken away. Needs the `openfga` binary
//! (SEIKIKA_OPENFGA_BIN or PATH); skips otherwise. The Postgres test runs in
//! scripts/m3-acceptance.sh.

use seikika_api::decisions::Checks;
use seikika_authz::{Authorizer, Datastore, OpenFga, Tuple, fga_dsl, graph::TupleGraph};
use seikika_store::{PgStore, SharedMem, Store};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

/// A component is visible to its owner group's members, through nested groups, and to admins. A
/// note's readers exclude the blocked.
const MODEL: &str = "model
  schema 1.1
type user
type group
  relations
    define member: [user, group#member]
type portal
  relations
    define admin: [user]
type component
  relations
    define portal: [portal]
    define owner: [group]
    define can_view: member from owner or admin from portal
    define can_view_details: member from owner
type note
  relations
    define owner: [group]
    define blocked: [user]
    define can_view: member from owner but not blocked
";

fn document() -> Value {
    let from = |kind: &str| json!({"default": [format!("connector:{kind}")]});
    json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "locked", "title": "Locked", "owner": "group:g0", "seikika": "0.1"},
        "connectors": [{"name": "catalog", "package": "builtin:scim", "runtime": "remote",
                        "records": ["group", "component", "note"]}],
        "kinds": [
            {"name": "Group", "identityFrom": ["connector:catalog"], "sources": from("catalog"),
             "fields": {"names": {"type": "list"}},
             "map": [{"from": "catalog/group", "id": "'group:' + record.name",
                      "set": "{'names': record.names}"}]},
            {"name": "Component", "identityFrom": ["connector:catalog"], "sources": from("catalog"),
             "fields": {"title": {"type": "string"}, "owner": {"type": "ref", "to": "Group"},
                        "oncall": {"type": "string", "facet": "contact"}},
             "map": [{"from": "catalog/component", "id": "'component:' + record.name",
                      "set": "{'title': record.title, 'owner': 'group:' + record.owner, 'oncall': record.oncall}"}]},
            {"name": "Note", "identityFrom": ["connector:catalog"], "sources": from("catalog"),
             "fields": {"title": {"type": "string"}, "owner": {"type": "ref", "to": "Group"},
                        "blocked": {"type": "list"}},
             "map": [{"from": "catalog/note", "id": "'note:' + record.name",
                      "set": "{'title': record.title, 'owner': 'group:' + record.owner, 'blocked': record.blocked}"}]}
        ],
        "authz": {"model": "authz/model.fga", "tuples": [
            {"static": [{"user": "user:root", "relation": "admin", "object": "portal:locked"}]},
            {"kind": "Group", "emit": "entity.names.map(m, {'user': m, 'relation': 'member', 'object': entity.id})"},
            {"kind": "Component", "emit": "[{'user': 'portal:locked', 'relation': 'portal', 'object': entity.id}, {'user': entity.owner, 'relation': 'owner', 'object': entity.id}]"},
            {"kind": "Note", "emit": "[{'user': entity.owner, 'relation': 'owner', 'object': entity.id}] + entity.blocked.map(b, {'user': b, 'relation': 'blocked', 'object': entity.id})"}
        ]}
    })
}

/// A group and its members, separated by spaces.
fn group(name: &str, members: &str) -> Value {
    json!({"type": "record", "kind": "group", "externalId": format!("catalog:group/{name}"),
           "data": {"name": name, "names": members.split_whitespace().collect::<Vec<_>>()}})
}

fn component(name: &str, owner: &str) -> Value {
    json!({"type": "record", "kind": "component", "externalId": format!("catalog:component/{name}"),
           "data": {"name": name, "title": name, "owner": owner, "oncall": "555-0100"}})
}

fn note(name: &str, owner: &str, blocked: &[&str]) -> Value {
    json!({"type": "record", "kind": "note", "externalId": format!("catalog:note/{name}"),
           "data": {"name": name, "title": name, "owner": owner, "blocked": blocked}})
}

fn catalog() -> Vec<Value> {
    let mut records = vec![
        group("g0", "user:ann"),
        group("g1", "user:ben group:g0#member"),
        group("g2", ""),
        note("open", "g1", &[]),
        note("closed", "g1", &["user:ann"]),
    ];
    records.extend((0..12).map(|i| component(&format!("c{i}"), &format!("g{}", i % 3))));
    records
}

/// OpenFGA, counting the checks it is asked.
struct Counted(OpenFga, Arc<AtomicU64>);

#[async_trait::async_trait]
impl Authorizer for Counted {
    async fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, String> {
        self.0.check(user, relation, object).await
    }
    async fn batch_check(&self, checks: &[Tuple]) -> Result<Vec<bool>, String> {
        self.1.fetch_add(checks.len() as u64, Ordering::SeqCst);
        self.0.batch_check(checks).await
    }
    async fn list_objects(&self, user: &str, rel: &str, ty: &str) -> Result<Vec<String>, String> {
        self.0.list_objects(user, rel, ty).await
    }
    fn model(&self) -> &Value {
        &self.0.model
    }
    fn graph(&self, tuples: &[Value]) -> Option<TupleGraph> {
        self.0.graph(tuples)
    }
    async fn sync_tuples(&self, added: &[Tuple], removed: &[Tuple]) -> Result<(), String> {
        self.0.sync_tuples(added, removed).await
    }
}

fn openfga_available() -> bool {
    let found = std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output()
        .is_ok();
    assert!(
        found || std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
        "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
    );
    if !found {
        eprintln!("skipping: openfga binary not found (set SEIKIKA_OPENFGA_BIN)");
    }
    found
}

struct Portal {
    state: Arc<seikika_api::AppState>,
    app: axum::Router,
    asked: Arc<AtomicU64>,
    publisher: tokio::task::JoinHandle<()>,
}

impl Portal {
    async fn start(
        checks: Checks,
        store: Arc<dyn Store>,
        pg: Option<PgStore>,
        fga: OpenFga,
    ) -> Self {
        Self::start_as(document(), checks, store, pg, fga).await
    }

    async fn start_as(
        document: Value,
        checks: Checks,
        store: Arc<dyn Store>,
        pg: Option<PgStore>,
        fga: OpenFga,
    ) -> Self {
        let (manifest, problems) = seikika_model::validate_manifest(&document, "seikika.yaml");
        let manifest = manifest.unwrap_or_else(|| panic!("{problems:?}"));
        let asked = Arc::new(AtomicU64::new(0));
        let config = seikika_api::Config {
            debounce: Duration::from_millis(5),
            poll: Duration::from_millis(50),
            authz_checks: checks,
            ..Default::default()
        };
        let authn = seikika_authz::authn::Authenticator::new(
            seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
            None,
        );
        let authz: Arc<dyn Authorizer> = Arc::new(Counted(fga, asked.clone()));
        let state =
            seikika_api::app_state_with(manifest, &document, store, pg, config, authn, Some(authz));
        let publisher = tokio::spawn(state.clone().run_snapshot_loop());
        let app = seikika_api::routes::router(state.clone());
        Self {
            state,
            app,
            asked,
            publisher,
        }
    }

    async fn in_memory(checks: Checks) -> Self {
        let model = fga_dsl::to_json(MODEL).unwrap();
        let fga = OpenFga::start(Datastore::Memory, "locked", model)
            .await
            .unwrap();
        let store = Arc::new(SharedMem(Mutex::new(Default::default())));
        Self::start(checks, store, None, fga).await
    }

    async fn write(&self, records: &[Value]) -> u64 {
        self.state.store.ingest("catalog", records).await.unwrap();
        self.state.changed.notify_one();
        self.state.store.input_version().await.unwrap()
    }

    /// Status, the input version of the snapshot that answered, and the body.
    async fn get(&self, path: &str, user: &str) -> (u16, Option<u64>, Value) {
        let request = axum::http::Request::get(path)
            .header("x-seikika-user", user)
            .body(axum::body::Body::empty())
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let version = response
            .headers()
            .get("x-seikika-snapshot")
            .and_then(|v| seikika_api::state::parse_min_snapshot(v.to_str().ok()?));
        let status = response.status().as_u16();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            version,
            serde_json::from_slice(&body).unwrap_or(Value::Null),
        )
    }
}

fn listed(page: &Value) -> Vec<&str> {
    let items = page["items"].as_array().unwrap_or_else(|| panic!("{page}"));
    items.iter().map(|i| i["id"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn every_read_is_what_openfga_would_allow_after_each_change() {
    if !openfga_available() {
        return;
    }
    let ours = Portal::in_memory(Checks::Snapshot).await;
    let reference = Portal::in_memory(Checks::OpenFga).await;
    // Each change, and whether ann, then ben, may see component:c2 (owned by g2) once it is in.
    let changes: Vec<(Vec<Value>, [bool; 2])> = vec![
        (catalog(), [false, false]),
        (vec![group("g2", "user:ben")], [false, true]),
        (vec![group("g2", "group:g1#member")], [true, true]),
        (vec![group("g1", "user:ben")], [false, true]),
        (vec![component("c2", "g0")], [true, false]),
        (vec![group("g0", "")], [false, false]),
        // Two groups that contain each other, and a component added to one of them.
        (
            vec![
                group("g0", "group:g1#member"),
                group("g1", "group:g0#member user:ann"),
                component("late", "g0"),
            ],
            [true, false],
        ),
        (vec![note("open", "g0", &["user:ann"])], [true, false]),
    ];
    for (step, (records, visible)) in changes.into_iter().enumerate() {
        let version = ours.write(&records).await;
        assert_eq!(reference.write(&records).await, version);
        let mut paths = vec![
            format!("/v1/entities?min_snapshot={version}&include=relations"),
            format!("/v1/entities?min_snapshot={version}&limit=3"),
            format!(
                "/v1/entities?min_snapshot={version}&kind=Component&filter=entity.owner=='group:g0'"
            ),
            // A filter on the owner-only field must not tell anyone else what it holds.
            format!("/v1/entities?min_snapshot={version}&filter=entity.oncall=='555-0100'"),
            format!("/v1/entities/group:g0/graph?min_snapshot={version}&depth=3"),
        ];
        let named = [
            "component:c0",
            "component:c1",
            "component:c2",
            "component:late",
            "note:open",
            "note:closed",
            "group:g1",
            "component:nowhere",
        ];
        paths.extend(named.map(|id| format!("/v1/entities/{id}?min_snapshot={version}")));
        for user in ["ann", "ben", "root", "stranger"] {
            for path in &paths {
                let (path, asked) = (path.replace('\'', "%27"), path);
                let (got, expected) = (
                    ours.get(&path, user).await,
                    reference.get(&path, user).await,
                );
                assert_eq!(got, expected, "step {step}: {user} {asked}");
                assert!(
                    [200, 404].contains(&got.0),
                    "step {step}: {user} {asked}: {got:?}"
                );
            }
        }
        // The comparison alone would pass if both were wrong the same way.
        for (user, visible) in ["ann", "ben"].into_iter().zip(visible) {
            let (status, ..) = ours.get("/v1/entities/component:c2", user).await;
            assert_eq!(status == 200, visible, "step {step}: {user}");
            let (_, _, page) = ours.get("/v1/entities?kind=Component", user).await;
            assert_eq!(
                listed(&page).contains(&"component:c2"),
                visible,
                "step {step}: {user}"
            );
        }
        let (_, _, page) = ours.get("/v1/entities?kind=Component", "stranger").await;
        assert!(listed(&page).is_empty(), "step {step}: {page}");
    }
}

#[tokio::test]
async fn openfga_is_asked_only_what_the_tuples_do_not_settle() {
    if !openfga_available() {
        return;
    }
    // Groups that contain each other put a loop under the `but not` a note's readers are defined
    // with, for anyone in neither. OpenFGA answers those.
    let looped = vec![group("g0", "user:ann group:g1#member")];
    for (checks, always) in [
        (Checks::Snapshot, false),
        (Checks::Verify, true),
        (Checks::OpenFga, true),
    ] {
        let portal = Portal::in_memory(checks).await;
        for (records, kind, user, asks, visible) in [
            (catalog(), "Component", "ann", always, 8),
            (vec![], "Note", "ann", always, 1),
            (looped.clone(), "Component", "stranger", always, 0),
            (vec![], "Note", "stranger", true, 0),
        ] {
            let version = portal.write(&records).await;
            let before = portal.asked.load(Ordering::SeqCst);
            let path = format!("/v1/entities?kind={kind}&min_snapshot={version}");
            let (_, _, page) = portal.get(&path, user).await;
            assert_eq!(listed(&page).len(), visible, "{checks:?} {kind} {user}");
            let asked = portal.asked.load(Ordering::SeqCst) > before;
            assert_eq!(asked, asks, "{checks:?} {kind} {user}");
        }
    }
}

#[test]
fn the_setting_names_who_answers() {
    assert_eq!(Checks::parse(""), Ok(Checks::Snapshot));
    assert_eq!(Checks::parse("snapshot"), Ok(Checks::Snapshot));
    assert_eq!(Checks::parse(" verify "), Ok(Checks::Verify));
    assert_eq!(Checks::parse("openfga"), Ok(Checks::OpenFga));
    assert!(
        Checks::parse("off")
            .unwrap_err()
            .contains("SEIKIKA_AUTHZ_CHECKS=off")
    );
}

/// Two instances on one database, as deployed, while ann's membership of g0 comes and goes.
struct Shared {
    portals: [Portal; 2],
    /// The input version of each write, and whether ann may see g0's components from it on.
    history: Mutex<Vec<(u64, bool)>>,
    done: AtomicBool,
}

impl Shared {
    async fn start(url: &str) -> Arc<Self> {
        let model = fga_dsl::to_json(MODEL).unwrap();
        let instance = || async {
            let pg = PgStore::connect(url).await.unwrap();
            let datastore = Datastore::Postgres(url.to_owned());
            let fga = OpenFga::start(datastore, "locked", model.clone())
                .await
                .unwrap();
            seikika_authz::openfga::install_tuple_view(&pg.pool, &fga.place().unwrap().store)
                .await
                .unwrap();
            Portal::start(Checks::Snapshot, Arc::new(pg.clone()), Some(pg), fga).await
        };
        // One after the other: the second finds the store the first created.
        let first = instance().await;
        let portals = [first, instance().await];
        Arc::new(Self {
            portals,
            history: Mutex::default(),
            done: AtomicBool::new(false),
        })
    }

    async fn set_member(&self, member: bool) -> u64 {
        // Held so that no reader looks up a version before the write that made it is recorded.
        let members = if member { "user:ann" } else { "" };
        let version = self.portals[0].write(&[group("g0", members)]).await;
        self.history.lock().unwrap().push((version, member));
        version
    }

    fn was_member(&self, version: u64) -> bool {
        let history = self.history.lock().unwrap();
        history.iter().rev().find(|(v, _)| *v <= version).unwrap().1
    }

    /// Read on one instance until told to stop. Returns `(seen, served)` counts.
    async fn read(self: Arc<Self>, instance: usize) -> (usize, usize) {
        let (mut seen, mut answers) = (0, Vec::new());
        while !self.done.load(Ordering::SeqCst) {
            for path in ["/v1/entities/component:c0", "/v1/entities?kind=Component"] {
                let (status, version, body) = self.portals[instance].get(path, "ann").await;
                assert!([200, 404, 503].contains(&status), "{status} {body}");
                if let (200, Some(version)) = (status, version) {
                    let sees = body.get("items").is_none_or(|_| !listed(&body).is_empty());
                    answers.push((version, sees));
                    seen += usize::from(sees);
                }
            }
        }
        for (version, sees) in &answers {
            let allowed = self.was_member(*version);
            assert!(
                !sees || allowed,
                "instance {instance} showed snapshot {version} to a non-member"
            );
        }
        (seen, answers.len())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "scripts/m3-acceptance.sh runs this against disposable PostgreSQL"]
async fn no_instance_shows_a_revoked_entity_while_permissions_change() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M3 supplies its PostgreSQL URL");
    assert!(openfga_available(), "this test needs OpenFGA");
    let shared = Shared::start(&url).await;
    shared.portals[0].write(&catalog()).await;
    let first = shared.set_member(true).await;
    for portal in &shared.portals {
        portal
            .state
            .wait_for(first, Duration::from_secs(20))
            .await
            .expect("published");
    }
    let readers: Vec<_> = (0..8)
        .map(|i| tokio::spawn(shared.clone().read(i % 2)))
        .collect();
    for turn in 0..40 {
        let member = turn % 2 == 1;
        let version = shared.set_member(member).await;
        // Once either instance serves the change, neither may answer as if it had not happened,
        // though the other may not have caught up: it waits for it or refuses.
        let wrote = &shared.portals[turn / 2 % 2];
        wrote
            .state
            .wait_for(version, Duration::from_secs(20))
            .await
            .expect("published");
        for portal in &shared.portals {
            for path in ["/v1/entities/component:c0", "/v1/entities?kind=Component"] {
                let (status, _, body) = portal.get(path, "ann").await;
                let sees =
                    status == 200 && body.get("items").is_none_or(|_| !listed(&body).is_empty());
                assert!(!sees || member, "turn {turn}: {path} showed {body}");
                assert!(
                    sees || !member || status == 503,
                    "turn {turn}: {path} hid {body}"
                );
            }
        }
    }
    shared.done.store(true, Ordering::SeqCst);
    let (mut seen, mut served) = (0, 0);
    for reader in readers {
        let (s, n) = reader.await.unwrap();
        (seen, served) = (seen + s, served + n);
    }
    eprintln!("{served} answers under load, {seen} of them showing something");
    assert!(
        seen > 50 && served - seen > 50,
        "{seen} of {served}: too few of one outcome"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "scripts/m3-acceptance.sh runs this against disposable PostgreSQL"]
async fn tuples_another_release_installed_are_left_to_openfga() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M3 supplies its PostgreSQL URL");
    assert!(openfga_available(), "this test needs OpenFGA");
    let first = Shared::start(&url).await;
    let version = first.portals[0].write(&catalog()).await;
    for portal in &first.portals {
        portal
            .state
            .wait_for(version, Duration::from_secs(20))
            .await
            .expect("published");
    }
    for portal in &first.portals {
        portal.publisher.abort();
    }
    // A release that derives fewer tuples published this very snapshot.
    let pg = PgStore::connect(&url).await.unwrap();
    sqlx::query("DELETE FROM seikika.derived_tuples WHERE object = 'group:g0'")
        .execute(&pg.pool)
        .await
        .unwrap();
    let later = Shared::start(&url).await;
    let portal = &later.portals[0];
    portal
        .state
        .wait_for(version, Duration::from_secs(20))
        .await
        .expect("published");
    let (status, ..) = portal.get("/v1/entities/component:c0", "ann").await;
    assert_eq!(status, 404, "answered from tuples that are not installed");
    assert!(portal.asked.load(Ordering::SeqCst) > 0);
    // The next publication installs what this release derives, in full.
    let version = portal.write(&[component("another", "g0")]).await;
    let (status, ..) = portal
        .get(
            &format!("/v1/entities/component:c0?min_snapshot={version}"),
            "ann",
        )
        .await;
    assert_eq!(status, 200);
}

/// A count over time is of the entities that the caller may see now, a rule's result needs its own
/// permission, and an entity that is hidden is not found.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "scripts/m3-acceptance.sh runs this against disposable PostgreSQL"]
async fn history_counts_only_what_the_caller_may_see() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M3 supplies its PostgreSQL URL");
    assert!(openfga_available(), "this test needs OpenFGA");
    let mut document = document();
    document["scorecards"] = json!([{"name": "ready", "kind": "Component", "owner": "group:g0",
        "levels": ["bronze", "silver"], "facets": {"details": "owner"}, "rules": [
            {"name": "titled", "level": "bronze", "check": "has(entity.title)"},
            {"name": "oncall", "level": "silver", "check": "has(entity.oncall)"}]}]);
    let campaign = |name: &str, include: Value| {
        json!({"name": name, "owner": "group:g0", "start": "2026-01-01", "end": "2999-12-31",
            "includes": [include]})
    };
    document["campaigns"] = json!([
        campaign("silver", json!({"scorecard": "ready", "atLeast": "silver"})),
        campaign("oncall", json!({"scorecard": "ready", "rules": ["oncall"]})),
    ]);
    let pg = PgStore::connect(&url).await.unwrap();
    // A guest sees every component, and what only its owners may know of none.
    let guests = [
        ("admin: [user]", "admin: [user]\n    define guest: [user]"),
        (
            "admin from portal",
            "admin from portal or guest from portal",
        ),
    ];
    let model = guests
        .into_iter()
        .fold(MODEL.to_owned(), |m, (from, to)| m.replace(from, to));
    let guest = json!({"user": "user:guest", "relation": "guest", "object": "portal:locked"});
    document["authz"]["tuples"][0]["static"]
        .as_array_mut()
        .unwrap()
        .push(guest);
    let model = fga_dsl::to_json(&model).unwrap();
    let fga = OpenFga::start(Datastore::Postgres(url), "locked", model)
        .await
        .unwrap();
    let tuples = &fga.place().unwrap().store;
    seikika_authz::openfga::install_tuple_view(&pg.pool, tuples)
        .await
        .unwrap();
    let store = Arc::new(pg.clone());
    let portal = Portal::start_as(document, Checks::Snapshot, store, Some(pg.clone()), fga).await;
    let version = portal.write(&catalog()).await;
    let published = portal.state.wait_for(version, Duration::from_secs(20));
    published.await.expect("published");

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let day = |back: u64| seikika_connect::hub::rfc3339(now - back * 86_400)[..10].to_owned();
    let result = |entity: &str, silver: bool| seikika_store::history::Standing {
        scorecard: "ready".into(),
        entity: entity.into(),
        level: if silver { "silver" } else { "bronze" }.into(),
        owner: "group:g0".into(),
        outcomes: [
            ("titled".to_owned(), "pass".to_owned()),
            (
                "oncall".to_owned(),
                if silver { "pass" } else { "fail" }.to_owned(),
            ),
        ]
        .into(),
    };
    // Ann sees c0 (g0) and not c2 (g2). `gone` is in the catalog no more.
    let ids = ["component:c0", "component:c2", "component:gone"];
    for (back, silver) in [(5, false), (2, true)] {
        let results = ids.map(|id| result(id, silver));
        pg.record_scores("locked", &day(back), &results)
            .await
            .unwrap();
    }
    let counts = async |path: &str, user: &str, key: &str| -> Vec<Value> {
        let (status, _, body) = portal.get(path, user).await;
        assert_eq!(status, 200, "{path} {user}: {body}");
        let days = body["days"].as_array().unwrap();
        days.iter().map(|d| d[key].clone()).collect()
    };
    let path = "/v1/scorecards/ready/history?days=4";
    let (bronze, silver) = (json!({"bronze": 1}), json!({"silver": 1}));
    assert_eq!(
        counts(path, "ann", "levels").await,
        [&bronze, &silver, &silver, &silver].map(Clone::clone)
    );
    assert!(counts(path, "stranger", "levels").await.is_empty());
    let rule = "/v1/scorecards/ready/history?days=10&rule=oncall";
    let passes = counts(rule, "ann", "outcomes").await;
    assert_eq!(
        passes.len(),
        6,
        "nothing before the first record: {passes:?}"
    );
    assert_eq!(passes[5], json!({"pass": 1}));
    let all = counts(path, "guest", "levels").await;
    assert_eq!(all[3], json!({"silver": 2}));
    assert!(counts(rule, "guest", "outcomes").await.is_empty());
    let owner = format!("{path}&owner=group:g1");
    assert!(counts(&owner, "guest", "levels").await.is_empty());

    let path = "/v1/campaigns/silver/history?days=4";
    assert_eq!(counts(path, "root", "inScope").await, [2, 2, 2, 2]);
    assert_eq!(counts(path, "root", "meeting").await, [0, 2, 2, 2]);
    let path = "/v1/campaigns/oncall/history?days=4";
    assert_eq!(counts(path, "ann", "meeting").await, [0, 1, 1, 1]);
    assert!(counts(path, "guest", "meeting").await.is_empty());

    let (_, _, own) = portal.get("/v1/entities/component:c0/history", "ann").await;
    assert_eq!(
        own["changes"],
        json!([{"day": day(2), "scorecard": "ready", "from": "bronze", "to": "silver",
            "rules": [{"rule": "oncall", "from": "fail", "to": "pass"}]}])
    );
    let (_, _, seen) = portal
        .get("/v1/entities/component:c0/history", "guest")
        .await;
    assert_eq!(seen["changes"][0]["to"], "silver");
    assert_eq!(seen["changes"][0]["rules"], json!([]));
    // An agent gets the same, told by the days on which it changed.
    for (arguments, told) in [
        (
            json!({"scorecard": "ready", "days": 4}),
            format!("- {}: 1 bronze\n- {}: 1 silver", day(3), day(2)),
        ),
        (
            json!({"campaign": "silver", "days": 4, "owner": "group:g0"}),
            format!("- {}: 0 of 1 meet it\n- {}: 1 of 1 meet it", day(3), day(2)),
        ),
        (
            json!({"id": "component:c0"}),
            format!("- {} ready: bronze → silver; oncall fail → pass", day(2)),
        ),
    ] {
        let params = json!({"name": "result_history", "arguments": arguments});
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params});
        let request = axum::http::Request::post("/mcp")
            .header("x-seikika-user", "ann")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(call.to_string()))
            .unwrap();
        let response = portal.app.clone().oneshot(request).await.unwrap();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        let text = body["result"]["content"][0]["text"].as_str();
        assert!(text.is_some_and(|t| t.trim() == told), "{body}");
    }
    for (path, user) in [
        ("/v1/entities/component:c2/history", "ann"),
        ("/v1/entities/component:gone/history", "root"),
        ("/v1/scorecards/nothing/history", "root"),
        ("/v1/scorecards/ready/history?rule=nothing", "root"),
        ("/v1/campaigns/nothing/history", "root"),
    ] {
        assert_eq!(portal.get(path, user).await.0, 404, "{path} {user}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "scripts/m3-acceptance.sh runs this against disposable PostgreSQL"]
async fn an_instance_that_lags_answers_from_no_permissions_that_were_replaced() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M3 supplies its PostgreSQL URL");
    assert!(openfga_available(), "this test needs OpenFGA");
    let shared = Shared::start(&url).await;
    let [ahead, behind] = &shared.portals;
    ahead.write(&catalog()).await;
    let first = shared.set_member(true).await;
    for portal in &shared.portals {
        let published = portal.state.wait_for(first, Duration::from_secs(20)).await;
        published.expect("published");
    }
    // `behind` has decided that ann sees c0, and then hears of no other publication.
    let (status, ..) = behind.get("/v1/entities/component:c0", "ann").await;
    assert_eq!(status, 200);
    behind.publisher.abort();
    let revoked = shared.set_member(false).await;
    let published = ahead.state.wait_for(revoked, Duration::from_secs(20)).await;
    published.expect("published");
    // Outside a read that is checked against the published snapshot, as in a write or a live read.
    let ann = seikika_api::access::Caller {
        user: "user:ann".into(),
        subject: "ann".into(),
        method: "dev",
        reader: Default::default(),
    };
    let seen = behind.state.visibility(&ann, &["component:c0"]).await;
    let seen = seen.expect("OpenFGA answers");
    assert!(!seen[0].view, "decided from the replaced permissions");

    // The same snapshot with other permissions, as after going to another policy and back.
    let (status, ..) = ahead.get("/v1/entities/group:g0", "ann").await;
    assert_eq!(status, 200);
    ahead.publisher.abort();
    let pg = PgStore::connect(&url).await.unwrap();
    sqlx::query("UPDATE seikika.publication_head SET generation = generation + 1")
        .execute(&pg.pool)
        .await
        .unwrap();
    let (status, ..) = ahead.get("/v1/entities/group:g0", "ann").await;
    assert_eq!(
        status, 503,
        "answered under a permission generation that ended"
    );
}

/// The difference names what its reader may not see, so a reader gets none.
#[tokio::test]
async fn only_an_administrator_may_plan_a_change() {
    if !openfga_available() {
        return;
    }
    let portal = Portal::in_memory(Checks::Snapshot).await;
    let version = portal.write(&catalog()).await;
    portal
        .get(&format!("/v1/snapshot?min_snapshot={version}"), "root")
        .await;
    let mut changed = document();
    changed["kinds"][1]["map"][0]["id"] = "'component:next-' + record.name".into();
    // This portal's own Group is a shortcut of these tests that validation refuses.
    changed["kinds"].as_array_mut().unwrap().remove(0);
    for kind in changed["kinds"].as_array_mut().unwrap() {
        kind["fields"]["owner"] = json!({"type": "string"});
    }
    changed["authz"]["tuples"].as_array_mut().unwrap().remove(1);
    let read = Arc::new(AtomicBool::new(false));
    let plan = async |user: &str| {
        let (read, body) = (read.clone(), json!({"manifest": changed}).to_string());
        let body = futures_util::stream::once(async move {
            read.store(true, Ordering::SeqCst);
            Ok::<_, std::convert::Infallible>(body)
        });
        let request = axum::http::Request::post("/v1/plans")
            .header("x-seikika-user", user)
            .header("content-type", "application/json")
            .body(axum::body::Body::from_stream(body))
            .unwrap();
        let answer = portal.app.clone().oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
        (status, String::from_utf8(body.unwrap().into()).unwrap())
    };
    let (status, answer) = plan("ann").await;
    assert_eq!(status, 403, "{answer}");
    assert!(!answer.contains("component:"), "{answer}");
    assert!(!read.load(Ordering::SeqCst), "read a request it refuses");
    let (status, answer) = plan("root").await;
    assert_eq!(status, 200, "{answer}");
    assert!(answer.contains("component:next-c2"), "{answer}");
}
