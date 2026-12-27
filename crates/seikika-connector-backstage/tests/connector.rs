//! The connector binary over stdio against a stand-in Backstage catalog (`common/mock.rs`, seeded
//! from a real catalog-backend 4.0.6): a paged resync, scoped refresh, every failure a deployment
//! has in practice, and the conformance kit. No failure may close a snapshot, and no line may carry
//! the token.

mod common;

use common::mock::{self, Catalog, TOKEN};
use serde_json::{Value, json};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

const BIN: &str = env!("CARGO_BIN_EXE_seikika-connector-backstage");

struct Conn {
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    seen: Vec<String>,
    next: u32,
}

impl Conn {
    async fn start(config: Value) -> (Self, Value) {
        let mut child = Command::new(BIN)
            .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
            .env("SEIKIKA_CONNECTOR_PROTOCOL", "v1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut c = Conn {
            _child: child,
            stdin,
            lines,
            seen: vec![],
            next: 0,
        };
        let register = c.read().await.expect("register");
        c.send(
            json!({"type": "welcome", "protocol": "v1", "seikika": "test",
                      "features": ["progress", "retry"]}),
        )
        .await;
        (c, register)
    }

    async fn read(&mut self) -> Option<Value> {
        let line = tokio::time::timeout(Duration::from_secs(30), self.lines.next_line())
            .await
            .ok()?
            .ok()??;
        self.seen.push(line.clone());
        Some(serde_json::from_str(&line).expect("a JSON line"))
    }

    async fn send(&mut self, m: Value) {
        self.stdin
            .write_all(format!("{m}\n").as_bytes())
            .await
            .unwrap();
    }

    /// Send a command and collect every message for it, through its `complete`.
    async fn command(&mut self, mut command: Value) -> (Vec<Value>, Value) {
        self.next += 1;
        let id = format!("cmd_{}", self.next);
        command["type"] = json!("command");
        command["command_id"] = json!(id);
        self.send(command).await;
        let mut messages = vec![];
        loop {
            let m = self.read().await.expect("a message before complete");
            if m["command_id"] != id {
                continue;
            }
            if m["type"] == "complete" {
                assert!(
                    self.seen.iter().all(|l| !l.contains(TOKEN)),
                    "a line carried the token"
                );
                return (messages, m);
            }
            messages.push(m);
        }
    }

    /// A resync of every record kind the connector offers by default.
    async fn resync(&mut self) -> (Vec<Value>, Value) {
        self.resync_kinds(&ALL).await
    }

    async fn resync_kinds(&mut self, kinds: &[&str]) -> (Vec<Value>, Value) {
        self.command(json!({"command": "resync", "kinds": kinds}))
            .await
    }

    async fn refresh(&mut self, kind: &str, ids: &[&str]) -> (Vec<Value>, Value) {
        self.command(json!({"command": "refresh", "kind": kind, "external_ids": ids}))
            .await
    }
}

/// The record kinds offered by default, as the connector registers them.
const ALL: [&str; 7] = [
    "backstage-api",
    "backstage-component",
    "backstage-domain",
    "backstage-group",
    "backstage-resource",
    "backstage-system",
    "backstage-user",
];

fn config(url: &str) -> Value {
    json!({"deployment": "acme", "url": url, "token": TOKEN, "uiUrl": "https://backstage.acme.example"})
}

fn of_type<'a>(messages: &'a [Value], t: &str) -> Vec<&'a Value> {
    messages.iter().filter(|m| m["type"] == t).collect()
}

