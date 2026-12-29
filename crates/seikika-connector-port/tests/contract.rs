//! Exercise the shipping binary over stdio against the documented Port wire contract.

use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
};

const BIN: &str = env!("CARGO_BIN_EXE_seikika-connector-port");
const CANARY: &str = "test-client-secret-4f9f";
const TOKEN: &str = "test-access-token-2f9f";
const GLOBEX_SECRET: &str = "test-globex-client-secret-c2a1";
const GLOBEX_TOKEN: &str = "test-globex-access-token-c2a2";
const WORKFLOW_VERSION: &str = "wfv_1234567890123456";
const CHANGED_VERSION: &str = "wfv_2345678901234567";

struct Api {
    source: Value,
    client_id: &'static str,
    secret: &'static str,
    token: &'static str,
    redirects: AtomicUsize,
    auth: AtomicUsize,
    searches: AtomicUsize,
    submits: AtomicUsize,
    fault: AtomicUsize,
    published: std::sync::Mutex<std::collections::BTreeMap<String, Value>>,
}

impl Api {
    async fn start() -> (String, Arc<Self>) {
        Self::start_for(false).await
    }

    async fn start_for(globex: bool) -> (String, Arc<Self>) {
        let mut source: Value =
            serde_json::from_str(include_str!("fixtures/contract.json")).unwrap();
        if globex {
            source["entities"][0]["properties"]["language"] = json!("Go");
            source["entities"][0]["team"] = json!("payments");
            source["entities"].as_array_mut().unwrap().truncate(1);
            source["blueprint"]["schema"]["required"] = json!([]);
            source["scorecard"]["rules"][0]["description"] =
                json!("Document the language used for the service.");
        }
        let api = Arc::new(Self {
            source,
            client_id: if globex { "globex-test-id" } else { "test-id" },
            secret: if globex { GLOBEX_SECRET } else { CANARY },
            token: if globex { GLOBEX_TOKEN } else { TOKEN },
            redirects: 0.into(),
            auth: 0.into(),
            searches: 0.into(),
            submits: 0.into(),
            fault: 0.into(),
            published: Default::default(),
        });
        let router = Router::new().fallback(serve).with_state(api.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async {
            axum::serve(listener, router).await.unwrap();
        });
        (url, api)
    }
}

fn answer(status: StatusCode, value: Value) -> Response {
    (status, Json(value)).into_response()
}

