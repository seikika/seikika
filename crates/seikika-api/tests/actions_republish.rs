//! Requests on actions that something overtakes. When the catalog is published again while a
//! preview runs, the request is prepared again on the new snapshot, takes effect once, and still
//! refuses facts that changed. When the server restarts before an approval, the run waits for its
//! connector to register again.
#![cfg(unix)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// In a preview, waits once for `go` after moving `hold` to `held`. A run adds a line to `ran`.
const COMMAND: &str = r#"cd "$1" || exit 1
if [ "$SEIKIKA_PHASE" = preview ]; then
  if mv hold held 2>/dev/null; then while [ ! -e go ]; do sleep 0.02; done; rm -f go held; fi
else echo ran >>ran; fi"#;

struct Portal {
    url: String,
    state: Arc<seikika_api::AppState>,
    dir: PathBuf,
    served: PathBuf,
    client: reqwest::Client,
}

impl Drop for Portal {
    fn drop(&mut self) {
        // Let a preview that still waits end.
        let _ = std::fs::write(self.dir.join("go"), "");
        let _ = std::fs::remove_dir_all(&self.dir);
        let _ = std::fs::remove_dir_all(&self.served);
    }
}

async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{what} did not happen");
}

impl Portal {
    async fn start(approval: Value) -> Self {
        Self::named(
            &seikika_exec::run::new_id("republish").replace('_', "-"),
            approval,
        )
        .await
    }

