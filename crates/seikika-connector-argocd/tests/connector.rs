//! The connector binary over stdio against a stand-in Argo CD (`common/mock.rs`): reads, the
//! `sync` action from preview to a tracked, verified end, cancel, failures, and the conformance kit.

mod common;

use common::mock::{self, Argo, Shared, TOKEN};
use serde_json::{Value, json};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

const BIN: &str = env!("CARGO_BIN_EXE_seikika-connector-argocd");

struct Conn {
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    /// Every line the connector wrote, to check none carries the token.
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
                      "features": ["actions", "progress", "retry"]}),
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
        let m: Value = serde_json::from_str(&line).expect("a JSON line");
        // Every message must pass the protocol schema Seikika checks it against.
        let invalid = seikika_connect::core::conformance::invalid(std::slice::from_ref(&m));
        assert!(invalid.is_empty(), "{invalid:?} in {m}");
        Some(m)
    }

    async fn send(&mut self, v: Value) {
        self.stdin
            .write_all(format!("{v}\n").as_bytes())
            .await
            .unwrap();
        self.stdin.flush().await.unwrap();
    }

    /// Sends a command and returns every message up to and including its `complete`.
    async fn command(&mut self, body: Value) -> Vec<Value> {
        self.next += 1;
        let id = format!("cmd_{}", self.next);
        let mut c = json!({"type": "command", "command_id": id, "reason": "test",
                           "priority": "interactive", "deadline": "2099-01-01T00:00:00Z"});
        c.as_object_mut()
            .unwrap()
            .extend(body.as_object().unwrap().clone());
        self.send(c).await;
        let mut out = vec![];
        while let Some(m) = self.read().await {
            let done = m["type"] == "complete" && m["command_id"] == id.as_str();
            // A plain acknowledgement is transport; an `ack` naming `external` is a result.
            if m["type"] == "ack" && m.get("external").is_none() {
                continue;
            }
            out.push(m);
            if done {
                return out;
            }
        }
        panic!("no complete for {id}: {out:?}");
    }
}

async fn track(c: &mut Conn, id: &str) -> Vec<Value> {
    c.command(json!({"command": "refresh", "kind": "argocd-sync", "external_ids": [id]}))
        .await
}

fn complete(msgs: &[Value]) -> &Value {
    msgs.last().unwrap()
}

fn records<'a>(msgs: &'a [Value], kind: &str) -> Vec<&'a Value> {
    msgs.iter()
        .filter(|m| m["type"] == "record" && m["kind"] == kind)
        .collect()
}

async fn argo(state: Argo) -> (Shared, String) {
    let shared = Arc::new(Mutex::new(state));
    let url = mock::serve(shared.clone()).await;
    (shared, url)
}

fn config(url: &str) -> Value {
    json!({"url": url, "token": TOKEN, "publicUrl": "https://cd.example.com/"})
}

fn sync_body(command: &str, entity_app: &str, inputs: Value) -> Value {
    json!({"command": command, "action": "sync", "action_version": "v1",
           "entity": {"id": "service:guestbook", "argocdApplication": entity_app},
           "inputs": inputs, "related": {},
           "identity": {"mode": "user", "principal": "user:ann"}})
}

fn run_body(plan: &Value, effects: &Value, run_id: &str) -> Value {
    let mut b = sync_body("run", "argocd:argocd/guestbook", json!({}));
    b["run_id"] = json!(run_id);
    b["plan"] = plan.clone();
    b["confirmed_effects"] = effects.clone();
    b
}

#[tokio::test]
async fn registers_its_kinds_and_the_sync_action() {
    let (_, url) = argo(Argo::seeded()).await;
    let (_, register) = Conn::start(config(&url)).await;
    assert_eq!(register["connector"], "argocd");
    assert_eq!(
        register["capabilities"],
        json!({"refresh": {"argocd-application": ["external_ids"], "argocd-sync": ["external_ids"]},
               "resync": ["argocd-application"],
               "actions": {"sync": {"preview": true, "cancel": true}}})
    );
}