async fn serve(
    State(api): State<Arc<Api>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    let fault = api.fault.load(Ordering::SeqCst);
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    if uri.path() == "/v1/auth/access_token" {
        api.auth.fetch_add(1, Ordering::SeqCst);
        assert_eq!(method, Method::POST);
        assert_eq!(
            body,
            json!({"clientId": api.client_id, "clientSecret": api.secret})
        );
        return answer(
            StatusCode::OK,
            json!({"ok":true,"tokenType":"Bearer","accessToken":api.token,"expiresIn":3600}),
        );
    }
    if uri.path() == "/v1/redirect-target" {
        api.redirects.fetch_add(1, Ordering::SeqCst);
        return answer(StatusCode::OK, json!({"ok":true,"blueprints":[]}));
    }
    assert_eq!(headers["authorization"], format!("Bearer {}", api.token));
    let data = &api.source;
    let reply = match (method, uri.path()) {
        (Method::GET, "/v1/blueprints/seikikaAssessment") => {
            let blueprint: Value = serde_json::from_str(include_str!(
                "../../../examples/port-federation/assessment-blueprint.json"
            ))
            .unwrap();
            json!({"ok":true, "blueprint":blueprint})
        }
        (Method::POST, "/v1/blueprints/seikikaAssessment/entities") => {
            assert_eq!(uri.query(), Some("upsert=true"));
            let id = body["identifier"].as_str().unwrap().to_owned();
            assert_eq!(body["properties"]["installation"], "acme");
            api.published.lock().unwrap().insert(id, body.clone());
            return answer(StatusCode::CREATED, json!({"ok":true,"entity":body}));
        }
        (Method::GET, route) if route.starts_with("/v1/blueprints/seikikaAssessment/entities/") => {
            let id = route.rsplit('/').next().unwrap();
            let rows = api.published.lock().unwrap();
            match rows.get(id) {
                Some(row) => json!({"ok":true,"entity":row}),
                None => return answer(StatusCode::NOT_FOUND, json!({"ok":false})),
            }
        }
        (Method::GET, "/v1/blueprints/service") => json!({"ok":true,"blueprint":data["blueprint"]}),
        (Method::GET, "/v1/blueprints") if fault == 8 => {
            return (
                StatusCode::TEMPORARY_REDIRECT,
                [("location", "/v1/redirect-target")],
            )
                .into_response();
        }
        (Method::GET, "/v1/blueprints") => json!({"ok":true,"blueprints":[data["blueprint"]]}),
        (Method::POST, "/v1/blueprints/service/entities/search") => {
            let page = api.searches.fetch_add(1, Ordering::SeqCst);
            if fault == 3 && page == 0 {
                return answer(
                    StatusCode::UNAUTHORIZED,
                    json!({"ok":false,"error":"expired"}),
                );
            }
            let size = body["limit"].as_u64().unwrap();
            assert!(matches!(size, 1 | 200));
            if body.get("from").is_none() {
                assert_eq!(body, json!({"limit":size}));
                if data["entities"].as_array().unwrap().len() == 1 {
                    json!({"ok": true, "entities":data["entities"]})
                } else {
                    json!({"ok": true, "entities":[data["entities"][0]], "next":"next+/=49"})
                }
            } else {
                assert_eq!(body, json!({"limit":size,"from":"next+/=49"}));
                match fault {
                    1 => json!({"ok":true,"entities":[data["entities"][1]],"next":"next+/=49"}),
                    2 => {
                        return (
                            StatusCode::TOO_MANY_REQUESTS,
                            [("retry-after", "7")],
                            format!("echo:{CANARY}"),
                        )
                            .into_response();
                    }
                    4 => {
                        json!({"ok":true,"entities":[{"identifier":"intruder","blueprint":"wrong"}]})
                    }
                    _ => json!({"ok":true,"entities":[data["entities"][1]]}),
                }
            }
        }
        (Method::GET, "/v1/blueprints/service/entities/billing") => {
            json!({"ok":true,"entity":data["entities"][0]})
        }
        (Method::GET, "/v1/blueprints/service/entities/team%2Fledger") => {
            json!({"ok":true,"entity":data["entities"][1]})
        }
        (Method::GET, "/v1/blueprints/service/entities/gone") => {
            return answer(
                StatusCode::NOT_FOUND,
                json!({"ok":false,"error":"not_found","message":"missing"}),
            );
        }
        (Method::GET, "/v1/blueprints/service/entities/proxy") => {
            return (StatusCode::NOT_FOUND, "gateway route missing").into_response();
        }
        (Method::GET, "/v1/blueprints/service/scorecards") => {
            json!({"ok":true,"scorecards":[data["scorecard"]]})
        }
        (Method::GET, "/v1/workflows") => {
            assert_eq!(uri.query(), Some("isDeleted=false"));
            json!({"ok":true,"workflows":[{"identifier":"provision","workflowVersionIdentifier":"wfv_1234567890123456","title":"Provision"}]})
        }
        (Method::GET, "/v1/workflows/provision") => {
            json!({"ok":true,"workflow":{"identifier":"provision",
            "workflowVersionIdentifier":if fault == 9 { CHANGED_VERSION } else { WORKFLOW_VERSION },
            "nodes":[{"identifier":"request"}]}})
        }
        (Method::POST, "/v1/workflows/provision/runs") => {
            api.submits.fetch_add(1, Ordering::SeqCst);
            assert_eq!(uri.query(), Some("trigger_node=request"));
            assert_eq!(body, json!({"inputs":{"environment":"staging"}}));
            return answer(
                StatusCode::CREATED,
                json!({"ok":true,"workflowRun":{"identifier":"wfr_1234567890123456",
                "workflowVersionIdentifier":if fault == 10 { CHANGED_VERSION } else { WORKFLOW_VERSION },
                "status":"WAITING_FOR_INPUT"}}),
            );
        }
        (Method::GET, "/v1/workflows/runs/wfr_1234567890123456") => {
            json!({"ok":true,"workflowRun":{"identifier":"wfr_1234567890123456",
            "workflowVersionIdentifier":if fault == 10 { CHANGED_VERSION } else { WORKFLOW_VERSION },
            "status":"COMPLETED","result":"CANCELLED"}})
        }
        (Method::GET, "/v1/actions") => {
            assert_eq!(uri.query(), Some("version=v2&trigger_type=self-service"));
            json!({"ok":true,"actions":[data["action"]]})
        }
        (Method::GET, "/v1/actions/deploy") => {
            let mut action = data["action"].clone();
            if fault == 5 {
                action["description"] = json!("action changed");
            }
            json!({"ok":true,"action":action})
        }
        (Method::POST, "/v1/actions/deploy/runs") => {
            api.submits.fetch_add(1, Ordering::SeqCst);
            assert_eq!(
                body,
                json!({"entity":"billing","properties":{"environment":"staging"}})
            );
            if fault == 6 {
                return answer(StatusCode::BAD_GATEWAY, json!({"ok":false,"error":CANARY}));
            }
            return answer(
                StatusCode::ACCEPTED,
                json!({"ok":true,"run":{"id":"r-123","action":{"identifier":"deploy"},"status":"IN_PROGRESS","pendingExecution":true}}),
            );
        }
        (Method::GET, "/v1/actions/runs/r-123") => {
            json!({"ok":true,"run":{"id":"r-123","action":{"identifier":"deploy"},
            "status":if fault == 7 {"FAILURE"} else {"SUCCESS"}, "payload":{"headers":{"Authorization":CANARY}}}})
        }
        other => panic!("unexpected Port request {other:?}"),
    };
    answer(StatusCode::OK, reply)
}

