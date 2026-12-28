//! `authz.readers` lets a group read the restricted parts it is named for, and changes nothing
//! else: every answer is compared with that of the same portal without the grant. Needs the
//! `openfga` binary (SEIKIKA_OPENFGA_BIN or PATH); skips otherwise.

use seikika_authz::{Datastore, OpenFga, fga_dsl};
use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const MODEL: &str = "model
  schema 1.1
type user
type group
  relations
    define member: [user, group#member]
type portal
  relations
    define admin: [user]
    define viewer: [user:*]
type service
  relations
    define open_to: [portal]
    define owner: [group#member]
    define portal: [portal]
    define can_view: viewer from open_to or owner or admin from portal
    define can_view_details: owner or admin from portal
";

/// An administrator, a member of the on-call group, an owner of `pay`, and someone else.
const ROOT: &str = "root";
const OLI: &str = "oli";
const PAT: &str = "pat";
const KEN: &str = "ken";

/// Values that only the restricted fields hold.
const TITLE: &str = "Falcon";
const COST: &str = "4711";
const CONTACT: &str = "555-0100";
const PIPELINE: &str = "blue-train";

fn document(readers: &Value) -> Value {
    let sources = json!({"default": ["connector:catalog"]});
    let from = |id: &str, set: &str| json!([{"from": format!("catalog/{id}"), "id": format!("'{id}:' + record.name"), "set": set}]);
    let rule = json!([{"name": "cheap", "level": "good", "check": "entity.cost < 100",
                       "evidence": "'spends ' + string(entity.cost)"}]);
    json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "acme", "title": "Acme", "owner": "group:pay", "seikika": "0.1"},
        "connectors": [{"name": "catalog", "package": "builtin:scim", "runtime": "remote",
                        "records": ["group", "service"]}],
        "kinds": [
            {"name": "Group", "identityFrom": ["connector:catalog"], "sources": sources,
             "fields": {"names": {"type": "list"}},
             "map": from("group", "{'names': record.names}")},
            {"name": "Service", "identityFrom": ["connector:catalog"], "sources": sources,
             "fields": {
                "title": {"type": "string", "facet": "operator"},
                "supplier": {"type": "ref", "to": "Service", "facet": "operator"},
                "contact": {"type": "string", "facet": "contact"},
                "cost": {"type": "number", "facet": "operator"},
                "tier": {"type": "string"},
                "claimed": {"type": "string", "facet": "operator"},
                "codeowners": {"type": "list"},
                "ownership": {"type": "object", "facet": "operator", "authority":
                    {"type": "codeowners", "claim": "claimed", "rules": "codeowners", "path": "app.yaml"}},
                "owner": {"type": "ref", "to": "Group"},
                "open": {"type": "boolean"}},
             "map": from("service", "{'title': record.title, 'cost': record.cost, 'contact': record.contact, 'tier': 'one', 'claimed': 'group:zebra', 'codeowners': [], 'open': record.open, 'owner': 'group:' + record.owner, 'supplier': record.supplier}")}
        ],
        "kindExtensions": [{"kind": "Service", "namespace": "ci",
            "sources": {"default": ["connector:catalog"]},
            "fields": {"pipeline": {"type": "string", "facet": "operator"}, "host": {"type": "string"}},
            "map": from("service", "{'pipeline': record.pipeline, 'host': 'ci.example'}")}],
        "scorecards": [
            {"name": "spend", "kind": "Service", "owner": "group:pay", "levels": ["good"],
             "facets": {"summary": "operator", "details": "operator"}, "rules": rule},
            {"name": "audit", "kind": "Service", "owner": "group:pay", "levels": ["good"],
             "facets": {"summary": "operator", "details": "operator"}, "rules": rule}
        ],
        "campaigns": [{"name": "save", "title": "Save", "owner": "group:pay", "start": "2026-01-01",
            "end": "2027-12-31", "includes": [{"scorecard": "spend", "rules": ["cheap"]}]}],
        "collections": [
            {"name": "blue", "kinds": ["Service"], "where": {"field": "ci.pipeline", "equals": PIPELINE}},
            {"name": "dear", "kinds": ["Service"], "where": {"field": "cost", "equals": 4711}}],
        "authz": {"model": "authz/model.fga", "tuples": [
            {"static": [{"user": "user:root", "relation": "admin", "object": "portal:acme"},
                        {"user": "user:*", "relation": "viewer", "object": "portal:acme"}]},
            {"kind": "Group", "emit": "entity.names.map(m, {'user': m, 'relation': 'member', 'object': entity.id})"},
            {"kind": "Service", "emit": "[{'user': 'portal:acme', 'relation': 'portal', 'object': entity.id}, {'user': entity.owner + '#member', 'relation': 'owner', 'object': entity.id}] + (entity.open ? [{'user': 'portal:acme', 'relation': 'open_to', 'object': entity.id}] : [])"}
        ], "readers": readers}
    })
}