#[tokio::test]
async fn resync_reads_every_application_and_closes_the_snapshot() {
    let (state, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c
        .command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    let apps = records(&msgs, "argocd-application");
    let ids: Vec<&str> = apps
        .iter()
        .map(|r| r["externalId"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "argocd:argocd/guestbook",
            "argocd:argocd/helm-guestbook",
            "argocd:team-a/billing"
        ]
    );
    let guestbook = &apps[0]["data"];
    assert_eq!(guestbook["syncStatus"], "OutOfSync");
    assert_eq!(
        guestbook["url"],
        "https://cd.example.com/applications/argocd/guestbook"
    );
    assert_eq!(guestbook["outOfSyncResources"], 1);
    assert_eq!(apps[1]["data"]["autoSync"], true);
    assert!(
        msgs.iter()
            .any(|m| m["type"] == "snapshot_complete" && m["kind"] == "argocd-application")
    );
    assert_eq!(complete(&msgs)["status"], "succeeded");
    // Reading an unchanged Argo CD again gives identical records.
    state.lock().unwrap().get_mut("argocd", "guestbook")["status"]["reconciledAt"] =
        json!("2026-12-05T11:00:00Z");
    let again = c
        .command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    let data = |m: &[Value]| {
        records(m, "argocd-application")
            .iter()
            .map(|r| r["data"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(data(&msgs), data(&again));
}

#[tokio::test]
async fn projects_limit_what_is_read_and_an_empty_list_still_closes_the_snapshot() {
    let (state, url) = argo(Argo::seeded()).await;
    let mut cfg = config(&url);
    cfg["projects"] = json!(["platform"]);
    let (mut c, _) = Conn::start(cfg).await;
    let msgs = c
        .command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    assert_eq!(records(&msgs, "argocd-application").len(), 2);
    assert!(
        state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|c| c == "GET /api/v1/applications?projects=platform")
    );
    // An application outside the projects is not found, even though Argo CD has it.
    let msgs = c
        .command(json!({"command": "refresh", "kind": "argocd-application",
                                "external_ids": ["argocd:argocd/guestbook"]}))
        .await;
    assert_eq!(msgs[0]["type"], "not_found");
    state.lock().unwrap().apps.clear();
    let msgs = c
        .command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    assert!(records(&msgs, "argocd-application").is_empty());
    assert!(
        msgs.iter().any(|m| m["type"] == "snapshot_complete"),
        "items: null is an empty list"
    );
}

#[tokio::test]
async fn a_failed_list_deletes_nothing() {
    let (state, url) = argo(Argo::seeded()).await;
    state.lock().unwrap().fail_list = true;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c
        .command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    assert_eq!(complete(&msgs)["status"], "failed");
    assert!(!msgs.iter().any(|m| m["type"] == "snapshot_complete"));
    assert!(
        complete(&msgs)["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("HTTP 500")
    );
}

/// A 200 page that is not JSON, from Argo CD's UI or an SSO proxy in front of it, is not an empty
/// list: it would close the snapshot and remove every application.
#[tokio::test]
async fn an_html_page_is_not_an_empty_list() {
    let (state, url) = argo(Argo::seeded()).await;
    state.lock().unwrap().html = true;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c
        .command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    assert_eq!(complete(&msgs)["status"], "failed", "{msgs:?}");
    assert!(!msgs.iter().any(|m| m["type"] == "snapshot_complete"));
    assert!(
        complete(&msgs)["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("without a JSON object")
    );
    let msgs = c
        .command(json!({"command": "refresh", "kind": "argocd-application",
                        "external_ids": ["argocd:argocd/guestbook"]}))
        .await;
    assert!(!msgs.iter().any(|m| m["type"] == "not_found"), "{msgs:?}");
    assert_ne!(complete(&msgs)["status"], "succeeded");
}

/// A 404 that is not Argo CD's own NotFound, such as a real Argo CD's plain-text answer to a
/// `url` with the wrong path, is not a missing application.
#[tokio::test]
async fn a_wrong_path_is_not_a_missing_application() {
    let (_state, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&format!("{url}/wrong"))).await;
    let msgs = c
        .command(json!({"command": "refresh", "kind": "argocd-application",
                        "external_ids": ["argocd:argocd/guestbook"]}))
        .await;
    assert!(!msgs.iter().any(|m| m["type"] == "not_found"), "{msgs:?}");
    assert_ne!(complete(&msgs)["status"], "succeeded");
}

#[tokio::test]
async fn refresh_reports_each_id_found_missing_or_unreadable() {
    let (state, url) = argo(Argo::seeded()).await;
    state
        .lock()
        .unwrap()
        .unavailable
        .push("helm-guestbook".into());
    state.lock().unwrap().denied.push("billing-denied".into());
    state.lock().unwrap().put(mock::app(
        "team-a",
        "billing-denied",
        "platform",
        "Synced",
        "Healthy",
    ));
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c.command(json!({"command": "refresh", "kind": "argocd-application", "external_ids": [
        "argocd:team-a/billing", "argocd:argocd/nope", "argocd:argocd/helm-guestbook", "argocd:Not Valid",
        "argocd:team-a/billing-denied"]})).await;
    let types: Vec<(&str, &str)> = msgs[..msgs.len() - 1]
        .iter()
        .map(|m| {
            (
                m["type"].as_str().unwrap(),
                m["externalId"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        types,
        [
            ("record", "argocd:team-a/billing"),
            ("not_found", "argocd:argocd/nope"),
            ("not_found", "argocd:Not Valid")
        ]
    );
    let done = complete(&msgs);
    assert_eq!(
        done["status"], "partial",
        "an unreadable application is an error, never a deletion"
    );
    assert_eq!(
        done["errors"][0]["externalId"],
        "argocd:argocd/helm-guestbook"
    );
    // Denied for an application the list shows: the token cannot read it, which is not a deletion.
    assert_eq!(
        done["errors"][1]["externalId"],
        "argocd:team-a/billing-denied"
    );
    assert_eq!(done["errors"].as_array().unwrap().len(), 2);
    let calls = state.lock().unwrap().calls.clone();
    assert!(calls.contains(&"GET /api/v1/applications/billing?appNamespace=team-a".to_owned()));
    // A missing name is denied by GET and told apart by the list.
    assert!(calls.contains(&"GET /api/v1/applications?name=nope&appNamespace=argocd".to_owned()));
}

#[tokio::test]
async fn a_wrong_token_fails_the_read_and_the_token_never_leaves_the_connector() {
    let (_, url) = argo(Argo::seeded()).await;
    let mut cfg = config(&url);
    cfg["token"] = json!("argocd-wrong-token");
    let (mut c, _) = Conn::start(cfg).await;
    let msgs = c
        .command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    assert_eq!(complete(&msgs)["status"], "failed");
    assert!(
        complete(&msgs)["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("HTTP 401")
    );
    // With the right token, run everything, then look for it in every line written.
    let (mut c, _) = Conn::start(config(&url)).await;
    c.command(json!({"command": "resync", "kinds": ["argocd-application"]}))
        .await;
    let p = c
        .command(sync_body("preview", "argocd:argocd/guestbook", json!({})))
        .await;
    c.command(run_body(
        &complete(&p)["plan"],
        &complete(&p)["effects"],
        "run_canary",
    ))
    .await;
    assert!(
        c.seen.iter().all(|l| !l.contains(TOKEN)),
        "the token appeared in the connector's output"
    );
}

#[tokio::test]
async fn a_config_error_does_not_echo_its_values() {
    let out = Command::new(BIN)
        .env(
            "SEIKIKA_CONNECTOR_CONFIG",
            json!({"url": "https://cd.example", "token": TOKEN, "projects": TOKEN}).to_string(),
        )
        .output()
        .await
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("invalid SEIKIKA_CONNECTOR_CONFIG") && !said.contains(TOKEN),
        "{said}"
    );
    let out = Command::new(BIN)
        .env(
            "SEIKIKA_CONNECTOR_CONFIG",
            json!({"url": format!("https://admin:{TOKEN}@cd.example")}).to_string(),
        )
        .output()
        .await
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&out.stderr).contains(TOKEN));
}

#[tokio::test]
async fn sync_previews_runs_once_and_tracks_the_operation_to_its_end() {
    let (state, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;

    let p = c
        .command(sync_body(
            "preview",
            "argocd:argocd/guestbook",
            json!({"revision": "v2"}),
        ))
        .await;
    let done = complete(&p).clone();
    assert_eq!(p.len(), 1, "a preview reports no records: {p:?}");
    assert_eq!(done["status"], "succeeded");
    assert_eq!(
        done["effects"],
        json!([{"resource": "argocd:argocd/guestbook", "operation": "update",
        "detail": "sync the live resources to the target revision",
        "before": {"syncStatus": "OutOfSync", "revision": "1111111111111111111111111111111111111111"},
        "after": {"syncStatus": "Synced", "revision": "v2"}}])
    );
    assert_eq!(
        done["plan"],
        json!({"application": "argocd:argocd/guestbook", "revision": "v2", "prune": false})
    );
    assert!(done.get("blockers").is_none());
    assert_eq!(
        state.lock().unwrap().syncs(),
        0,
        "a preview changes nothing"
    );

    let r = c
        .command(run_body(&done["plan"], &done["effects"], "run_01"))
        .await;
    let end = complete(&r);
    assert_eq!(end["status"], "succeeded", "{r:?}");
    assert_eq!(
        end["tracks"],
        json!({"kind": "argocd-sync", "externalId": "argocd:argocd/guestbook/sync/run_01"})
    );
    assert_eq!(
        end["outputs"],
        json!({"application": "argocd:argocd/guestbook"})
    );
    let pairs = |e: &Value| {
        e.as_array()
            .unwrap()
            .iter()
            .map(|x| (x["resource"].clone(), x["operation"].clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pairs(&end["effects"]),
        pairs(&done["effects"]),
        "the run reports what was confirmed"
    );
    let ack = r
        .iter()
        .find(|m| m["type"] == "ack" && m.get("external").is_some())
        .expect("external ack");
    assert_eq!(
        ack["external"]["url"],
        "https://cd.example.com/applications/argocd/guestbook"
    );
    assert_eq!(records(&r, "argocd-sync")[0]["data"]["state"], "pending");
    {
        let s = state.lock().unwrap();
        let op = &s.get("argocd", "guestbook")["operation"];
        assert_eq!(op["sync"], json!({"prune": false, "revision": "v2"}));
        assert_eq!(
            op["info"],
            json!([{"name": "seikika-run-id", "value": "run_01"},
                                      {"name": "seikika-command-id", "value": "cmd_2"},
                                      {"name": "seikika-principal", "value": "user:ann"}])
        );
    }

    // Delivered again, the run finds its own sync and starts no second one.
    let again = c
        .command(run_body(&done["plan"], &done["effects"], "run_01"))
        .await;
    assert_eq!(complete(&again)["status"], "succeeded");
    assert_eq!(state.lock().unwrap().syncs(), 1);

    // Seikika refreshes the tracked record until it ends, then verifies the application.
    state.lock().unwrap().tick();
    assert_eq!(
        track(&mut c, "argocd:argocd/guestbook/sync/run_01").await[0]["data"]["state"],
        "running"
    );
    state.lock().unwrap().tick();
    let ended = track(&mut c, "argocd:argocd/guestbook/sync/run_01").await;
    assert_eq!(ended[0]["data"]["state"], "succeeded");
    assert_eq!(ended[0]["data"]["outputs"]["revision"], "v2");
    let verify = c
        .command(
            json!({"command": "refresh", "kind": "argocd-application", "priority": "verification",
                                  "external_ids": ["argocd:argocd/guestbook"]}),
        )
        .await;
    let app = &verify[0]["data"];
    assert_eq!(
        (app["syncStatus"].as_str(), app["syncRevision"].as_str()),
        (Some("Synced"), Some("v2"))
    );
    assert_eq!(app["operation"]["runId"], "run_01");

    // A later sync replaces it: the old run's record is gone, not misreported.
    state.lock().unwrap().get_mut("argocd", "guestbook")["status"]["operationState"]["operation"]
        ["info"] = json!([]);
    assert_eq!(
        track(&mut c, "argocd:argocd/guestbook/sync/run_01").await[0]["type"],
        "not_found"
    );
}

#[tokio::test]
async fn a_failed_sync_ends_the_tracked_run_failed_with_argo_cds_message() {
    let (state, url) = argo(Argo::seeded()).await;
    state.lock().unwrap().failing.push("guestbook".into());
    let (mut c, _) = Conn::start(config(&url)).await;
    let p = c
        .command(sync_body("preview", "argocd:argocd/guestbook", json!({})))
        .await;
    c.command(run_body(
        &complete(&p)["plan"],
        &complete(&p)["effects"],
        "run_02",
    ))
    .await;
    state.lock().unwrap().tick();
    state.lock().unwrap().tick();
    let r = c
        .command(json!({"command": "refresh", "kind": "argocd-sync",
                             "external_ids": ["argocd:argocd/guestbook/sync/run_02"]}))
        .await;
    assert_eq!(r[0]["data"]["state"], "failed");
    assert_eq!(r[0]["data"]["error"], "one or more objects failed to apply");
}

#[tokio::test]
async fn prune_must_be_previewed_and_confirmed() {
    let (state, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let p = c
        .command(sync_body(
            "preview",
            "argocd:argocd/guestbook",
            json!({"prune": true}),
        ))
        .await;
    let done = complete(&p).clone();
    assert_eq!(done["effects"].as_array().unwrap().len(), 2);
    // Confirming only the sync is not enough: the run refuses before it calls Argo CD.
    let only_sync = json!([done["effects"][0]]);
    let r = c
        .command(run_body(&done["plan"], &only_sync, "run_03"))
        .await;
    let end = complete(&r);
    assert_eq!(end["status"], "failed");
    assert!(
        end["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("not confirmed: delete argocd:argocd/guestbook/pruned")
    );
    assert!(end.get("effects").is_none());
    assert_eq!(state.lock().unwrap().syncs(), 0);
    let r = c
        .command(run_body(&done["plan"], &done["effects"], "run_03"))
        .await;
    assert_eq!(complete(&r)["status"], "succeeded");
    assert_eq!(
        state.lock().unwrap().get("argocd", "guestbook")["operation"]["sync"]["prune"],
        true
    );
}

#[tokio::test]
async fn a_busy_application_is_blocked_in_preview_and_refused_in_run() {
    let (state, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let p = c
        .command(sync_body("preview", "argocd:argocd/guestbook", json!({})))
        .await;
    let plan = complete(&p)["plan"].clone();
    let effects = complete(&p)["effects"].clone();
    // Someone else starts a sync between the preview and the run.
    state.lock().unwrap().get_mut("argocd", "guestbook")["operation"] =
        json!({"sync": {}, "initiatedBy": {"username": "bob"}});
    let blocked = c
        .command(sync_body("preview", "argocd:argocd/guestbook", json!({})))
        .await;
    assert!(
        complete(&blocked)["blockers"][0]
            .as_str()
            .unwrap()
            .contains("waiting to start")
    );
    let r = c.command(run_body(&plan, &effects, "run_04")).await;
    assert_eq!(complete(&r)["status"], "failed");
    assert!(complete(&r).get("effects").is_none());
    assert_eq!(state.lock().unwrap().syncs(), 0);
}

#[tokio::test]
async fn preview_blocks_what_it_cannot_find_and_warns_what_a_sync_changes() {
    let (_, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let mut no_app = sync_body("preview", "x", json!({}));
    no_app["entity"] = json!({"id": "service:x"});
    let b = c.command(no_app).await;
    assert!(
        complete(&b)["blockers"][0]
            .as_str()
            .unwrap()
            .contains("argocdApplication")
    );
    let b = c
        .command(sync_body("preview", "argocd:argocd/gone", json!({})))
        .await;
    assert!(
        complete(&b)["blockers"][0]
            .as_str()
            .unwrap()
            .contains("no application")
    );
    let b = c
        .command(sync_body(
            "preview",
            "argocd:argocd/guestbook",
            json!({"application": "argocd:team-a/billing"}),
        ))
        .await;
    assert!(
        complete(&b)["blockers"][0]
            .as_str()
            .unwrap()
            .contains("not this entity's application")
    );
    let w = c
        .command(sync_body(
            "preview",
            "argocd:argocd/helm-guestbook",
            json!({}),
        ))
        .await;
    let warnings = complete(&w)["warnings"].to_string();
    assert!(
        warnings.contains("automated sync is on") && warnings.contains("already Synced"),
        "{warnings}"
    );
}

#[tokio::test]
async fn cancel_terminates_its_own_sync_from_a_fresh_process() {
    let (state, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let p = c
        .command(sync_body("preview", "argocd:argocd/guestbook", json!({})))
        .await;
    let run = c
        .command(run_body(
            &complete(&p)["plan"],
            &complete(&p)["effects"],
            "run_05",
        ))
        .await;
    let run_cmd = complete(&run)["command_id"].as_str().unwrap().to_owned();
    drop(c);
    state.lock().unwrap().tick();
    // In a checkout Seikika starts the connector for each command: this one never saw the run.
    let (mut fresh, _) = Conn::start(config(&url)).await;
    let cancel = fresh
        .command(json!({"command": "cancel", "target": run_cmd}))
        .await;
    assert_eq!(complete(&cancel)["status"], "succeeded", "{cancel:?}");
    assert!(
        state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|c| c == "DELETE /api/v1/applications/guestbook/operation?appNamespace=argocd")
    );
    state.lock().unwrap().tick();
    let r = track(&mut fresh, "argocd:argocd/guestbook/sync/run_05").await;
    assert_eq!(r[0]["data"]["state"], "cancelled");
    // A cancel for a sync that already ended, or that no run here started, terminates nothing.
    for target in [run_cmd.as_str(), "cmd_elsewhere"] {
        let before = state
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|c| c.starts_with("DELETE"))
            .count();
        let again = fresh
            .command(json!({"command": "cancel", "target": target}))
            .await;
        assert_eq!(complete(&again)["status"], "succeeded");
        assert_eq!(
            state
                .lock()
                .unwrap()
                .calls
                .iter()
                .filter(|c| c.starts_with("DELETE"))
                .count(),
            before
        );
    }
}

/// Two deliveries of one run at once: the one whose sync Argo CD refuses, because the other's
/// started after its read, tracks that sync instead of failing.
#[tokio::test]
async fn a_delivery_that_loses_the_race_tracks_the_winners_sync() {
    let (state, url) = argo(Argo::seeded()).await;
    state.lock().unwrap().racing = vec!["guestbook".into()];
    let (mut c, _) = Conn::start(config(&url)).await;
    let p = c
        .command(sync_body("preview", "argocd:argocd/guestbook", json!({})))
        .await;
    let run = c
        .command(run_body(
            &complete(&p)["plan"],
            &complete(&p)["effects"],
            "run_07",
        ))
        .await;
    assert_eq!(complete(&run)["status"], "succeeded", "{run:?}");
    assert_eq!(
        complete(&run)["tracks"]["externalId"],
        "argocd:argocd/guestbook/sync/run_07"
    );
    assert_eq!(records(&run, "argocd-sync")[0]["data"]["state"], "pending");
    // The race's winner started the only operation.
    assert_eq!(
        mock::info_of(
            state.lock().unwrap().get("argocd", "guestbook"),
            "seikika-run-id"
        ),
        Some("run_07".to_owned())
    );
}

/// Argo CD terminates the current operation state, which is the previous sync's until the
/// controller starts the requested one. A cancel of a requested sync waits for it to start, then
/// terminates it, and never reads the previous run's id.
#[tokio::test]
async fn cancel_waits_for_a_requested_sync_to_start() {
    let (state, url) = argo(Argo::seeded()).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let command_of = |run: &[Value]| complete(run)["command_id"].as_str().unwrap().to_owned();
    for (run_id, ticks) in [("run_08a", 2), ("run_08b", 0)] {
        let p = c
            .command(sync_body("preview", "argocd:argocd/guestbook", json!({})))
            .await;
        let run = c
            .command(run_body(
                &complete(&p)["plan"],
                &complete(&p)["effects"],
                run_id,
            ))
            .await;
        assert_eq!(complete(&run)["status"], "succeeded", "{run:?}");
        if ticks == 0 {
            let target = command_of(&run);
            // The earlier run's sync succeeded; this one waits for the controller.
            assert_eq!(
                state.lock().unwrap().get("argocd", "guestbook")["status"]["operationState"]["phase"],
                "Succeeded"
            );
            let ticker = state.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(700)).await;
                ticker.lock().unwrap().tick();
            });
            let (mut fresh, _) = Conn::start(config(&url)).await;
            let cancel = fresh
                .command(json!({"command": "cancel", "target": target}))
                .await;
            assert_eq!(complete(&cancel)["status"], "succeeded", "{cancel:?}");
            state.lock().unwrap().tick();
            let r = track(&mut fresh, "argocd:argocd/guestbook/sync/run_08b").await;
            assert_eq!(r[0]["data"]["state"], "cancelled", "{r:?}");
        }
        for _ in 0..ticks {
            state.lock().unwrap().tick();
        }
    }
}

#[tokio::test]
async fn passes_the_conformance_kit() {
    let (_, url) = argo(Argo::seeded()).await;
    let envs = [(
        "SEIKIKA_CONNECTOR_CONFIG".to_owned(),
        config(&url).to_string(),
    )];
    let results = seikika_connect::conformance::run(
        BIN,
        &[],
        &envs,
        &["argocd-application".into(), "argocd-sync".into()],
    )
    .await;
    let failed: Vec<_> = results.iter().filter(|r| !r.passed).collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert!(
        results
            .iter()
            .any(|r| r.name == "a preview of sync reports no records")
    );
}