    async fn named(name: &str, approval: Value) -> Self {
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let mut action = json!({"name": "touch", "kind": "Thing", "description": "Add a line.",
            "inputs": {"type": "object"}, "unverified": true,
            "preconditions": ["entity.team != 'closed'"],
            "executor": {"type": "command", "preview": true,
                "run": ["sh", "-c", COMMAND, "sh", dir.to_str().unwrap()]}});
        let remote = json!({"name": "remote", "kind": "Thing", "description": "Ask things.",
            "inputs": {"type": "object"}, "unverified": true, "approval": "['user:bob']",
            "executor": {"type": "connector", "connector": "things", "identity": "service"}});
        let checked = json!({"name": "checked", "kind": "Thing", "description": "File a record.",
            "inputs": {"type": "object"},
            "executor": {"type": "command", "run": ["echo", "{\"number\": \"R1\"}"]},
            "expect": {"postcondition": "has(outputs.number) && entity.team == 'filed'",
                "within": "5m"}});
        let mut direct = remote.clone();
        direct["name"] = json!("direct");
        direct.as_object_mut().unwrap().remove("approval");
        if !approval.is_null() {
            action["approval"] = approval;
        }
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": name, "title": "Republish", "owner": "group:maintainers", "seikika": "0.1"},
            "connectors": [{"name": "things", "package": "builtin:git-files", "runtime": "remote",
                "records": ["thing"]}],
            "kinds": [{"name": "Thing", "identityFrom": ["connector:things"],
                "fields": {"team": {"type": "string"}},
                "sources": {"default": ["connector:things"]},
                "map": [{"from": "things/thing", "id": "'thing:' + record.name",
                    "set": "{'team': record.team}"}]}],
            "actions": [action, remote, direct, checked],
        });
        let (manifest, errors) = seikika_model::validate_manifest(&document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let store = seikika_store::SharedMem(Mutex::new(seikika_store::MemStore::new()));
        let config = seikika_api::Config {
            debounce: Duration::from_millis(10),
            ..Default::default()
        };
        let mode = seikika_authz::authn::Mode::parse(&config.auth_mode).unwrap();
        let authn = seikika_authz::authn::Authenticator::new(
            seikika_authz::authn::AuthConfig::from_env(mode),
            None,
        );
        let state = seikika_api::app_state_with(
            manifest.unwrap(),
            &document,
            Arc::new(store),
            None,
            config,
            authn,
            None,
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(seikika_api::serve(state.clone(), listener));
        let portal = Self {
            url,
            state,
            dir,
            served: seikika_api::actions::served_dir(name),
            client: reqwest::Client::new(),
        };
        portal.report("x", "a").await;
        portal
    }

    /// Report one thing and wait for the snapshot that has it.
    async fn report(&self, name: &str, team: &str) {
        let record = json!({"type": "record", "kind": "thing", "externalId": name,
            "data": {"name": name, "team": team}});
        let version = self.state.store.ingest("things", &[record]).await.unwrap();
        self.state.changed.notify_one();
        let published = self.state.wait_for(version, Duration::from_secs(20)).await;
        assert!(published.is_some(), "version {version} was not published");
    }

    async fn post(&self, user: &str, path: &str, body: Value) -> (u16, Value) {
        let request = self.client.post(format!("{}{path}", self.url));
        let request = request.header("x-seikika-user", user).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json().await.unwrap())
    }

    /// Send a request, and report `(name, team)` while its preview runs.
    async fn overtaken(
        &self,
        (user, path, body): (&str, &str, Value),
        (name, team): (&str, &str),
    ) -> (u16, Value) {
        let file = |f: &str| -> PathBuf { Path::new(&self.dir).join(f) };
        std::fs::write(file("hold"), "").unwrap();
        let publish = async {
            until("the preview", || file("held").exists()).await;
            self.report(name, team).await;
            std::fs::write(file("go"), "").unwrap();
        };
        tokio::join!(self.post(user, path, body), publish).0
    }

    async fn token(&self) -> Value {
        let body = json!({"entity": "thing:x"});
        let (code, preview) = self.post("ann", "/v1/actions/touch/previews", body).await;
        assert_eq!(code, 200, "{preview}");
        preview["confirm_token"].clone()
    }

    async fn things_say(&self, messages: Value) {
        let request = self.client.post(format!("{}/v1/ingest", self.url));
        let request = request
            .header("x-seikika-connector", "things")
            .json(&messages);
        let response = request.send().await.unwrap();
        assert!(
            response.status().is_success(),
            "{:?}",
            response.text().await
        );
    }

    /// Register `things` and answer its commands until `run` commands have been answered.
    async fn play_things(&self, mut run: usize) {
        self.things_say(
            json!([{"type": "register", "protocol": "v1", "connector": "things",
            "version": "1", "instance": "t-1",
            "capabilities": {"actions": {"remote": {"preview": true},
                "direct": {"preview": true}}}}]),
        )
        .await;
        loop {
            let url = format!("{}/v1/connectors/things/commands?wait=1", self.url);
            let request = self.client.get(url).header("x-seikika-connector", "things");
            let answer: Value = request.send().await.unwrap().json().await.unwrap();
            for command in answer["commands"].as_array().unwrap() {
                let id = &command["command_id"];
                self.things_say(json!([{"type": "complete", "command_id": id,
                    "status": "succeeded",
                    "effects": [{"resource": "thing", "operation": "update"}]}]))
                    .await;
                if command["command"] == "run" {
                    run -= 1;
                }
            }
            if run == 0 {
                return;
            }
        }
    }

    fn effects(&self) -> usize {
        std::fs::read_to_string(self.dir.join("ran")).map_or(0, |s| s.lines().count())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_overtaken_by_a_publication_are_prepared_again_and_take_effect_once() {
    let p = Portal::start(json!("['user:bob']")).await;
    let body = json!({"entity": "thing:x"});
    let preview = ("ann", "/v1/actions/touch/previews", body);
    let (code, doc) = p.overtaken(preview, ("y", "a")).await;
    assert_eq!(code, 200, "{doc}");

    let body = json!({"entity": "thing:x", "confirm_token": doc["confirm_token"]});
    let run = ("ann", "/v1/actions/touch/runs", body.clone());
    let (code, run) = p.overtaken(run, ("y", "b")).await;
    assert_eq!(code, 202, "{run}");
    assert_eq!(run["state"], "awaiting_approval");
    let (code, again) = p.post("ann", "/v1/actions/touch/runs", body).await;
    assert_eq!(code, 409, "the token is spent: {again}");
    assert_eq!(p.effects(), 0);

    let path = format!("/v1/runs/{}/approvals", run["id"].as_str().unwrap());
    let (code, approved) = p.overtaken(("bob", &path, json!({})), ("y", "c")).await;
    assert_eq!(code, 200, "{approved}");
    assert_eq!(approved["approval"]["approved_by"], json!(["user:bob"]));
    until("the effect", || p.effects() > 0).await;
    let (code, _) = p.post("bob", &path, json!({})).await;
    assert_ne!(code, 200, "a run is approved once");
    assert_eq!(p.effects(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_publication_that_changes_the_previewed_facts_still_refuses_the_run() {
    let p = Portal::start(Value::Null).await;
    let body = json!({"entity": "thing:x", "confirm_token": p.token().await});
    let run = ("ann", "/v1/actions/touch/runs", body);
    let (code, refused) = p.overtaken(run, ("x", "b")).await;
    assert_eq!(code, 409, "{refused}");
    assert_eq!(refused["code"], "preview-stale");
    assert_eq!(p.effects(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_approval_after_a_restart_waits_for_the_connector_to_register() {
    let first = Portal::start(Value::Null).await;
    let entity = json!({"entity": "thing:x"});
    let request = async {
        let path = "/v1/actions/remote/previews";
        until("the registration", || {
            first.state.hub.registration("things").is_some()
        })
        .await;
        let (_, preview) = first.post("ann", path, entity.clone()).await;
        assert_eq!(preview["effects"].as_array().unwrap().len(), 1, "{preview}");
        let body = json!({"entity": "thing:x", "confirm_token": preview["confirm_token"]});
        first.post("ann", "/v1/actions/remote/runs", body).await
    };
    let (code, run) = tokio::select! {
        answer = request => answer,
        () = first.play_things(usize::MAX) => unreachable!(),
    };
    assert_eq!(code, 202, "{run}");

    // Another server on the same run store, as after a restart: `things` is not back yet.
    let name = first.state.manifest.portal.name.clone();
    let next = Portal::named(&name, Value::Null).await;
    let path = format!("/v1/runs/{}/approvals", run["id"].as_str().unwrap());
    let (code, early) = next.post("bob", &path, json!({})).await;
    assert_eq!(
        (code, &early["code"]),
        (503, &json!("connector-unavailable"))
    );

    let approve = async {
        until("the registration", || {
            next.state.hub.registration("things").is_some()
        })
        .await;
        next.post("bob", &path, json!({})).await
    };
    let ((code, approved), ()) = tokio::join!(approve, next.play_things(1));
    assert_eq!(code, 200, "{approved}");
    assert_ne!(approved["state"], "failed", "{approved}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_waits_for_its_connector_and_for_a_preview_that_asked_it() {
    let p = Portal::start(Value::Null).await;
    let entity = json!({"entity": "thing:x"});
    let (previews, runs) = ("/v1/actions/direct/previews", "/v1/actions/direct/runs");
    // As after a takeover: the connector is not back yet, so the preview lists no effects.
    let (code, blind) = p.post("ann", previews, entity.clone()).await;
    assert_eq!((code, &blind["effects"]), (200, &json!([])), "{blind}");
    let body = json!({"entity": "thing:x", "confirm_token": blind["confirm_token"]});
    let (code, early) = p.post("ann", runs, body.clone()).await;
    assert_eq!(
        (code, &early["code"]),
        (503, &json!("connector-unavailable"))
    );

    let request = async {
        until("the registration", || {
            p.state.hub.registration("things").is_some()
        })
        .await;
        // What was confirmed without its effects is not confirmed.
        let (code, stale) = p.post("ann", runs, body).await;
        assert_eq!((code, &stale["code"]), (409, &json!("preview-stale")));
        let (_, preview) = p.post("ann", previews, entity.clone()).await;
        let body = json!({"entity": "thing:x", "confirm_token": preview["confirm_token"]});
        p.post("ann", runs, body).await
    };
    let (code, run) = tokio::select! {
        answer = request => answer,
        () = p.play_things(usize::MAX) => unreachable!(),
    };
    assert_eq!(code, 202, "{run}");
    let listed = p.client.get(format!("{}/v1/runs", p.url));
    let listed = listed.header("x-seikika-user", "ann").send().await.unwrap();
    let listed: Value = listed.json().await.unwrap();
    assert_eq!(listed["runs"].as_array().unwrap().len(), 1, "{listed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_stops_while_it_checks_a_run_leaves_the_check_to_the_next() {
    let first = Portal::start(Value::Null).await;
    let entity = json!({"entity": "thing:x"});
    let (_, preview) = first
        .post("ann", "/v1/actions/checked/previews", entity)
        .await;
    let body = json!({"entity": "thing:x", "confirm_token": preview["confirm_token"]});
    let (code, run) = first.post("ann", "/v1/actions/checked/runs", body).await;
    assert_eq!(code, 202, "{run}");
    let id = run["id"].as_str().unwrap();
    let read = async |p: &Portal| -> Value {
        let request = p.client.get(format!("{}/v1/runs/{id}", p.url));
        let answer = request.header("x-seikika-user", "ann").send().await;
        answer.unwrap().json().await.unwrap()
    };
    let mut seen = run.clone();
    for _ in 0..500 {
        if seen["state"] == "verifying" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        seen = read(&first).await;
    }
    assert_eq!(seen["state"], "verifying", "{seen}");
    assert_eq!(seen["outputs"]["number"], "R1", "known while it is checked");

    let grace = Duration::from_secs(20);
    let asked = std::time::Instant::now();
    seikika_api::control::drain(&first.state, grace).await;
    assert!(asked.elapsed() < grace / 2, "the check does not hold it up");

    let name = first.state.manifest.portal.name.clone();
    let next = Portal::named(&name, Value::Null).await;
    next.report("x", "filed").await;
    let path = format!("/v1/runs/{id}/verify");
    let (code, done) = next.post("ann", &path, json!({})).await;
    assert_eq!((code, &done["state"]), (200, &json!("succeeded")), "{done}");
    assert_eq!(done["outputs"]["number"], "R1");
}

/// Nobody saw what the run would do, so nobody can have approved it.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_requested_without_its_connector_is_not_approved_without_it() {
    let p = Portal::start(Value::Null).await;
    let body = json!({"entity": "thing:x"});
    let (code, preview) = p.post("ann", "/v1/actions/remote/previews", body).await;
    assert_eq!(code, 200, "{preview}");
    let body = json!({"entity": "thing:x", "confirm_token": preview["confirm_token"]});
    let (code, run) = p.post("ann", "/v1/actions/remote/runs", body).await;
    assert_eq!((code, &run["state"]), (202, &json!("awaiting_approval")));
    let path = format!("/v1/runs/{}/approvals", run["id"].as_str().unwrap());
    let (code, refused) = p.post("bob", &path, json!({})).await;
    assert_eq!(code, 503, "{refused}");
    assert_eq!(refused["code"], "connector-unavailable");
    // With the connector back, its effects are not those of the request.
    let approve = async {
        until("the registration", || {
            p.state.hub.registration("things").is_some()
        })
        .await;
        p.post("bob", &path, json!({})).await
    };
    let (_, stale) = tokio::select! {
        answer = approve => answer,
        () = p.play_things(usize::MAX) => unreachable!(),
    };
    assert_eq!(stale["state"], "failed", "{stale}");
}

/// Without an authorization model nobody is known to be in a group, so nobody can approve for one.
#[tokio::test(flavor = "multi_thread")]
async fn a_group_approves_nothing_where_no_model_says_who_is_in_it() {
    let p = Portal::start(json!("['group:owners']")).await;
    let body = json!({"entity": "thing:x", "confirm_token": p.token().await});
    let (code, run) = p.post("ann", "/v1/actions/touch/runs", body).await;
    assert_eq!((code, &run["state"]), (202, &json!("awaiting_approval")));
    let path = format!("/v1/runs/{}/approvals", run["id"].as_str().unwrap());
    let (code, refused) = p.post("bob", &path, json!({})).await;
    assert_eq!((code, &refused["code"]), (403, &json!("not-an-approver")));
    assert_eq!(p.effects(), 0);
}

/// Approvers saw a run that could start. One that no longer can must not.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_became_blocked_does_not_start_when_it_is_approved() {
    let p = Portal::start(json!("['user:bob']")).await;
    let body = json!({"entity": "thing:x", "confirm_token": p.token().await});
    let (code, run) = p.post("ann", "/v1/actions/touch/runs", body).await;
    assert_eq!((code, &run["state"]), (202, &json!("awaiting_approval")));
    p.report("x", "closed").await;
    let path = format!("/v1/runs/{}/approvals", run["id"].as_str().unwrap());
    let (_, blocked) = p.post("bob", &path, json!({})).await;
    assert_eq!(blocked["state"], "failed", "{blocked}");
    let why = blocked["error"].as_str().unwrap_or_default();
    assert!(why.contains("blocked after approval"), "{blocked}");
    assert_eq!(p.effects(), 0);
}

/// An instance that is told to stop refuses new work, and the same request works on another.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_instance_starts_no_run() {
    let p = Portal::start(json!("['user:bob']")).await;
    let body = json!({"entity": "thing:x", "confirm_token": p.token().await});
    let (code, run) = p.post("ann", "/v1/actions/touch/runs", body).await;
    assert_eq!(code, 202, "{run}");
    let body = json!({"entity": "thing:x", "confirm_token": p.token().await});
    seikika_api::control::drain(&p.state, Duration::ZERO).await;
    let path = format!("/v1/runs/{}/approvals", run["id"].as_str().unwrap());
    for (user, path, body) in [
        ("ann", "/v1/actions/touch/runs", body),
        ("bob", path.as_str(), json!({})),
    ] {
        let (code, refused) = p.post(user, path, body).await;
        assert_eq!((code, &refused["code"]), (503, &json!("stopping")));
    }
    assert_eq!(p.effects(), 0);
}