fn grant() -> Value {
    json!([{"groups": ["group:oncall"],
            "fields": {"Service": ["title", "supplier", "contact", "ci.pipeline"]},
            "scorecards": {"spend": ["summary", "details"]}},
           // Another group, which nobody is in at first.
           {"groups": ["group:books"], "fields": {"Service": ["cost"]},
            "scorecards": {"audit": ["summary"]}}])
}

fn record(kind: &str, name: &str, mut data: Value) -> Value {
    data["name"] = json!(name);
    json!({"type": "record", "kind": kind, "externalId": format!("catalog:{kind}/{name}"), "data": data})
}

/// `pay` and `web` are open to everyone who signs in; `vault` only to its owners, nobody here.
fn catalog(oncall: &[&str]) -> Vec<Value> {
    let service = |name: &str, title: &str, owner: &str, open: bool, supplier: &str| {
        record(
            "service",
            name,
            json!({"title": title, "owner": owner, "open": open, "supplier": supplier, "cost": 4711,
                   "contact": CONTACT, "pipeline": PIPELINE}),
        )
    };
    vec![
        record("group", "oncall", json!({"names": oncall})),
        record("group", "pay", json!({"names": ["user:pat"]})),
        record("group", "safe", json!({"names": []})),
        record("group", "books", json!({"names": []})),
        service("pay", TITLE, "pay", true, "service:web"),
        service("web", "Heron", "safe", true, "service:vault"),
        service("vault", "Falcon vault", "safe", false, "service:pay"),
    ]
}

struct Portal(Arc<seikika_api::AppState>);

impl Portal {
    async fn start(readers: &Value) -> Option<Portal> {
        let found = std::process::Command::new(seikika_authz::openfga::binary())
            .arg("version")
            .output();
        if found.is_err() {
            assert!(
                std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
                "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
            );
            eprintln!("skipping: openfga binary not found");
            return None;
        }
        let document = document(readers);
        let (manifest, problems) = seikika_model::validate_manifest(&document, "seikika.yaml");
        // The reserved kind is declared here with the one field this test needs.
        let mut others = problems.iter().filter(|p| p.code != "reserved.redeclared");
        assert!(others.next().is_none(), "{problems:#?}");
        let fga = OpenFga::start(Datastore::Memory, "acme", fga_dsl::to_json(MODEL).unwrap())
            .await
            .unwrap();
        let config = seikika_api::Config {
            capabilities: seikika_serve::server::capabilities(),
            debounce: Duration::from_millis(1),
            ..Default::default()
        };
        let authn = seikika_authz::authn::Authenticator::new(
            seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
            None,
        );
        let state = seikika_api::app_state_with(
            manifest.unwrap(),
            &document,
            Arc::new(SharedMem(Mutex::new(Default::default()))),
            None,
            config,
            authn,
            Some(Arc::new(fga)),
        );
        tokio::spawn(state.clone().run_snapshot_loop());
        let portal = Portal(state);
        portal.write(&catalog(&["user:oli"])).await;
        Some(portal)
    }

    async fn write(&self, records: &[Value]) {
        self.0.store.ingest("catalog", records).await.unwrap();
        self.0.changed.notify_one();
        let version = self.0.store.input_version().await.unwrap();
        self.0
            .wait_for(version, Duration::from_secs(20))
            .await
            .unwrap();
    }