fn ids(messages: &[Value]) -> Vec<String> {
    let mut ids: Vec<String> = of_type(messages, "record")
        .iter()
        .map(|m| m["externalId"].as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    ids
}

#[tokio::test]
async fn registers_a_record_kind_per_backstage_kind() {
    let (_, url) = mock::serve(Catalog::seeded()).await;
    let (_c, register) = Conn::start(config(&url)).await;
    assert_eq!(register["type"], "register");
    let refresh: serde_json::Map<String, Value> = ALL
        .iter()
        .map(|k| (k.to_string(), json!(["external_ids"])))
        .collect();
    assert_eq!(
        register["capabilities"],
        json!({"refresh": refresh, "resync": ALL})
    );
}

#[tokio::test]
async fn a_resync_pages_through_the_catalog_and_then_closes_the_snapshot() {
    let (state, url) = mock::serve(Catalog::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "succeeded", "{complete}");
    // Ten entities, not the Location the file was registered through.
    assert_eq!(
        ids(&messages),
        [
            "acme:api:default/identity",
            "acme:component:default/design-system",
            "acme:component:default/identity-service",
            "acme:component:default/payments",
            "acme:group:default/identity",
            "acme:group:default/payments",
            "acme:group:default/platform",
            "acme:system:default/commerce",
            "acme:user:default/ada",
            "acme:user:default/jun",
        ]
    );
    let markers: Vec<&str> = of_type(&messages, "snapshot_complete")
        .iter()
        .map(|m| m["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        markers, ALL,
        "every kind asked for, even one with no entities"
    );
    let payments_kind = of_type(&messages, "record")
        .into_iter()
        .find(|m| m["externalId"] == "acme:api:default/identity")
        .unwrap()["kind"]
        .clone();
    assert_eq!(payments_kind, "backstage-api");
    // The marker comes after every record.
    let last_record = messages
        .iter()
        .rposition(|m| m["type"] == "record")
        .unwrap();
    let marker = messages
        .iter()
        .position(|m| m["type"] == "snapshot_complete")
        .unwrap();
    assert!(marker > last_record);

    let calls = state.lock().unwrap().calls.clone();
    assert!(calls.len() >= 4, "paged: {calls:?}");
    assert!(
        calls[0].contains("filter=kind%3Dcomponent") || calls[0].contains("filter=kind=component")
    );
    assert!(
        calls[1..]
            .iter()
            .all(|c| c.contains("cursor=") && !c.contains("filter="))
    );

    let payments = of_type(&messages, "record")
        .into_iter()
        .find(|m| m["externalId"] == "acme:component:default/payments")
        .unwrap()["data"]
        .clone();
    assert_eq!(payments["deployment"], "acme");
    assert_eq!(payments["ref"], "component:default/payments");
    assert_eq!(
        payments["metadata"]["annotations"]["github.com/project-slug"],
        "acme/payments"
    );
    assert_eq!(
        payments["link"],
        "https://backstage.acme.example/catalog/default/component/payments"
    );
    assert!(
        payments["relations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["type"] == "ownedBy"
                && r["target"]
                    == json!({"kind": "group", "namespace": "default", "name": "payments",
                              "slug": "acme/payments"}))
    );
    assert_eq!(payments["slug"], "acme/payments");
}

#[tokio::test]
async fn people_are_joined_by_email_even_when_users_are_not_read() {
    let (_, url) = mock::serve(Catalog::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync_kinds(&["backstage-group"]).await;
    assert_eq!(complete["status"], "succeeded");
    assert!(
        ids(&messages)
            .iter()
            .all(|id| id.starts_with("acme:group:"))
    );
    let platform = of_type(&messages, "record")
        .into_iter()
        .find(|m| m["externalId"] == "acme:group:default/platform")
        .unwrap()["data"]
        .clone();
    let member = platform["relations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["type"] == "hasMember")
        .unwrap()
        .clone();
    assert_eq!(member["target"]["login"], "ada@acme.example");
}

#[tokio::test]
async fn a_refresh_gives_the_logins_a_resync_gives() {
    let (state, url) = mock::serve(Catalog::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (resynced, _) = c.resync().await;
    let from_resync = of_type(&resynced, "record")
        .into_iter()
        .find(|m| m["externalId"] == "acme:group:default/payments")
        .unwrap()["data"]
        .clone();
    let (messages, complete) = c
        .refresh("backstage-group", &["acme:group:default/payments"])
        .await;
    assert_eq!(complete["status"], "succeeded", "{complete}");
    let refreshed = of_type(&messages, "record")[0]["data"].clone();
    assert_eq!(refreshed, from_resync);
    assert!(
        state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|c| c == "/entities/by-name/user/default/jun"),
        "the member was looked up"
    );
}

#[tokio::test]
async fn an_api_that_backstage_lacks_is_named_by_its_consumer() {
    let mut catalog = Catalog::seeded();
    let id = "acme:component:default/payments";
    let payments = catalog
        .entities
        .iter_mut()
        .find(|e| e["kind"] == "Component" && e["metadata"]["name"] == "payments")
        .unwrap();
    payments["relations"] = json!([
        {"type": "consumesApi", "targetRef": "api:default/identity"},
        {"type": "consumesApi", "targetRef": "api:default/vault"},
        {"type": "dependsOn", "targetRef": "resource:default/gone"},
    ]);
    let (state, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let missing = json!({"consumesApi": ["api:default/vault"]});
    // The API is there or not whether the read asks for components, for all kinds or for one id.
    for messages in [
        c.resync().await.0,
        c.resync_kinds(&["backstage-component"]).await.0,
        c.refresh("backstage-component", &[id]).await.0,
    ] {
        let records = of_type(&messages, "record");
        let of = |id: &str| records.iter().find(|m| m["externalId"] == id).unwrap();
        assert_eq!(of(id)["data"]["extra"]["missing"], missing);
    }
    // Behind a proxy that lets only reads through, the catalog is read without those names.
    state.lock().unwrap().only_get = true;
    let (_, complete) = c.resync().await;
    assert_eq!(complete["status"], "succeeded");
    assert!(
        c.seen
            .iter()
            .any(|line| line.contains("by-refs is refused"))
    );
    let (messages, _) = c.refresh("backstage-component", &[id]).await;
    assert_eq!(of_type(&messages, "record").len(), 1);
}

#[tokio::test]
async fn only_the_kinds_asked_for_are_read() {
    let (state, url) = mock::serve(Catalog::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync_kinds(&["backstage-user", "backstage-group"]).await;
    assert_eq!(complete["status"], "succeeded");
    assert!(
        ids(&messages)
            .iter()
            .all(|i| i.starts_with("acme:user:") || i.starts_with("acme:group:"))
    );
    assert_eq!(ids(&messages).len(), 5);
    assert_eq!(of_type(&messages, "snapshot_complete").len(), 2);
    assert!(!state.lock().unwrap().calls[0].contains("component"));
}

#[tokio::test]
async fn config_kinds_offer_more_kinds_and_others_are_refused() {
    let (_, url) = mock::serve(Catalog::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync_kinds(&["backstage-location"]).await;
    assert_eq!(complete["status"], "failed", "{complete}");
    assert!(of_type(&messages, "record").is_empty());
    assert!(of_type(&messages, "snapshot_complete").is_empty());
    assert!(
        complete
            .to_string()
            .contains("backstage-location is not offered"),
        "{complete}"
    );

    let mut cfg = config(&url);
    cfg["kinds"] = json!(["Location", "Component"]);
    let (mut c, register) = Conn::start(cfg).await;
    assert_eq!(
        register["capabilities"]["resync"],
        json!(["backstage-component", "backstage-location"])
    );
    let (messages, complete) = c.resync_kinds(&["backstage-location"]).await;
    assert_eq!(complete["status"], "succeeded", "{complete}");
    assert_eq!(ids(&messages).len(), 1);
    assert!(ids(&messages)[0].starts_with("acme:location:default/generated-"));
}

#[tokio::test]
async fn a_refresh_reads_one_entity_and_says_what_it_did_not_find() {
    let (_, url) = mock::serve(Catalog::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c
        .refresh(
            "backstage-component",
            &[
                "acme:component:default/payments",
                "acme:component:default/gone",
                "globex:component:default/payments", // another deployment's
                "acme:api:default/identity",         // another record kind's
                "not an id",
            ],
        )
        .await;
    assert_eq!(complete["status"], "succeeded", "{complete}");
    assert_eq!(ids(&messages), ["acme:component:default/payments"]);
    let missing: Vec<&str> = of_type(&messages, "not_found")
        .iter()
        .map(|m| m["externalId"].as_str().unwrap())
        .collect();
    assert_eq!(missing.len(), 4, "{missing:?}");
    assert!(of_type(&messages, "snapshot_complete").is_empty());
}

#[tokio::test]
async fn a_404_that_is_not_backstages_is_an_error_not_a_deletion() {
    let mut catalog = Catalog::seeded();
    catalog.foreign_404 = true;
    let (_, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c
        .refresh("backstage-component", &["acme:component:default/payments"])
        .await;
    assert!(of_type(&messages, "not_found").is_empty());
    assert!(of_type(&messages, "record").is_empty());
    let errors = complete["errors"].as_array().cloned().unwrap_or_default();
    assert!(
        errors
            .iter()
            .any(|e| e["message"].as_str().unwrap().contains("HTTP 404")),
        "{complete}"
    );
}

#[tokio::test]
async fn a_page_that_fails_sends_no_records_and_closes_nothing() {
    let mut catalog = Catalog::seeded();
    catalog.fail_page = Some(2);
    let (_, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert!(of_type(&messages, "record").is_empty());
    assert!(of_type(&messages, "snapshot_complete").is_empty());
    let said = complete["errors"][0]["message"].as_str().unwrap();
    assert!(
        said.contains("Backstage acme") && said.contains("HTTP 500"),
        "{said}"
    );
}

#[tokio::test]
async fn an_html_page_is_not_an_empty_catalog() {
    let mut catalog = Catalog::seeded();
    catalog.html = true;
    let (_, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert!(of_type(&messages, "snapshot_complete").is_empty());
    assert!(
        complete["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("/api/catalog")
    );
}

#[tokio::test]
async fn a_token_denied_the_catalog_closes_nothing_unless_empty_is_allowed() {
    // 4.0.6 answers a token without catalog.entity.read with an empty list, not a 403.
    let mut catalog = Catalog::seeded();
    catalog.denied = true;
    let (_, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert!(of_type(&messages, "snapshot_complete").is_empty());
    let said = complete["errors"][0]["message"].as_str().unwrap();
    assert!(said.contains("catalog.entity.read"), "{said}");

    let mut cfg = config(&url);
    cfg["allowEmpty"] = json!(true);
    let (mut c, _) = Conn::start(cfg).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "succeeded", "{complete}");
    assert_eq!(of_type(&messages, "snapshot_complete").len(), ALL.len());
    assert!(of_type(&messages, "record").is_empty());
}

#[tokio::test]
async fn a_refresh_by_a_denied_token_is_an_error_not_a_deletion() {
    let id = "acme:component:default/payments";
    let mut catalog = Catalog::seeded();
    catalog.denied = true;
    let (state, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.refresh("backstage-component", &[id, id]).await;
    assert!(of_type(&messages, "not_found").is_empty(), "{messages:?}");
    let errors = complete["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 2, "{complete}");
    assert!(
        errors[0]["message"]
            .as_str()
            .unwrap()
            .contains("catalog.entity.read")
    );
    // One listing tells a denied token from a deleted entity, however many ids miss.
    let probes = state
        .lock()
        .unwrap()
        .calls
        .iter()
        .filter(|c| c.starts_with("/entities/by-query"))
        .count();
    assert_eq!(probes, 1);

    let mut cfg = config(&url);
    cfg["allowEmpty"] = json!(true);
    let (mut c, _) = Conn::start(cfg).await;
    let (messages, _) = c.refresh("backstage-component", &[id]).await;
    assert_eq!(of_type(&messages, "not_found").len(), 1, "{messages:?}");
}

#[tokio::test]
async fn an_empty_page_with_a_cursor_is_not_the_end() {
    let mut catalog = Catalog::seeded();
    catalog.empty_page_with_cursor = true;
    let (_, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert!(of_type(&messages, "snapshot_complete").is_empty());
    let said = complete["errors"][0]["message"].as_str().unwrap();
    assert!(
        said.contains("page 2 is empty but has a next cursor"),
        "{said}"
    );
}

#[tokio::test]
async fn a_token_read_from_a_file_loses_its_newline() {
    let (_, url) = mock::serve(Catalog::seeded()).await;
    let mut cfg = config(&url);
    cfg["token"] = json!(format!("{TOKEN}\n"));
    let (mut c, _) = Conn::start(cfg).await;
    let (_, complete) = c.resync().await;
    assert_eq!(complete["status"], "succeeded", "{complete}");
}

#[tokio::test]
async fn a_refused_token_is_named_without_being_shown() {
    let (_, url) = mock::serve(Catalog::seeded()).await;
    let mut cfg = config(&url);
    cfg["token"] = json!("backstage-wrong-token-0000");
    let (mut c, _) = Conn::start(cfg).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert!(of_type(&messages, "snapshot_complete").is_empty());
    let said = complete["errors"][0]["message"].as_str().unwrap();
    assert!(
        said.contains("HTTP 401")
            && said.contains("AuthenticationError")
            && said.contains("check the token"),
        "{said}"
    );
    assert!(
        c.seen
            .iter()
            .all(|l| !l.contains("backstage-wrong-token-0000"))
    );
    // The body the stand-in sent has the shape a real catalog sent.
    assert_eq!(
        mock::recorded_errors()["unauthorized"]["error"]["name"],
        "AuthenticationError"
    );
}

#[tokio::test]
async fn rate_limits_pass_backstages_retry_after_on() {
    let mut catalog = Catalog::seeded();
    catalog.rate_limited = true;
    let (_, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (_, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert_eq!(complete["errors"][0]["retry_after"], 7, "{complete}");
    assert_eq!(complete["errors"][0]["retryable"], true);
}

#[tokio::test]
async fn a_cursor_that_repeats_is_an_error() {
    let mut catalog = Catalog::seeded();
    catalog.loop_cursor = true;
    let (_, url) = mock::serve(catalog).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let (messages, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert!(of_type(&messages, "snapshot_complete").is_empty());
    assert!(
        complete["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("same cursor")
    );
}

#[tokio::test]
async fn an_unreachable_backstage_is_a_failure_that_names_the_deployment() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let (mut c, _) = Conn::start(config(&url)).await;
    let (_, complete) = c.resync().await;
    assert_eq!(complete["status"], "failed");
    assert_eq!(
        complete["errors"][0]["message"],
        "Backstage acme entity list: could not connect"
    );
}

#[tokio::test]
async fn bad_config_exits_before_registering_and_never_echoes_the_token() {
    for (cfg, expect) in [
        (json!({"url": "http://x"}), "missing field `deployment`"),
        (
            json!({"deployment": "Acme", "url": "http://x"}),
            "deployment must be",
        ),
        (
            json!({"deployment": "acme", "url": "http://u:p@x"}),
            "put credentials in token",
        ),
        (
            json!({"deployment": "acme", "url": "ftp://x"}),
            "http or https",
        ),
        (
            json!({"deployment": "acme", "url": "http://x", "kinds": []}),
            "at least one kind",
        ),
        (
            json!({"deployment": "acme", "url": "http://x", "kinds": ["a=b"]}),
            "not a Backstage kind",
        ),
        (
            json!({"deployment": "acme", "url": "http://x", "extra": 1}),
            "unknown field `extra`",
        ),
        (
            json!({"deployment": "acme", "url": "http://x", "token": 5150123}),
            "at line 1 column",
        ),
        (
            json!({"deployment": "acme", "url": "http://x", "token": "5150123\u{7}x"}),
            "token has characters",
        ),
    ] {
        let out = std::process::Command::new(BIN)
            .env("SEIKIKA_CONNECTOR_CONFIG", cfg.to_string())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{cfg}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(expect), "{cfg}: {err}");
        assert!(!err.contains("5150123"));
        assert!(out.stdout.is_empty());
    }
}

#[tokio::test]
async fn passes_the_conformance_kit() {
    let (_, url) = mock::serve(Catalog::seeded()).await;
    let envs = [(
        "SEIKIKA_CONNECTOR_CONFIG".to_owned(),
        config(&url).to_string(),
    )];
    let results = seikika_connect::conformance::run(BIN, &[], &envs, &ALL.map(String::from)).await;
    let failed: Vec<_> = results.iter().filter(|r| !r.passed).collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert!(!results.is_empty());
}