struct Connector {
    _child: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    seq: usize,
}

impl Connector {
    async fn start(url: &str, journal: &std::path::Path) -> Self {
        Self::start_with_workflow(url, journal, false).await
    }

    async fn start_with_workflow(
        url: &str,
        journal: &std::path::Path,
        allow_trigger: bool,
    ) -> Self {
        let mut workflow =
            json!({"identifier":"provision","remote":"workflow","triggerNode":"request"});
        if allow_trigger {
            workflow["unversionedTrigger"] = json!({"expectedVersion": WORKFLOW_VERSION});
        }
        let mut child = Command::new(BIN)
            .env(
                "SEIKIKA_CONNECTOR_CONFIG",
                json!({"installation":"acme","url":url,
                "clientId":"test-id","clientSecret":CANARY,"journalDir":journal,"includeWorkflows":true,
                "actions":{"deploy-acme":{"identifier":"deploy"},"provision":workflow}})
                .to_string(),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut this = Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()).lines(),
            _child: child,
            seq: 0,
        };
        let hello = this.read().await;
        assert_eq!(
            hello["capabilities"]["actions"]["deploy-acme"]["preview"],
            true
        );
        assert_eq!(
            hello["capabilities"]["actions"]["provision"]["preview"],
            true
        );
        this.send(json!({"type":"welcome","protocol":"v1","features":["actions","retry","progress","snapshot_complete"]})).await;
        this
    }

    async fn read(&mut self) -> Value {
        let line = tokio::time::timeout(Duration::from_secs(10), self.output.next_line())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        for forbidden in [CANARY, TOKEN, "fake-private-value"] {
            assert!(!line.contains(forbidden));
        }
        let message = serde_json::from_str(&line).unwrap();
        let problems = seikika_connect::core::check::problems(&message, None);
        assert!(
            problems.is_empty(),
            "invalid connector message {message}: {problems:?}"
        );
        message
    }

    async fn send(&mut self, msg: Value) {
        self.input
            .write_all(format!("{msg}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn command(&mut self, mut msg: Value) -> (Vec<Value>, Value) {
        self.seq += 1;
        let id = format!("cmd_{}", self.seq);
        msg["type"] = json!("command");
        msg["command_id"] = json!(id);
        self.send(msg).await;
        let mut lines = Vec::new();
        loop {
            let reply = self.read().await;
            if reply["command_id"] == id && reply["type"] == "complete" {
                return (lines, reply);
            }
            lines.push(reply);
        }
    }
}

#[tokio::test]
async fn pages_a_catalog_and_distinguishes_missing_entities_from_proxy_errors() {
    let (url, api) = Api::start().await;
    let journal = tempfile::tempdir().unwrap();
    let mut c = Connector::start(&url, journal.path()).await;
    let (lines, done) = c.command(json!({"command":"resync","kinds":["port-blueprint","port-entity","port-action","port-scorecard"]})).await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(
        lines
            .iter()
            .filter(|v| v["type"] == "snapshot_complete")
            .count(),
        4
    );
    assert_eq!(lines.iter().filter(|v| v["type"] == "record").count(), 6);
    assert!(
        lines
            .iter()
            .any(|v| v["externalId"] == "port:acme/service/team~2Fledger")
    );
    let (lines, _) = c.command(json!({"command":"refresh","kind":"port-entity",
        "external_ids":["port:acme/service/team~2Fledger","port:acme/service/gone","port:acme/service/proxy","port:globex/service/billing"]})).await;
    assert!(
        lines
            .iter()
            .any(|v| v["type"] == "not_found" && v["externalId"] == "port:acme/service/gone")
    );
    assert_eq!(lines.iter().filter(|v| v["type"] == "not_found").count(), 1);
    assert!(
        lines
            .iter()
            .any(|v| v["type"] == "record" && v["data"]["item"]["identifier"] == "team/ledger")
    );
    assert_eq!(api.auth.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn read_reauthorizes_once_and_bad_pages_never_publish_a_partial_snapshot() {
    let journal = tempfile::tempdir().unwrap();
    for fault in [1, 2, 3, 4] {
        let (url, api) = Api::start().await;
        api.fault.store(fault, Ordering::SeqCst);
        let mut c = Connector::start(&url, journal.path()).await;
        let (lines, done) = c
            .command(json!({"command":"resync","kinds":["port-entity"]}))
            .await;
        if fault == 3 {
            assert_eq!(done["status"], "succeeded", "{done}");
            assert_eq!(api.auth.load(Ordering::SeqCst), 2);
        } else {
            assert_ne!(done["status"], "succeeded", "{done}");
            assert!(
                !lines
                    .iter()
                    .any(|v| v["type"] == "snapshot_complete" || v["type"] == "record")
            );
        }
        if fault == 2 {
            assert_eq!(done["errors"][0]["retry_after"], 7, "{done}");
        }
    }
}

#[tokio::test]
async fn the_port_transport_refuses_redirects_before_a_catalog_is_published() {
    let (url, api) = Api::start().await;
    api.fault.store(8, Ordering::SeqCst);
    let journal = tempfile::tempdir().unwrap();
    let mut connector = Connector::start(&url, journal.path()).await;
    let (messages, result) = connector
        .command(json!({"command":"resync","kinds":["port-blueprint"]}))
        .await;
    assert_eq!(result["status"], "failed");
    assert!(
        messages
            .iter()
            .all(|m| m["type"] != "record" && m["type"] != "snapshot_complete")
    );
    assert_eq!(api.redirects.load(Ordering::SeqCst), 0);
}

fn preview() -> Value {
    json!({"command":"preview","action":"deploy-acme","identity":{"mode":"service"},
          "entity":{"portInstallation":"acme","portBlueprint":"service","portIdentifier":"billing"},
          "inputs":{"environment":"staging"}})
}

async fn confirmed(c: &mut Connector, mut run: Value) -> Value {
    let (_, done) = c.command(run.clone()).await;
    assert!(done["plan"].is_object(), "{done}");
    run["command"] = json!("run");
    run["run_id"] = json!("seikika-123");
    run["plan"] = done["plan"].clone();
    run["confirmed_effects"] = done["effects"].clone();
    run
}

#[tokio::test]
async fn delegated_run_requires_the_original_plan_and_survives_restart_and_redelivery() {
    let (url, api) = Api::start().await;
    let journal = tempfile::tempdir().unwrap();
    let mut c = Connector::start(&url, journal.path()).await;
    let mut wrong = preview();
    wrong["entity"]["portInstallation"] = json!("globex");
    let (_, blocked) = c.command(wrong).await;
    assert!(blocked["blockers"].is_array(), "{blocked}");
    let run = confirmed(&mut c, preview()).await;
    let mut altered = run.clone();
    altered["inputs"]["environment"] = json!("production");
    assert_eq!(c.command(altered).await.1["status"], "failed");
    api.fault.store(5, Ordering::SeqCst);
    assert_eq!(c.command(run.clone()).await.1["status"], "failed");
    assert_eq!(api.submits.load(Ordering::SeqCst), 0);
    api.fault.store(0, Ordering::SeqCst);
    let (lines, done) = c.command(run.clone()).await;
    assert_eq!(done["tracks"]["externalId"], "port:acme/r-123", "{done}");
    assert!(lines.iter().any(|v| v["data"]["state"] == "pending"));
    drop(c);
    let mut c = Connector::start(&url, journal.path()).await;
    let (lines, _) = c.command(run).await;
    assert!(lines.iter().any(|v| v["data"]["state"] == "succeeded"));
    api.fault.store(7, Ordering::SeqCst);
    let (lines, _) = c
        .command(json!({"command":"refresh","kind":"port-run","external_ids":["port:acme/r-123"]}))
        .await;
    assert!(lines.iter().any(|v| v["data"]["state"] == "failed"));
    assert_eq!(api.submits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_ambiguous_submission_is_never_resent_even_after_restart() {
    let (url, api) = Api::start().await;
    let journal = tempfile::tempdir().unwrap();
    let mut c = Connector::start(&url, journal.path()).await;
    let run = confirmed(&mut c, preview()).await;
    api.fault.store(6, Ordering::SeqCst);
    let (_, done) = c.command(run.clone()).await;
    assert_eq!(done["status"], "failed");
    assert!(done.to_string().contains("Submission is reserved"));
    drop(c);
    let mut c = Connector::start(&url, journal.path()).await;
    let (_, done) = c.command(run).await;
    assert!(done.to_string().contains("already reserved"));
    assert_eq!(api.submits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn workflow_triggers_and_runs_use_the_workflow_contract() {
    let (url, api) = Api::start().await;
    let journal = tempfile::tempdir().unwrap();
    let mut c = Connector::start_with_workflow(&url, journal.path(), true).await;
    let (records, _) = c
        .command(json!({"command":"resync","kinds":["port-action"]}))
        .await;
    assert!(
        records
            .iter()
            .any(|r| r["externalId"] == "port:acme/workflow/provision")
    );
    let mut request = preview();
    request["action"] = json!("provision");
    let run = confirmed(&mut c, request).await;
    let (lines, done) = c.command(run.clone()).await;
    assert_eq!(
        done["tracks"]["externalId"], "port:acme/workflow/wfr_1234567890123456",
        "{done}"
    );
    assert!(lines.iter().any(|v| v["data"]["state"] == "pending"));
    drop(c);
    let mut c = Connector::start(&url, journal.path()).await;
    let (lines, recovered) = c.command(run).await;
    assert_eq!(recovered["tracks"], done["tracks"], "{recovered}");
    assert!(lines.iter().any(|v| v["data"]["state"] == "cancelled"));
    let (lines, _) = c.command(json!({"command":"refresh","kind":"port-run","external_ids":["port:acme/workflow/wfr_1234567890123456"]})).await;
    assert!(lines.iter().any(|v| v["data"]["state"] == "cancelled"));
    assert_eq!(api.submits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn workflows_block_by_default_and_require_the_configured_version() {
    let (url, api) = Api::start().await;
    let journal = tempfile::tempdir().unwrap();
    let mut request = preview();
    request["action"] = json!("provision");
    let mut enabled = Connector::start_with_workflow(&url, journal.path(), true).await;
    let run = confirmed(&mut enabled, request.clone()).await;

    let mut disabled = Connector::start(&url, journal.path()).await;
    let (_, blocked) = disabled.command(request.clone()).await;
    assert!(
        blocked["blockers"]
            .to_string()
            .contains("submission is disabled"),
        "{blocked}"
    );
    let (_, failed) = disabled.command(run.clone()).await;
    assert!(
        failed.to_string().contains("submission is disabled"),
        "{failed}"
    );

    api.fault.store(9, Ordering::SeqCst);
    let (_, blocked) = enabled.command(request).await;
    assert!(
        blocked["blockers"].to_string().contains("differs"),
        "{blocked}"
    );
    let (_, failed) = enabled.command(run).await;
    assert!(failed.to_string().contains("differs"), "{failed}");
    assert_eq!(api.submits.load(Ordering::SeqCst), 0);
    assert_eq!(std::fs::read_dir(journal.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn opted_in_workflow_reports_a_racing_version_and_never_resubmits() {
    let (url, api) = Api::start().await;
    let journal = tempfile::tempdir().unwrap();
    let mut c = Connector::start_with_workflow(&url, journal.path(), true).await;
    let mut request = preview();
    request["action"] = json!("provision");
    let run = confirmed(&mut c, request).await;
    api.fault.store(10, Ordering::SeqCst);

    for mut connector in [c, Connector::start(&url, journal.path()).await] {
        let (lines, failed) = connector.command(run.clone()).await;
        assert_eq!(failed["status"], "failed", "{failed}");
        assert!(
            failed.to_string().contains("different workflow version"),
            "{failed}"
        );
        assert!(
            failed.to_string().contains("wfr_1234567890123456"),
            "{failed}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line["external"]["id"] == "wfr_1234567890123456"),
            "{lines:?}"
        );
    }
    assert_eq!(api.submits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
#[ignore = "scripts/port-acceptance.sh runs this with the built CLI, assessments connector and both surface binaries"]
async fn a_portal_federates_live_port_accounts_and_verifies_routed_actions() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let portal = root.join("examples/port-federation");
    let bin = std::env::var_os("SEIKIKA_BIN_DIR")
        .map_or(root.join("target/debug"), std::path::PathBuf::from);
    let (acme_url, acme) = Api::start().await;
    let (globex_url, globex) = Api::start_for(true).await;
    let temp = tempfile::tempdir().unwrap();
    // Beside the state directory, not around it: a connector may not add files next to that.
    let journal = temp.path().join("journal");
    std::fs::create_dir(&journal).unwrap();
    let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .unwrap();
    let configure = |mut command: Command| {
        command
            .current_dir(&root)
            .env_remove("DATABASE_URL")
            .env_remove("SEIKIKA_URL")
            .env_remove("SEIKIKA_CONNECTORS")
            .env_remove("SEIKIKA_SURFACES")
            .env("PATH", &path)
            .env("SEIKIKA_AUTH_MODE", "dev")
            .env("RUST_LOG", "info")
            .env("SEIKIKA_CONNECTORS_DIR", &bin)
            .env("SEIKIKA_STATE_DIR", temp.path().join("state"))
            .env("PORT_JOURNAL_DIR", &journal)
            .env("ACME_PORT_URL", &acme_url)
            .env("GLOBEX_PORT_URL", &globex_url)
            .env("SEIKIKA_SECRET_ACME_PORT_ID", "test-id")
            .env("SEIKIKA_SECRET_GLOBEX_PORT_ID", "globex-test-id")
            .env("SEIKIKA_SECRET_ACME_PORT_SECRET", CANARY)
            .env("SEIKIKA_SECRET_GLOBEX_PORT_SECRET", GLOBEX_SECRET);
        command
    };
    let cfg = || {
        configure(Command::new(
            bin.join(format!("seikika{}", std::env::consts::EXE_SUFFIX)),
        ))
    };
    let oracle = Command::new("python3").arg(portal.join("oracle.py"))
        .args(["--binary",BIN,"--blueprint","service","--existing-run","r-123"])
        .arg("--record").arg(temp.path().join("oracle.ndjson"))
        .env("SEIKIKA_CONNECTOR_CONFIG",json!({"installation":"acme","url":acme_url,"clientId":"test-id","clientSecret":CANARY}).to_string())
        .status().await.unwrap();
    assert!(
        oracle.success(),
        "independent Port Oracle comparison failed"
    );
    let mut live_command = cfg();
    live_command.args(["report", "-o", "json"]).arg(&portal);
    let live = cli_json(&mut live_command).await;
    let mut fixtures = cfg();
    fixtures
        .args(["report", "--fixtures", "-o", "json"])
        .arg(&portal);
    assert_eq!(live["scores"], cli_json(&mut fixtures).await["scores"]);
    let status = configure(Command::new("bash"))
        .arg(root.join("scripts/port-acceptance.sh"))
        .arg("conformance")
        .arg(&bin)
        .arg(&portal)
        .status()
        .await
        .unwrap();
    assert!(status.success(), "connector protocol conformance failed");

    let report_path = temp.path().join("report.json");
    std::fs::write(&report_path, live.to_string()).unwrap();
    for _ in 0..2 {
        let result = Command::new(BIN)
            .args(["publish-scores"])
            .arg(&report_path)
            .arg("--apply")
            .env(
                "SEIKIKA_CONNECTOR_CONFIG",
                json!({"installation":"acme","url":acme_url,
                "clientId":"test-id","clientSecret":CANARY})
                .to_string(),
            )
            .output()
            .await
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    assert_eq!(acme.published.lock().unwrap().len(), 5);
    assert!(globex.published.lock().unwrap().is_empty());
    let oracle = Command::new("python3").arg(portal.join("oracle.py"))
        .args(["--binary", BIN, "--blueprint", "service", "--include-workflows", "--workflow-run",
            "--existing-run", "wfr_1234567890123456", "--expected-status", "COMPLETED", "--expected-state", "cancelled", "--published-report"])
        .arg(&report_path)
        .env("SEIKIKA_CONNECTOR_CONFIG", json!({"installation":"acme","url":acme_url,"clientId":"test-id","clientSecret":CANARY}).to_string())
        .output().await.unwrap();
    assert!(
        oracle.status.success(),
        "{}",
        String::from_utf8_lossy(&oracle.stderr)
    );
    assert!(
        String::from_utf8_lossy(&oracle.stdout).contains("verified 5 published assessment rows")
    );

    let mut server = cfg()
        .args(["serve", "--listen", "127.0.0.1:0"])
        .arg(&portal)
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stderr = BufReader::new(server.stderr.take().unwrap()).lines();
    let address = tokio::time::timeout(Duration::from_secs(20), async {
        while let Some(line) = stderr.next_line().await.unwrap() {
            if let Some((_, address)) = line.split_once(" on http://") {
                return format!("http://{}", address.split_whitespace().next().unwrap());
            }
        }
        panic!("Seikika never started")
    })
    .await
    .unwrap();
    let log = tokio::spawn(async move {
        while let Ok(Some(line)) = stderr.next_line().await {
            eprintln!("{line}");
        }
    });
    let client = reqwest::Client::new();
    let read = |route: &str| {
        client
            .get(format!("{address}{route}"))
            .header("x-seikika-user", "ada")
    };
    wait_for_catalog_count(read("/x/port/v1/blueprints"), Some("blueprints"), 3).await;
    // Blueprint records may become visible before all the entity records are published.
    wait_for_catalog_count(
        read("/x/backstage/api/catalog/entities?filter=kind=component"),
        None,
        3,
    )
    .await;

    let run = |action: &str, tenant: &str| {
        let mut c = cfg();
        c.args([
            "run",
            action,
            "--url",
            &address,
            "--as",
            "user:ada",
            "--input",
            "environment=staging",
            "-o",
            "json",
            "--entity",
        ])
        .arg(format!("portentity:{tenant}/service/billing"));
        c
    };
    for tenant in ["acme", "globex"] {
        let name = format!("deploy-{tenant}");
        let accepted = tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let preview = cli_value(&mut run(&name, tenant)).await;
                if snapshot_settling(&preview) {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
                let preview = preview.unwrap_or_else(|issue| panic!("{issue}"));
                let confirmation = preview["confirm_token"].as_str().expect("confirmation");
                let output = cli_value(run(&name, tenant).args(["--confirm", confirmation])).await;
                if snapshot_settling(&output) {
                    // The snapshot fence refused acceptance. Preview the published state again.
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
                break output.unwrap_or_else(|issue| panic!("{issue}"));
            }
        })
        .await
        .unwrap();
        let run_id = accepted["id"].as_str().expect("accepted run ID");
        let output = tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let result = cli_value(cfg().args([
                    "run", "--url", &address, "--as", "user:ada", "-o", "json", "--verify", run_id,
                    "--wait",
                ]))
                .await;
                if !snapshot_settling(&result) {
                    break result.unwrap_or_else(|issue| panic!("{issue}"));
                }
                // Publication of the tracked run can briefly fence verification too.
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await
        .expect("timed out verifying the accepted Port run");
        assert_eq!(output["state"], "succeeded", "{output}");
        assert_eq!(output["outputs"]["portRunId"], "r-123");
        assert_eq!(
            output["outputs"]["tracks"]["externalId"],
            format!("port:{tenant}/r-123")
        );
    }
    assert_eq!(acme.submits.load(Ordering::SeqCst), 1);
    assert_eq!(globex.submits.load(Ordering::SeqCst), 1);
    #[cfg(unix)]
    {
        // Let the serve runtime stop and reap its supervised children.
        let status = Command::new("kill")
            .arg("-TERM")
            .arg(server.id().unwrap().to_string())
            .status()
            .await
            .unwrap();
        assert!(status.success());
        tokio::time::timeout(Duration::from_secs(10), server.wait())
            .await
            .unwrap()
            .unwrap();
    }
    #[cfg(not(unix))]
    server.kill().await.unwrap();
    log.abort();
}

async fn wait_for_catalog_count(
    request: reqwest::RequestBuilder,
    field: Option<&str>,
    count: usize,
) {
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let response = request.try_clone().unwrap().send().await.unwrap();
            match response.status().as_u16() {
                200 => {
                    let body = response.json::<Value>().await.unwrap();
                    let rows = field.map_or(&body, |name| &body[name]);
                    if rows.as_array().expect("catalog result array").len() == count {
                        return;
                    }
                }
                409 | 503 => {} // Snapshot publication or surface startup is still in progress.
                status => panic!("catalog surface returned HTTP {status}"),
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("catalog surface did not publish {count} expected rows"));
}

fn snapshot_settling(result: &Result<Value, String>) -> bool {
    result
        .as_ref()
        .is_err_and(|issue| issue.contains("503 snapshot-not-ready:"))
}

async fn cli_json(command: &mut Command) -> Value {
    cli_value(command)
        .await
        .unwrap_or_else(|issue| panic!("{issue}"))
}

async fn cli_value(command: &mut Command) -> Result<Value, String> {
    let result = tokio::time::timeout(Duration::from_secs(45), command.kill_on_drop(true).output())
        .await
        .unwrap()
        .unwrap();
    let output = String::from_utf8(result.stdout).unwrap();
    let errors = String::from_utf8(result.stderr).unwrap();
    for secret in [CANARY, GLOBEX_SECRET, TOKEN, GLOBEX_TOKEN] {
        assert!(!output.contains(secret) && !errors.contains(secret));
    }
    if !result.status.success() {
        return Err(format!("{errors}\n{output}"));
    }
    serde_json::from_str(&output).map_err(|error| format!("{error}: {output}"))
}

#[tokio::test]
async fn two_connector_processes_racing_for_one_run_submit_at_most_once() {
    let (url, api) = Api::start().await;
    let journal = tempfile::tempdir().unwrap();
    let mut first = Connector::start(&url, journal.path()).await;
    let mut second = Connector::start(&url, journal.path()).await;
    let run = confirmed(&mut first, preview()).await;
    let ((_, one), (_, two)) = tokio::join!(first.command(run.clone()), second.command(run));
    assert!(
        one["status"] == "succeeded" || two["status"] == "succeeded",
        "{one} {two}"
    );
    assert_eq!(api.submits.load(Ordering::SeqCst), 1);
}