    async fn send(
        &self,
        user: &str,
        request: axum::http::request::Builder,
        body: String,
    ) -> (u16, String) {
        let request = request
            .header("x-seikika-user", user)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(body))
            .unwrap();
        let app = seikika_api::routes::router(self.0.clone());
        let response = app.oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let body = axum::body::to_bytes(response.into_body(), 1 << 24)
            .await
            .unwrap();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    async fn get(&self, user: &str, path: &str) -> (u16, String) {
        let request = axum::http::Request::get(path);
        self.send(user, request, String::new()).await
    }

    async fn json(&self, user: &str, path: &str) -> Value {
        let (status, body) = self.get(user, path).await;
        assert_eq!(status, 200, "{user} {path}: {body}");
        serde_json::from_str(&body).unwrap()
    }

    async fn tool(&self, user: &str, name: &str, arguments: Value) -> String {
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                          "params": {"name": name, "arguments": arguments}});
        let request = axum::http::Request::post("/mcp")
            .header("accept", "application/json, text/event-stream");
        let (status, body) = self.send(user, request, call.to_string()).await;
        assert_eq!(status, 200, "{body}");
        body
    }

    async fn ids(&self, user: &str, query: &str) -> Vec<String> {
        let page = self
            .json(user, &format!("/v1/entities?kind=Service&{query}"))
            .await;
        let items = page["items"].as_array().unwrap().iter();
        items
            .map(|e| e["id"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn filter(expression: &str) -> String {
    let hex = expression.bytes().map(|b| format!("%{b:02X}"));
    format!("filter={}", hex.collect::<String>())
}

/// Every read that names, counts, orders or groups what a portal holds.
fn paths() -> Vec<String> {
    let mut paths: Vec<String> = [
        "/v1/entities",
        "/v1/entities?include=relations",
        "/v1/entities?q=falcon",
        "/v1/entities/service:pay",
        "/v1/entities/service:web",
        "/v1/entities/service:vault",
        "/v1/entities/service:pay/graph",
        "/v1/entities/service:web/graph",
        "/v1/entities/service:pay/explain?rule=spend/cheap",
        "/v1/entities/service:pay/explain?rule=audit/cheap",
        "/v1/entities/service:pay/explain?field=title",
        "/v1/entities/service:pay/explain?field=cost",
        "/v1/scorecards",
        "/v1/scorecards/spend",
        "/v1/scorecards/audit",
        "/v1/campaigns",
        "/v1/campaigns/save",
        "/v1/collections",
        "/v1/collections/blue",
        "/v1/collections/dear",
        "/v1/views/home",
        "/v1/views/report",
        "/v1/views/ops",
        "/v1/views/entity/service:pay",
        "/v1/views/scorecard/spend",
        "/v1/views/campaign/save",
        "/v1/connectors",
        "/v1/actions",
        "/v1/docs",
        "/v1/me",
        "/e/service:pay",
    ]
    .map(str::to_owned)
    .to_vec();
    for expression in [
        "entity.cost > 1.0",
        "entity.contact == '555-0100'",
        "entity.title == 'Falcon'",
        "entity.supplier == 'service:vault'",
        "scores['spend'].level == 'none'",
        "scores['audit'].level == 'none'",
    ] {
        paths.push(format!("/v1/entities?{}", filter(expression)));
    }
    paths
}

/// The parts of an answer that differ between two portals for a reason other than its reader.
fn comparable(body: &str) -> String {
    let named = ", and the groups that the portal names as readers";
    let mut value = match serde_json::from_str::<Value>(&body.replace(named, "")) {
        Ok(value) => value,
        Err(_) => return body.replace(named, ""),
    };
    fn drop(value: &mut Value) {
        match value {
            Value::Object(map) => {
                for key in [
                    "snapshot",
                    "generated",
                    "generatedAt",
                    "asOf",
                    "observed_at",
                    "recompute_ms",
                    "policy",
                ] {
                    map.remove(key);
                }
                map.values_mut().for_each(drop);
            }
            Value::Array(items) => items.iter_mut().for_each(drop),
            _ => {}
        }
    }
    drop(&mut value);
    value.to_string()
}

#[tokio::test]
async fn a_named_group_reads_the_parts_it_is_named_for() {
    let Some(p) = Portal::start(&grant()).await else {
        return;
    };
    let pay = p.json(OLI, "/v1/entities/service:pay").await;
    let fields = &pay["fields"];
    assert_eq!(fields["title"], TITLE);
    assert_eq!(fields["contact"], CONTACT);
    assert_eq!(fields["supplier"], "service:web");
    assert_eq!(
        fields["ci"],
        json!({"pipeline": PIPELINE, "host": "ci.example"})
    );
    assert_eq!(
        fields["cost"]["redacted"], true,
        "it is not named for the cost"
    );
    // Search and filters find what the group may read, and nothing by what it may not.
    assert_eq!(p.ids(OLI, "q=falcon").await, ["service:pay"]);
    assert_eq!(
        p.ids(OLI, &filter("entity.contact == '555-0100'"))
            .await
            .len(),
        2
    );
    assert_eq!(p.ids(OLI, &filter("entity.cost > 1.0")).await.len(), 0);
    // The scorecard: its level, rules, counts and campaign, and not those of the other one.
    let spend = p.json(OLI, "/v1/scorecards/spend").await.to_string();
    assert!(spend.contains("spends 4711"), "{spend}");
    let audit = p.json(OLI, "/v1/scorecards/audit").await.to_string();
    assert!(!audit.contains(COST), "{audit}");
    let cards = p.json(OLI, "/v1/scorecards").await;
    let levels = |name: &str| {
        let cards = cards["scorecards"].as_array().unwrap();
        cards.iter().find(|c| c["name"] == name).unwrap()["by_level"].clone()
    };
    assert_eq!(levels("spend"), json!({"none": 2}));
    assert_eq!(levels("audit"), json!({"hidden": 2}));
    assert_eq!(
        p.json(OLI, "/v1/campaigns").await["campaigns"][0]["inScope"],
        2
    );
    // Collections, the report and the tools for agents.
    let members = |view: &Value| view["members"].clone();
    let report = p.json(OLI, "/v1/views/report").await;
    assert_eq!(
        members(&report["collections"][0]),
        json!(["service:pay", "service:web"])
    );
    assert_eq!(members(&report["collections"][1]), json!([]));
    assert_eq!(report["entities"]["service:pay"]["fields"]["title"], TITLE);
    let brief = p.tool(OLI, "get", json!({"id": "service:pay"})).await;
    assert!(brief.contains(CONTACT) && !brief.contains(COST), "{brief}");
    // An owner still reads the owners' part, though the group is not one of theirs.
    let pay = p.json(PAT, "/v1/entities/service:pay").await;
    assert_eq!(pay["fields"]["contact"], CONTACT);
    assert_eq!(pay["fields"]["title"]["redacted"], true);
    assert_eq!(
        pay["fields"]["title"]["visible_to"],
        "portal admins, and the groups that the portal names as readers"
    );
}

#[tokio::test]
async fn a_named_group_gains_nothing_else_and_nobody_else_gains_anything() {
    let (Some(before), Some(after)) = (
        Portal::start(&json!([])).await,
        Portal::start(&grant()).await,
    ) else {
        return;
    };
    let mut opened = 0;
    for path in paths() {
        for user in [KEN, PAT, ROOT] {
            let (was, is) = (before.get(user, &path).await, after.get(user, &path).await);
            assert_eq!(was.0, is.0, "{user} {path}");
            assert!(user != ROOT || is.0 == 200, "{path}: {}", is.1);
            assert_eq!(comparable(&was.1), comparable(&is.1), "{user} {path}");
        }
        let (was, is) = (before.get(OLI, &path).await, after.get(OLI, &path).await);
        assert_eq!(was.0, is.0, "{path}: {}", is.1);
        opened += usize::from(comparable(&was.1) != comparable(&is.1));
        // What they may not view is named only where a field that was opened holds its id.
        let named = is.1.replace("\"supplier\":\"service:vault\"", "");
        let asked = path.contains("vault");
        assert!(asked || !named.contains("vault"), "{path}: {named}");
        // The other restricted field shows only in the evidence of the opened scorecard.
        let spends = is.1.replace("spends 4711", "");
        assert!(!spends.contains(COST), "{path}: {spends}");
    }
    assert!(opened > 10, "{opened}");
    // Administrators' pages stay theirs.
    assert_eq!(after.get(ROOT, "/v1/views/ops").await.0, 200);
    assert_eq!(after.get(OLI, "/v1/views/ops").await.0, 403);
}

/// Neither an answer nor its cost may depend on an entity that the reader may not view, though they
/// are named for the field that the question reads.
#[tokio::test]
async fn a_hidden_entity_stays_hidden_from_a_named_group() {
    let Some(p) = Portal::start(&grant()).await else {
        return;
    };
    let hidden = p.get(OLI, "/v1/entities/service:vault").await;
    let absent = p.get(OLI, "/v1/entities/service:other").await;
    assert_eq!(hidden.0, 404);
    assert_eq!(hidden.1.replace("vault", "other"), absent.1);
    assert_eq!(p.ids(OLI, "q=vault").await.len(), 0);
    // The graph draws an edge only between entities that both may be seen.
    let graph = p
        .json(OLI, "/v1/entities/service:web/graph")
        .await
        .to_string();
    assert!(
        !graph.contains("vault") && graph.contains("service:pay"),
        "{graph}"
    );
    // Too much work for the hidden entity alone, and none is done.
    let list = vec!["0"; 24].join(",");
    let turns = format!("[{list}].all(a, [{list}].all(b, [{list}].all(c, true)))");
    let probe = format!("entity.title == 'Falcon vault' && {turns}");
    let uri = format!("/v1/entities?q=vault&{}", filter(&probe));
    assert_eq!(p.get(ROOT, &uri).await.0, 422);
    assert_eq!(p.get(OLI, &uri).await.0, 200);
}

/// Why a team is or is not the owner quotes what the team claimed.
#[tokio::test]
async fn ownership_is_explained_to_who_may_read_the_claim() {
    let Some(p) = Portal::start(&grant()).await else {
        return;
    };
    let path = "/v1/entities/service:pay/explain?field=ownership";
    assert_eq!(
        p.json(ROOT, path).await["authority"]["claim"],
        "group:zebra"
    );
    for user in [KEN, PAT, OLI] {
        let (status, body) = p.get(user, path).await;
        assert_eq!(status, 200, "{body}");
        assert!(!body.contains("zebra"), "{user}: {body}");
    }
}

#[tokio::test]
async fn who_leaves_the_group_stops_reading() {
    let Some(p) = Portal::start(&grant()).await else {
        return;
    };
    let title = async |user: &str| {
        p.json(user, "/v1/entities/service:pay").await["fields"]["title"].clone()
    };
    assert_eq!(title(OLI).await, TITLE);
    assert_eq!(title(KEN).await["redacted"], true);
    // Members of a group inside the named one are members of it too.
    p.write(&[
        record("group", "oncall", json!({"names": ["group:books#member"]})),
        record("group", "books", json!({"names": ["user:ken"]})),
    ])
    .await;
    assert_eq!(title(OLI).await["redacted"], true);
    assert_eq!(title(KEN).await, TITLE);
    // Both groups open their own parts to Ken: the level of the audit, and not its details.
    assert_eq!(p.ids(KEN, &filter("entity.cost > 1.0")).await.len(), 2);
    let audit = p
        .json(KEN, "/v1/entities/service:pay/explain?rule=audit/cheap")
        .await;
    assert_eq!(audit["outcome"]["redacted"], true, "{audit}");
    let cards = p.json(KEN, "/v1/scorecards").await["scorecards"].take();
    assert_eq!(cards[1]["by_level"], json!({"none": 2}));
}
