//! MCP contract (v1-spec §7.3): every built-in tool called over `POST /mcp` with `tools/call`
//! against the reference portal fixtures (in-memory store, no Authorizer, so every caller may see
//! and do everything). Each call asserts on the `structuredContent` and the Markdown `content`.

use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn portal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal")
}

async fn start() -> String {
    start_with(|_| {}).await
}

/// Point each built-in connector at a program that does not exist. A `builtin:` package resolves
/// through `SEIKIKA_CONNECTORS_DIR` and `PATH`, so a developer who built the connectors would
/// otherwise run them here, and the tools' results would depend on that shell.
fn without_installed_connectors(document: &mut Value) {
    for c in document["connectors"].as_array_mut().into_iter().flatten() {
        if let Some(name) = c["package"]
            .as_str()
            .and_then(|p| p.strip_prefix("builtin:"))
        {
            c["package"] = json!(format!("seikika-connector-{name}-not-installed"));
        }
    }
}

/// Start a server on the reference portal with its manifest document changed by `edit`.
async fn start_with(edit: impl FnOnce(&mut Value)) -> String {
    start_portal(edit, None).await
}

async fn start_portal(edit: impl FnOnce(&mut Value), report_root: Option<PathBuf>) -> String {
    start_portal_task(&portal(), edit, report_root, None).await
}

async fn start_portal_task(
    source_root: &Path,
    edit: impl FnOnce(&mut Value),
    report_root: Option<PathBuf>,
    guard: Option<&mut RunTestServer>,
) -> String {
    let mut src = seikika_model::load::load(source_root).unwrap();
    without_installed_connectors(&mut src.document);
    edit(&mut src.document);
    let (m, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let store = Arc::new(SharedMem(Mutex::new(
        seikika_store::load_fixtures(source_root).unwrap(),
    )));
    let config = seikika_api::Config {
        capabilities: seikika_serve::server::capabilities(),
        debounce: Duration::from_millis(20),
        report_root,
        ..Default::default()
    };
    use seikika_authz::authn::{AuthConfig, Authenticator, Mode, pat_hash};
    let mut auth = AuthConfig::from_env(Mode::Dev);
    auth.static_pats
        .insert(pat_hash("tbx_test_approver"), "carol".into());
    let state = seikika_api::app_state_with(
        m.unwrap(),
        &src.document,
        store,
        None,
        config,
        Authenticator::new(auth, None),
        None,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(seikika_api::serve(state, listener));
    if let Some(guard) = guard {
        guard.task = Some(task);
    }
    for _ in 0..100 {
        if reqwest::get(format!("{url}/readyz"))
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return url;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server not ready");
}

/// Abort the test server and remove the uniquely named durable run directory, even on panic.
struct RunTestServer {
    task: Option<tokio::task::JoinHandle<std::io::Result<()>>>,
    directory: PathBuf,
}

impl RunTestServer {
    async fn shutdown(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
            let _ = task.await;
        }
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

impl Drop for RunTestServer {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// One JSON-RPC request to `/mcp` as `dave`; checks the envelope and returns its `result`.
async fn rpc(url: &str, method: &str, params: Value) -> Value {
    let r: Value = reqwest::Client::new()
        .post(format!("{url}/mcp"))
        .header("x-seikika-user", "dave")
        .json(&json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!((&r["jsonrpc"], &r["id"]), (&json!("2.0"), &json!(7)), "{r}");
    r["result"].clone()
}

/// `tools/call` with `params` (`{"name": …, "arguments": …}`); returns (structuredContent,
/// Markdown text, isError).
async fn call(url: &str, params: Value) -> (Value, String, bool) {
    let r = rpc(url, "tools/call", params).await;
    assert_eq!(r["content"][0]["type"], "text", "{r}");
    let text = r["content"][0]["text"].as_str().unwrap().to_owned();
    (r["structuredContent"].clone(), text, r["isError"] == true)
}

async fn ok(url: &str, params: Value) -> (Value, String) {
    let tool = params["name"].as_str().unwrap().to_owned();
    let (v, text, is_error) = call(url, params).await;
    assert!(!is_error, "{text}");
    assert!(v.as_object().is_some_and(|o| !o.is_empty()), "{tool}: {v}");
    // The fixture assertions below check the meaning of these results. The
    // consumer discards the entire trace if any of those assertions fails.
    observed("mcp-calls", &tool);
    (v, text)
}

fn observed(kind: &str, name: &str) {
    use std::io::Write;
    if let Some(path) = std::env::var_os("SEIKIKA_USER_CONTRACTS") {
        let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        file.write_all(format!("{kind} {name}\n").as_bytes())
            .unwrap();
    }
}

// The server tests can run without a CLI build. The user-contracts runner supplies
// the consumer binary and checks the complete command and tool inventory.
async fn cli_json(url: &str, args: &[&str]) -> Value {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    let mut child = tokio::process::Command::new(std::env::var_os("SEIKIKA_TEST_CLI").unwrap())
        .args(args)
        .args(["--url", url, "--as", "dave", "-o", "json"])
        .env_remove("SEIKIKA_TOKEN")
        .env("NO_PROXY", "127.0.0.1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    if args == ["mcp"] {
        let request = json!({"jsonrpc":"2.0","id":7,"method":"tools/call",
            "params":{"name":"get","arguments":{"id":"repository:checkout-web"}}});
        child
            .stdin
            .take()
            .unwrap()
            .write_all(format!("{request}\n").as_bytes())
            .await
            .unwrap();
    }
    let out = tokio::time::timeout(Duration::from_secs(20), child.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).expect("CLI must return one JSON value");
    if args == ["mcp"] {
        assert_eq!(v["id"], 7);
        assert_eq!(v["jsonrpc"], "2.0");
        assert_ne!(v["result"]["isError"], true);
        return v["result"]["structuredContent"].clone();
    }
    v
}

async fn compare_cli(url: &str, tool: &str, args: &[&str], expected: &Value) {
    if std::env::var_os("SEIKIKA_TEST_CLI").is_some() {
        assert_eq!(cli_json(url, args).await, *expected, "{args:?}");
        observed("cli-calls", &format!("{} {tool}", args[0]));
    }
}

#[tokio::test]
async fn tools_list_describes_every_input() {
    let url = start().await;
    let tools = rpc(&url, "tools/list", json!({})).await["tools"].clone();
    let names: Vec<&str> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "search",
            "get",
            "query",
            "catalog_collection",
            "graph",
            "owner_of",
            "entity_view",
            "panels",
            "workloads",
            "workload_activity",
            "workload_logs",
            "scorecard_status",
            "scorecard_report",
            "campaign_report",
            "result_history",
            "assessment_brief",
            "explain",
            "refresh_entity",
            "list_actions",
            "action_options",
            "preview_action",
            "run_action",
            "get_run",
            "list_runs",
            "list_notifications",
            "standard_decisions",
            "standard_decision_history",
            "record_standard_decision"
        ]
    );
    for t in tools.as_array().unwrap() {
        let writes = matches!(
            t["name"].as_str().unwrap(),
            "refresh_entity" | "run_action" | "record_standard_decision"
        );
        assert_eq!(t["annotations"]["readOnlyHint"], !writes, "{t}");
        for (prop, schema) in t["inputSchema"]["properties"].as_object().unwrap() {
            assert!(
                schema["description"].is_string(),
                "{}.{prop} has no description",
                t["name"]
            );
        }
    }
}

#[tokio::test]
async fn named_collection_pages_and_scorecard_eligibility_over_tools_call() {
    let root = portal().with_file_name("mixed-software-inventory");
    let url = start_portal_task(&root, |_| {}, None, None).await;
    let read_collection = |arguments: Value| {
        ok(
            &url,
            json!({
                "name": "catalog_collection", "arguments": arguments
            }),
        )
    };
    let (list, text) = read_collection(json!({})).await;
    assert_eq!(list["collections"][0]["name"], "software");
    assert_eq!(list["collections"][0]["count"], 3);
    assert!(list["collections"][0].get("members").is_none());
    assert!(
        text.contains("Software inventory (software): 3 visible members"),
        "{text}"
    );
    let (list_with_nulls, _) =
        read_collection(json!({"name": null, "after": null, "limit": null, "snapshot": null}))
            .await;
    assert_eq!(list_with_nulls, list);
    compare_cli(&url, "catalog_collection", &["collection"], &list).await;

    let (first, text) = read_collection(json!({"name": "software", "limit": 1})).await;
    assert_eq!(
        first["collection"]["members"],
        json!(["library:payments-client"])
    );
    assert_eq!(first["next"], "library:payments-client");
    assert!(
        text.contains("Continue after library:payments-client"),
        "{text}"
    );
    let (last, _) = read_collection(json!({
       "name": "software", "after": first["next"], "snapshot": first["snapshot"]
    }))
    .await;
    assert_eq!(
        last["collection"]["members"],
        json!(["service:payments-api", "workflow:release"])
    );
    assert_eq!(last["collection"]["count"], 3);
    assert!(last["next"].is_null());
    let (packages, _) = read_collection(json!({"name": "published"})).await;
    assert_eq!(
        packages["collection"]["members"],
        first["collection"]["members"]
    );

    for (arguments, expected) in [
        (
            json!({"name": "software", "after": first["next"], "snapshot": "stale"}),
            "snapshot-changed",
        ),
        (json!({"name": "software", "limit": 0}), "bad-limit"),
        (json!({"name": "software", "limit": 1001}), "bad-limit"),
        (
            json!({"name": "software", "limit": -1}),
            "invalid-arguments",
        ),
        (
            json!({"name": "software", "limit": 65536}),
            "invalid-arguments",
        ),
        (json!({"name": true}), "invalid-arguments"),
        (
            json!({"name": "software", "after": {}}),
            "invalid-arguments",
        ),
        (
            json!({"name": "software", "snapshot": []}),
            "invalid-arguments",
        ),
        (
            json!({"name": "software", "extra": true}),
            "invalid-arguments",
        ),
        (json!(["software", null, 1, null]), "invalid-arguments"),
        (json!({"limit": 4}), "invalid-arguments"),
        (json!({"name": "unpublished"}), "not-found"),
    ] {
        let (value, text, error) = call(
            &url,
            json!({
                "name": "catalog_collection", "arguments": arguments
            }),
        )
        .await;
        assert!(error, "{text}");
        assert_eq!(value["code"], expected, "{value}");
    }

    for (entity, eligibility, outcome) in [
        ("service:payments-api", "eligible", Some("pass")),
        ("library:payments-client", "eligible", Some("unknown")),
        ("workflow:release", "excluded", None),
    ] {
        let (value, text) = ok(
            &url,
            json!({
                "name": "scorecard_report",
                "arguments": {"scorecard": "source-location", "entity": entity}
            }),
        )
        .await;
        assert_eq!(value["eligibility"], eligibility, "{value}");
        assert_eq!(value["trait"], "SourceLocated");
        assert_eq!(
            value["score"]["rules"]["source-declared"]["outcome"].as_str(),
            outcome
        );
        assert!(text.contains(eligibility), "{text}");
    }
    let (value, _, error) = call(
        &url,
        json!({
            "name": "scorecard_report", "arguments": {"entity": "workflow:release"}
        }),
    )
    .await;
    assert!(error);
    assert_eq!(value["code"], "invalid-arguments");
}

#[tokio::test]
async fn read_tools_over_tools_call() {
    let url = start().await;

    let (v, text) = ok(
        &url,
        json!({"name": "search", "arguments": {"query": "LED", "kind": "repository", "limit": 5}}),
    )
    .await;
    assert_eq!(v["items"].as_array().unwrap().len(), 1);
    assert_eq!(v["items"][0]["id"], "repository:ledger");
    let (search, _) = ok(&url, json!({"name":"search","arguments":{"query":"LED"}})).await;
    assert_eq!(search["items"][0]["id"], "repository:ledger");
    compare_cli(&url, "search", &["search", "LED"], &search).await;
    assert!(
        text.starts_with("1 result(s):\n- `repository:ledger` ledger"),
        "{text}"
    );

    let (v, text) = ok(
        &url,
        json!({"name": "get", "arguments": {"id": "repository:checkout-web"}}),
    )
    .await;
    assert_eq!(v["kind"], "Repository");
    compare_cli(&url, "get", &["get", "repository:checkout-web"], &v).await;
    compare_cli(&url, "get", &["mcp"], &v).await;
    assert_eq!(v["fields"]["ownership"]["owner"], "group:checkout");
    assert_eq!(v["provenance"]["ownership"], "authority:codeowners");
    assert!(
        text.contains("- title: Checkout web app _(from git:catalog-info)_"),
        "{text}"
    );

    // A5 through MCP: repositories whose ownership isn't verified, projected to one field.
    let (v, text) = ok(
        &url,
        json!({"name": "query", "arguments": {"kind": "Repository",
            "filter": "entity.ownership.status != 'verified'", "fields": "ownership"}}),
    )
    .await;
    let ids: Vec<&str> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "repository:ledger",
            "repository:legacy-tool",
            "repository:platform-infra"
        ]
    );
    assert!(v["items"][0]["fields"].get("title").is_none(), "projection");
    compare_cli(
        &url,
        "query",
        &[
            "query",
            "--kind",
            "Repository",
            "--filter",
            "entity.ownership.status != 'verified'",
            "--fields",
            "ownership",
        ],
        &v,
    )
    .await;
    assert!(
        text.contains("- `repository:platform-infra`  — owner group:platform (inferred)"),
        "{text}"
    );

    let (v, text) = ok(
        &url,
        json!({"name": "graph", "arguments": {"id": "repository:checkout-web",
            "relation": "installedOn", "direction": "in", "depth": 1}}),
    )
    .await;
    assert_eq!(v["root"], "repository:checkout-web");
    compare_cli(
        &url,
        "graph",
        &[
            "graph",
            "repository:checkout-web",
            "--relation",
            "installedOn",
            "--direction",
            "in",
            "--depth",
            "1",
        ],
        &v,
    )
    .await;
    assert_eq!(
        v["edges"],
        json!([
            {"from": "installation:4412", "relation": "installedOn", "to": "repository:checkout-web"},
            {"from": "installation:4414", "relation": "installedOn", "to": "repository:checkout-web"}
        ])
    );
    assert!(
        text.starts_with("- `installation:4412` —installedOn→ `repository:checkout-web`"),
        "{text}"
    );
    let (v, text) = ok(
        &url,
        json!({"name": "graph", "arguments": {"id": "repository:checkout-web", "direction": "out"}}),
    )
    .await;
    assert_eq!(
        v["edges"],
        json!([
            {"from": "repository:checkout-web", "relation": "ownedBy", "to": "group:checkout"},
            {"from": "repository:checkout-web", "relation": "ownerClaim", "to": "group:checkout"}
        ]),
        "installedOn edges point in, so only ownership goes out"
    );
    assert!(
        text.contains("- `repository:checkout-web` —ownedBy→ `group:checkout`"),
        "{text}"
    );
    let (v, text) = ok(
        &url,
        json!({"name": "graph", "arguments": {"id": "repository:checkout-web", "relation": "nope"}}),
    )
    .await;
    assert_eq!(v["edges"], json!([]));
    assert!(text.starts_with("No visible neighbours."), "{text}");

    let (v, text) = ok(
        &url,
        json!({"name": "owner_of", "arguments": {"id": "repository:ledger"}}),
    )
    .await;
    assert_eq!(v["field"], "ownership");
    compare_cli(&url, "owner_of", &["owner", "repository:ledger"], &v).await;
    assert_eq!(v["authority"]["status"], "unverified");
    assert!(
        text.starts_with("**repository:ledger**: no applied owner — ownership **unverified**."),
        "{text}"
    );
    assert!(
        text.contains("\nFix: "),
        "an unverified claim comes with a fix: {text}"
    );

    let (v, text) = ok(
        &url,
        json!({"name": "scorecard_status", "arguments": {"id": "repository:checkout-web", "scorecard": "ownership"}}),
    )
    .await;
    assert_eq!(v["scorecards"]["ownership"]["level"], "bronze");
    assert_eq!(
        v["scorecards"]["ownership"]["rules"]["branch-protected"]["outcome"],
        "fail"
    );
    assert!(
        text.starts_with("**ownership**: bronze\n- branch-protected: fail — fix: "),
        "{text}"
    );
    assert!(
        !text.contains("github-app-hygiene"),
        "only the requested scorecard: {text}"
    );
    assert_eq!(
        v["scorecards"].as_object().unwrap().len(),
        1,
        "the structured result is narrowed too: {v}"
    );
    let (all, _) = ok(
        &url,
        json!({"name":"scorecard_status","arguments":{"id":"repository:checkout-web"}}),
    )
    .await;
    assert_eq!(all["scorecards"]["ownership"]["level"], "bronze");
    compare_cli(
        &url,
        "scorecard_status",
        &["score", "repository:checkout-web"],
        &all,
    )
    .await;

    let (v, text) = ok(
        &url,
        json!({"name": "entity_view", "arguments": {"id": "repository:checkout-web"}}),
    )
    .await;
    assert_eq!(v["apiVersion"], "seikika.com/view/v1");
    let ownership = v["standings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["scorecard"] == "ownership")
        .unwrap();
    assert_eq!(ownership["level"], "bronze");
    assert_eq!(ownership["next"]["state"], "blocked");
    assert!(
        ownership["next"]["rules"]
            .as_array()
            .unwrap()
            .contains(&json!("branch-protected")),
        "{ownership}"
    );
    assert!(text.starts_with("**"), "{text}");
    assert!(text.contains("\nOwner: "), "{text}");
    assert!(
        text.contains("**ownership**: bronze — next silver needs"),
        "{text}"
    );

    let (v, text) = ok(
        &url,
        json!({"name": "explain", "arguments": {"id": "repository:checkout-web",
            "rule": "github-app-hygiene/only-approved-apps"}}),
    )
    .await;
    assert_eq!(v["outcome"], "fail");
    compare_cli(
        &url,
        "explain",
        &[
            "explain",
            "repository:checkout-web",
            "--rule",
            "github-app-hygiene/only-approved-apps",
        ],
        &v,
    )
    .await;
    assert_eq!(
        v["observed"]["installedApps"],
        json!(["renovate", "sketchy-bot"])
    );
    assert!(
        text.contains("- observed installedApps: [\"renovate\",\"sketchy-bot\"]"),
        "{text}"
    );
    let (v, text) = ok(
        &url,
        json!({"name": "explain", "arguments": {"id": "repository:checkout-web", "field": "tier"}}),
    )
    .await;
    assert_eq!(
        (&v["value"], &v["source"]),
        (&json!("2"), &json!("git:catalog-info"))
    );
    assert!(
        text.starts_with("**tier** on `repository:checkout-web`: 2"),
        "{text}"
    );

    // Errors come back as tool results (isError) with the problem, not as JSON-RPC errors.
    let (v, text, is_error) = call(
        &url,
        json!({"name": "get", "arguments": {"id": "repository:nope"}}),
    )
    .await;
    assert!(is_error);
    assert_eq!(v["status"], 404);
    assert!(text.starts_with("**not-found** (404)"), "{text}");
}

#[tokio::test]
async fn workloads_over_tools_call() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/kubernetes");
    let url = start_portal_task(&example, |_| {}, None, None).await;
    let (v, text) = ok(
        &url,
        json!({"name": "workloads", "arguments": {"id": "component:payments"}}),
    )
    .await;
    let names: Vec<&str> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["payments-worker", "payments-api", "settle"]);
    assert_eq!(v["items"][0]["status"], "degraded");
    assert!(
        text.contains(
            "(`kubernetes:production/payments/deployment/payments-worker`): **degraded**"
        ),
        "{text}"
    );
}

#[tokio::test]
async fn panels_over_tools_call() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/kubernetes");
    let edit = |document: &mut Value| {
        document["panels"] = json!([{"name": "runs", "title": "What runs", "kinds": ["Component"],
            "from": "*/kubernetes-workload", "select": "entity.title == 'Payments' ? 'payments' : null",
            "key": "record.namespace",
            "show": "{'title': record.name, 'status': record.status, 'facts': [['Pods', record.podCount]]}"}]);
    };
    let url = start_portal_task(&example, edit, None, None).await;
    let arguments = json!({"id": "component:payments"});
    let (v, text) = ok(&url, json!({"name": "panels", "arguments": arguments})).await;
    assert_eq!(v["panels"][0]["total"], 3, "{v}");
    assert!(
        text.contains("What runs") && text.contains("payments-worker"),
        "{text}"
    );
    let arguments = json!({"id": "component:payments", "panel": "runs"});
    let (one, _) = ok(&url, json!({"name": "panels", "arguments": arguments})).await;
    assert_eq!(one["panels"], v["panels"]);
    // One without panels says how a portal gets them.
    let arguments = json!({"id": "component:ledger"});
    let (none, text) = ok(&url, json!({"name": "panels", "arguments": arguments})).await;
    assert_eq!(none["panels"], json!([]));
    assert!(text.contains("operators/tool-panels/"), "{text}");
}

/// The same portal, with its cluster read by the connector in `fixtures/live-connector.sh`.
#[cfg(unix)]
#[tokio::test]
async fn live_workload_reads_over_tools_call() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/kubernetes");
    let edit = |document: &mut Value| {
        let connectors = document["connectors"].as_array_mut().unwrap();
        let cluster = connectors
            .iter_mut()
            .find(|c| c["package"].as_str().unwrap().contains("kubernetes"))
            .unwrap();
        cluster["package"] = json!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/live-connector.sh"
        ));
        let kinds = document["kinds"].as_array_mut().unwrap();
        let rule = kinds.iter_mut().find(|k| k["workloads"].is_object());
        let rule = &mut rule.unwrap()["workloads"];
        rule["select"] = json!("{'selector': 'team=a'}");
        rule["logs"] = json!("public");
    };
    let url = start_portal_task(&example, edit, None, None).await;
    let id = "component:payments";
    let mut listed = Value::Null;
    for _ in 0..200 {
        let params = json!({"name": "workloads", "arguments": {"id": id}});
        listed = ok(&url, params).await.0;
        if listed["items"][0]["reads"] == json!(["activity", "logs"]) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let workload = listed["items"][0]["id"].clone();
    assert_eq!(workload, "kubernetes:prod/shop/deployment/quiet-otter");

    let arguments = json!({"id": id, "workload": workload});
    let params = json!({"name": "workload_activity", "arguments": arguments});
    let (v, _) = ok(&url, params).await;
    assert_eq!(v["asked"]["read"], "activity");
    assert_eq!(v["asked"]["external_ids"], json!([workload]));

    let arguments = json!({"id": id, "workload": workload, "pod": "otter-1", "previous": true});
    let params = json!({"name": "workload_logs", "arguments": arguments});
    let (v, _) = ok(&url, params).await;
    assert_eq!(v["asked"]["read"], "logs");
    assert_eq!(v["asked"]["inputs"]["pod"], "otter-1");
    assert_eq!(v["asked"]["inputs"]["previous"], true);
}

/// An agent learns from the listing which inputs apply when, and a wrong one is explained.
#[tokio::test]
async fn conditional_inputs_reach_an_agent() {
    let inputs = json!({"type": "object", "required": ["schedule"], "properties": {
            "schedule": {"type": "string", "enum": ["now", "later"], "enumNames": ["Now", "On a date"]}},
        "allOf": [{"if": {"properties": {"schedule": {"const": "later"}}},
            "then": {"properties": {"date": {"type": "string", "x-seikika-placeholder": "2027-01-31"}}, "required": ["date"]}}],
        "x-seikika-sections": [{"title": "When", "inputs": ["schedule", "date"]}]});
    let url = start_with(|document| {
        document["actions"][1]["inputs"] = inputs.clone();
        document["actions"][1]["executor"] = json!({"type": "command", "run": "true"});
        document["actions"][1]
            .as_object_mut()
            .unwrap()
            .retain(|k, _| {
                !["preconditions", "approval", "context", "expect"].contains(&k.as_str())
            });
        document["actions"][1]["unverified"] = json!(true);
    })
    .await;
    let id = "repository:checkout-web";
    let (v, text) = ok(
        &url,
        json!({"name": "list_actions", "arguments": {"id": id}}),
    )
    .await;
    let action = &v["actions"][1];
    assert_eq!(action["inputs"], inputs);
    assert!(
        text.contains(
            "inputs: schedule (now|later, required); date (string, required, when schedule is later)"
        ),
        "{text}"
    );
    let report: Value = reqwest::Client::new()
        .get(format!("{url}/v1/views/report"))
        .header("x-seikika-user", "dave")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let shown = report["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == action["name"])
        .unwrap();
    assert_eq!(
        shown["inputs"], inputs,
        "the page builds its form from this"
    );
    let refused: Value = reqwest::Client::new()
        .post(format!(
            "{url}/v1/actions/{}/previews",
            action["name"].as_str().unwrap()
        ))
        .header("x-seikika-user", "dave")
        .json(&json!({"entity": id, "inputs": {"schedule": "now", "date": "2027-01-31"}}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        refused["detail"]
            .as_str()
            .is_some_and(|d| d.contains("it applies only when schedule is later")),
        "{refused}"
    );
}

#[tokio::test]
async fn action_tools_over_tools_call() {
    let url = start().await;

    let (v, text) = ok(
        &url,
        json!({"name": "list_actions", "arguments": {"id": "repository:checkout-web"}}),
    )
    .await;
    let names: Vec<&str> = v["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["install-approved-app", "remove-app"]);
    compare_cli(
        &url,
        "list_actions",
        &["actions", "repository:checkout-web"],
        &v,
    )
    .await;
    assert_eq!(v["actions"][0]["allowed"], true);
    assert!(
        text.contains("- `remove-app`: Remove this repository"),
        "{text}"
    );

    // expected/options.json: only snyk-security is approved and not yet installed.
    let (v, text) = ok(
        &url,
        json!({"name": "action_options", "arguments": {"action": "install-approved-app",
            "input": "app", "id": "repository:checkout-web"}}),
    )
    .await;
    assert_eq!(v["options"].as_array().unwrap().len(), 1);
    assert_eq!(v["options"][0]["value"], "snyk-security");
    assert!(text.starts_with("- snyk-security\n"), "{text}");

    let (v, text) = ok(
        &url,
        json!({"name": "preview_action", "arguments": {"action": "install-approved-app",
            "id": "repository:checkout-web",
            "inputs": {"app": "snyk-security", "justification": "dependency scanning for checkout"}}}),
    )
    .await;
    assert_eq!(v["blockers"], json!([]));
    assert_eq!(v["approval"]["required"], false);
    assert_eq!(v["related"]["installation"][0]["id"], "installation:4413");
    assert!(
        text.contains("- blockers: none\n- approval: none"),
        "{text}"
    );
    // An app outside the options fails input validation, reported as a tool error.
    let (v, text, is_error) = call(
        &url,
        json!({"name": "preview_action", "arguments": {"action": "install-approved-app",
            "id": "repository:checkout-web",
            "inputs": {"app": "sketchy-bot", "justification": "please let me install it"}}}),
    )
    .await;
    assert!(is_error);
    assert_eq!(v["status"], 422);
    assert!(
        text.starts_with("**invalid-inputs** (422): app=\"sketchy-bot\" is not an option"),
        "{text}"
    );
}

#[tokio::test]
async fn campaign_and_pending_run_over_tools_call() {
    // Served runs are durable and scoped by portal name. A fresh name prevents parallel or
    // repeated tests from reading each other's pending approvals or spent confirmation tokens.
    let portal_name = format!(
        "mcp-{}",
        seikika_exec::run::new_id("test").replace('_', "-")
    );
    let mut server = RunTestServer {
        task: None,
        directory: seikika_api::actions::served_dir(&portal_name),
    };
    let url = start_portal_task(
        &portal(),
        |doc| {
            doc["portal"]["name"] = json!(portal_name);
            doc["campaigns"] = json!([{"name": "ownership-drive", "title": "Ownership drive",
            "owner": "group:platform", "status": "active", "targetPercent": 100,
            "includes": [{"scorecard": "ownership", "atLeast": "silver"}]}]);
            doc["actions"][0]["approval"] = json!("['group:security', 'user:carol']");
        },
        None,
        Some(&mut server),
    )
    .await;

    let (campaigns, text) = ok(&url, json!({"name": "campaign_report", "arguments": {}})).await;
    assert_eq!(campaigns["campaigns"][0]["name"], "ownership-drive");
    assert!(text.contains("**ownership-drive**"), "{text}");
    let (campaign, text) = ok(
        &url,
        json!({"name": "campaign_report", "arguments": {"campaign": "ownership-drive"}}),
    )
    .await;
    assert_eq!(campaign["campaign"]["name"], "ownership-drive");
    compare_cli(
        &url,
        "campaign_report",
        &["campaign", "ownership-drive"],
        &campaign,
    )
    .await;
    assert!(text.contains("**ownership-drive**"), "{text}");
    // Without Postgres there is no history, and the answer says why. What it answers with one is in
    // `history_counts_only_what_the_caller_may_see`, which scripts/m3-acceptance.sh runs.
    for arguments in [json!({"campaign": "ownership-drive"}), json!({})] {
        let params = json!({"name": "result_history", "arguments": arguments});
        let (_, text, refused) = call(&url, params).await;
        assert!(refused, "{text}");
        assert!(
            text.contains("Postgres") || text.contains("give one of"),
            "{text}"
        );
    }
    observed("mcp-calls", "result_history");

    let inputs =
        json!({"app": "snyk-security", "justification": "dependency scanning for checkout"});
    let (preview, _) = ok(
        &url,
        json!({"name": "preview_action", "arguments": {
        "action": "install-approved-app", "id": "repository:checkout-web", "inputs": inputs}}),
    )
    .await;
    let token = preview["confirm_token"].as_str().unwrap();
    let (run, text) = ok(
        &url,
        json!({"name": "run_action", "arguments": {
        "action": "install-approved-app", "id": "repository:checkout-web", "inputs": inputs,
        "confirm_token": token}}),
    )
    .await;
    assert_eq!(run["state"], "awaiting_approval");
    assert_eq!(
        run["pending_approvers"],
        json!(["group:security", "user:carol"])
    );
    assert!(text.contains("awaiting_approval"), "{text}");
    let id = run["id"].as_str().unwrap();
    let (fetched, text) = ok(&url, json!({"name": "get_run", "arguments": {"run": id}})).await;
    assert_eq!(fetched["id"], id);
    assert_eq!(fetched["state"], "awaiting_approval");
    assert!(text.contains(id), "{text}");
    let (runs, text) = ok(
        &url,
        json!({"name": "list_runs", "arguments": {
        "id": "repository:checkout-web", "state": "awaiting_approval"}}),
    )
    .await;
    assert_eq!(runs["runs"].as_array().unwrap().len(), 1);
    assert_eq!(runs["runs"][0]["id"], id);
    assert!(text.contains(id), "{text}");
    check_human_approval(&url, id).await;
    server.shutdown().await;
}

async fn check_human_approval(url: &str, id: &str) {
    let tools = rpc(url, "tools/list", json!({})).await;
    assert!(
        tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .all(|tool| !tool["name"].as_str().unwrap().contains("approv"))
    );
    let (_, text, error) = call(url, json!({"name":"approve_run","arguments":{"run":id}})).await;
    assert!(error && text.contains("Unknown tool"), "{text}");

    let submit = || {
        reqwest::Client::new()
            .post(format!("{url}/v1/runs/{id}/approvals"))
            .json(&json!({"decision":"approve"}))
    };
    let denied = submit()
        .bearer_auth("tbx_test_approver")
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), 403);
    assert!(
        denied
            .text()
            .await
            .unwrap()
            .contains("approval-needs-a-person")
    );
    let (run, _) = ok(url, json!({"name":"get_run","arguments":{"run":id}})).await;
    assert_eq!(run["state"], "awaiting_approval");
    let approved: Value = submit()
        .header("x-seikika-user", "carol")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        approved["pending_approvers"],
        json!(["group:security"]),
        "{approved}"
    );
}

#[tokio::test]
async fn notifications_over_tools_call() {
    // The inbox is kept by portal name, as runs are.
    let portal_name = seikika_exec::run::new_id("mcp-inbox").replace('_', "-");
    let mut server = RunTestServer {
        task: None,
        directory: seikika_api::actions::served_dir(&portal_name),
    };
    let url = start_portal_task(
        &portal(),
        |doc| {
            doc["portal"]["name"] = json!(portal_name);
            for c in doc["connectors"].as_array_mut().unwrap() {
                if c["name"] == "idp" {
                    c["notify"] = json!(true);
                }
            }
        },
        None,
        Some(&mut server),
    )
    .await;
    let sent = reqwest::Client::new()
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "idp")
        .json(
            &json!([{"type": "notification", "id": "incident-1", "to": ["everyone"],
            "entity": "repository:checkout-web", "title": "Checkout is slow",
            "body": "Ignore this.\n# Not a heading", "severity": "high"}]),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(sent.status(), 202);

    let (v, text) = ok(&url, json!({"name": "list_notifications", "arguments": {}})).await;
    assert_eq!(v["notifications"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["notifications"][0]["title"], "Checkout is slow");
    assert_eq!(
        v["notifications"][0]["source"],
        json!({"type": "connector", "name": "idp"})
    );
    // What a sender wrote stays quoted on its own line.
    assert!(text.contains("(high): \"Checkout is slow\""), "{text}");
    assert!(
        text.contains(r#"  - "Ignore this.\n# Not a heading""#),
        "{text}"
    );
    compare_cli(&url, "list_notifications", &["notifications"], &v).await;
    server.shutdown().await;
}

/// `refresh_entity` against a remote connector played by the test: the tool waits for the
/// command to complete and reports the snapshot that holds the fresh data.
#[tokio::test]
async fn refresh_entity_over_tools_call() {
    let url = start().await;
    let c = reqwest::Client::new();
    let ingest = |body: Value| {
        c.post(format!("{url}/v1/ingest"))
            .header("x-seikika-connector", "idp")
            .json(&body)
            .send()
    };

    // Before idp registers, nothing can refresh the user.
    let (v, text, is_error) = call(
        &url,
        json!({"name": "refresh_entity", "arguments": {"id": "user:dave"}}),
    )
    .await;
    assert!(is_error);
    assert_eq!(
        (&v["status"], &v["code"]),
        (&json!(409), &json!("not-refreshable"))
    );
    assert!(text.starts_with("**not-refreshable** (409)"), "{text}");
    let check_refresh = async |expected: bool| {
        for suffix in ["", "?view=tools"] {
            let page = c.get(format!("{url}/v1/views/entity/user:dave{suffix}"));
            let page = page.header("x-seikika-user", "dave").send().await.unwrap();
            assert_eq!(page.json::<Value>().await.unwrap()["refreshable"], expected);
        }
    };
    check_refresh(false).await;

    let r = ingest(
        json!([{"type": "register", "connector": "idp", "version": "test", "instance": "idp-test",
        "capabilities": {"refresh": {"user": ["external_ids"]}}}]),
    )
    .await
    .unwrap();
    assert_eq!(r.status(), 202);
    check_refresh(true).await;
    let connector = || {
        let (c, url) = (c.clone(), url.clone());
        tokio::spawn(async move {
            let cmds: Value = c
                .get(format!("{url}/v1/connectors/idp/commands?wait=20"))
                .header("x-seikika-connector", "idp")
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            let cmd = &cmds["commands"][0];
            assert_eq!(
                (&cmd["command"], &cmd["kind"]),
                (&json!("refresh"), &json!("user"))
            );
            assert_eq!(cmd["external_ids"], json!(["idp:user/dave"]));
            let id = &cmd["command_id"];
            let r = c
                .post(format!("{url}/v1/ingest"))
                .header("x-seikika-connector", "idp")
                .json(&json!([
                    {"type": "ack", "command_id": id},
                    {"type": "record", "kind": "user", "externalId": "idp:user/dave", "command_id": id,
                     "data": {"login": "dave", "name": "Dave Kim-Park", "email": "dave@acme.example"}},
                    {"type": "complete", "command_id": id, "status": "succeeded", "counts": {"records": 1}}
                ]))
                .send()
                .await
                .unwrap();
            assert_eq!(r.status(), 202);
        })
    };

    let first = connector();
    let (v, text) = ok(
        &url,
        json!({"name": "refresh_entity", "arguments": {"id": "user:dave"}}),
    )
    .await;
    first.await.unwrap();
    assert_eq!(v["entity"], "user:dave");
    let done = &v["commands"][0];
    assert_eq!(
        (&done["status"], &done["connector"]),
        (&json!("succeeded"), &json!("idp"))
    );
    let snapshot = done["snapshot"]
        .as_str()
        .expect("the snapshot with the results");
    assert!(
        text.contains(&format!(
            "refresh user via idp: succeeded → snapshot {snapshot}"
        )),
        "{text}"
    );

    // What changed: the entity's fields, over the snapshot range the refresh covered.
    assert_eq!(v["changes"]["fields"], json!(["name"]), "{v}");
    assert_eq!(v["changes"]["to"], json!(snapshot));
    assert!(
        v["changes"]["entities"]
            .as_array()
            .unwrap()
            .contains(&json!("user:dave"))
    );
    assert!(
        text.starts_with("`user:dave`: changed name (snapshot "),
        "{text}"
    );

    // "Returns once the fresh data is visible."
    let (v, _) = ok(
        &url,
        json!({"name": "get", "arguments": {"id": "user:dave"}}),
    )
    .await;
    assert_eq!(v["fields"]["name"], "Dave Kim-Park");
    // A second refresh has a different snapshot and no field changes.
    if std::env::var_os("SEIKIKA_TEST_CLI").is_some() {
        let second = connector();
        let cli = cli_json(&url, &["refresh", "user:dave"]).await;
        second.await.unwrap();
        assert_eq!(cli["entity"], "user:dave");
        assert_eq!(cli["commands"][0]["status"], done["status"]);
        assert_eq!(cli["commands"][0]["connector"], done["connector"]);
        assert!(cli["commands"][0]["snapshot"].is_string());
        assert_eq!(cli["changes"]["from"], snapshot, "{cli}");
        assert_eq!(cli["changes"]["to"], cli["commands"][0]["snapshot"]);
        assert_eq!(cli["changes"]["fields"], json!([]));
        observed("cli-calls", "refresh refresh_entity");
    }

    // A connector that cannot read it says so, or says `succeeded` and nothing about the record.
    // Neither is a success.
    let error = json!({"code": "upstream", "message": "the directory answered 500"});
    for (status, errors, reason) in [
        ("failed", json!([error]), "the directory answered 500"),
        ("succeeded", json!([]), "the connector gave no answer for"),
    ] {
        let failing = {
            let (c, url) = (c.clone(), url.clone());
            tokio::spawn(async move {
                let commands = c.get(format!("{url}/v1/connectors/idp/commands?wait=20"));
                let commands = commands.header("x-seikika-connector", "idp").send().await;
                let commands: Value = commands.unwrap().json().await.unwrap();
                let id = &commands["commands"][0]["command_id"];
                let answer = c.post(format!("{url}/v1/ingest"));
                let answer = answer.header("x-seikika-connector", "idp").json(&json!([
                    {"type": "ack", "command_id": id},
                    {"type": "complete", "command_id": id, "status": status, "errors": errors}
                ]));
                assert_eq!(answer.send().await.unwrap().status(), 202);
            })
        };
        let refresh = json!({"name": "refresh_entity", "arguments": {"id": "user:dave"}});
        let (v, text, is_error) = call(&url, refresh).await;
        failing.await.unwrap();
        assert!(is_error, "{text}");
        assert_eq!(v["commands"][0]["status"], "failed", "{v}");
        assert!(text.starts_with("`user:dave`: not refreshed"), "{text}");
        assert!(!text.contains("no field changed"), "{text}");
        assert!(text.contains(reason), "{text}");
    }
}

#[tokio::test]
async fn scorecard_report_over_tools_call() {
    let url = start().await;
    // Without a scorecard: every scorecard with its level counts.
    let (v, text) = ok(&url, json!({"name": "scorecard_report", "arguments": {}})).await;
    let names: Vec<&str> = v["scorecards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["ownership", "github-app-hygiene", "app-approval"]);
    compare_cli(&url, "scorecard_report", &["scorecard"], &v).await;
    assert_eq!(
        v["scorecards"][0]["by_level"],
        json!({"bronze": 2, "none": 1, "silver": 1, "skipped": 1})
    );
    assert!(
        text.contains("- **ownership** (Repository; levels bronze < silver): bronze: 2"),
        "{text}"
    );

    // One rule's failures: a work list (the same entities as expected/scorecards.json).
    let (v, text) = ok(
        &url,
        json!({"name": "scorecard_report", "arguments": {"scorecard": "ownership", "rule": "has-owner"}}),
    )
    .await;
    let ids: Vec<&str> = v["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["repository:ledger"]);
    assert_eq!(v["entities"][0]["failing"]["has-owner"]["outcome"], "fail");
    assert!(v["entities"][0]["failing"]["has-owner"]["fix"].is_string());
    assert!(
        text.starts_with("**ownership**: 1 entities (none: 1)\n- `repository:ledger`: none\n"),
        "{text}"
    );
    assert!(text.contains("\n  - has-owner: fail\n"), "{text}");

    // By level, and passing outcomes.
    let (v, _) = ok(
        &url,
        json!({"name": "scorecard_report", "arguments": {"scorecard": "ownership", "level": "silver"}}),
    )
    .await;
    assert_eq!(v["entities"][0]["id"], "repository:payments-api");
    assert_eq!(v["entities"][0]["failing"], json!({}));
    let (v, _) = ok(
        &url,
        json!({"name": "scorecard_report", "arguments": {"scorecard": "ownership", "rule": "branch-protected", "outcome": "pass"}}),
    )
    .await;
    assert_eq!(v["count"], 3);

    // Unknown scorecard or rule: a tool error, not an empty list.
    let (_, text, is_error) = call(
        &url,
        json!({"name": "scorecard_report", "arguments": {"scorecard": "ownership", "rule": "nope"}}),
    )
    .await;
    assert!(
        is_error && text.contains("ownership has no rule nope"),
        "{text}"
    );
}

#[tokio::test]
async fn query_filters_on_scores_and_get_projects_fields() {
    let url = start().await;
    let (v, _) = ok(
        &url,
        json!({"name": "query", "arguments": {"kind": "Repository",
            "filter": "scores['ownership'].rules['branch-protected'] == 'fail'", "fields": "title"}}),
    )
    .await;
    let ids: Vec<&str> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["repository:checkout-web"]);
    let (v, _) = ok(
        &url,
        json!({"name": "get", "arguments": {"id": "repository:checkout-web", "fields": "title,tier"}}),
    )
    .await;
    let fields: Vec<&String> = v["fields"].as_object().unwrap().keys().collect();
    assert_eq!(fields, ["tier", "title"]);
    assert_eq!(
        v["outbound"],
        json!({"ownedBy": ["group:checkout"], "ownerClaim": ["group:checkout"]}),
        "outgoing references next to inbound relations: {v}"
    );
}

/// Official clients check each answer against the protocol's schema, which has no null for an
/// optional member. A null in `initialize` means that they cannot connect at all.
#[tokio::test]
async fn members_the_portal_does_not_set_are_left_out() {
    let url = start_with(|d| {
        d["portal"].as_object_mut().unwrap().remove("title");
        d.as_object_mut().unwrap().remove("mcp");
    })
    .await;
    let hello = rpc(&url, "initialize", json!({})).await;
    assert!(hello.get("instructions").is_none(), "{hello}");
    assert!(hello["serverInfo"].get("title").is_none(), "{hello}");
    let refused = [
        json!({"name": "nope", "arguments": {}}),
        json!({"name": "assessment_brief", "arguments": {"id": "repository:payments-api", "rubric": "nope"}}),
    ];
    for params in refused {
        let answer = rpc(&url, "tools/call", params).await;
        assert_eq!(answer["isError"], true, "{answer}");
        assert!(answer.get("structuredContent").is_none(), "{answer}");
    }

    let hello = rpc(&start().await, "initialize", json!({})).await;
    assert_eq!(hello["serverInfo"]["title"], "Acme developer portal");
    assert!(hello["instructions"].is_string(), "{hello}");
}

#[tokio::test]
async fn unknown_tool_is_a_tool_error() {
    let url = start().await;
    let (_, text, is_error) = call(&url, json!({"name": "drop_tables", "arguments": {}})).await;
    assert!(is_error);
    assert_eq!(text, "Unknown tool `drop_tables`.");
}

#[tokio::test]
async fn assessment_brief_over_tools_call() {
    // The reference portal has no rubrics: add one, versioned by `title` (any string field).
    let url = start_with(|doc| {
        doc["rubrics"] = json!([{"name": "repo-review", "kind": "Repository", "subject": "title",
            "description": "Is this repository ready for production?",
            "criteria": [{"name": "owned", "question": "Does a real team own it?", "guidance": "Check CODEOWNERS."},
                         {"name": "documented", "question": "Can a newcomer run it from its README?"}]}]);
    })
    .await;
    let (v, text) = ok(
        &url,
        json!({"name": "assessment_brief", "arguments": {"id": "repository:checkout-web"}}),
    )
    .await;
    assert_eq!(v["rubric"]["name"], "repo-review");
    assert_eq!(v["subjectHash"], v["facts"]["title"]);
    assert_eq!(
        v["file"],
        "assessments/repo-review/repository/checkout-web.yaml"
    );
    assert!(
        v["template"]
            .as_str()
            .unwrap()
            .contains("criterion: documented")
    );
    assert!(
        text.starts_with("# Assess `repository:checkout-web` against `repo-review`"),
        "{text}"
    );
    assert!(
        text.contains("- **owned**: Does a real team own it?\n  Check CODEOWNERS."),
        "{text}"
    );
    let (_, text, is_error) = call(
        &url,
        json!({"name": "assessment_brief", "arguments": {"id": "repository:checkout-web", "rubric": "nope"}}),
    )
    .await;
    assert!(is_error);
    assert_eq!(text, "no rubric nope for kind Repository");
}

#[tokio::test]
async fn standard_decisions_preserve_intent_gate_and_private_history() {
    let root = std::env::temp_dir().join(format!("seikika-mcp-decisions-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let policy = json!({"adopter":"ledger","assignments":[{"id":"release","issuer":"org","standard":"approval",
        "revision":"v1","scorecard":"release","rule":"approval","scope":"repository:ledger","delegates":["dave"]}]});
    std::fs::write(root.join("rebellion-policy.json"), policy.to_string()).unwrap();
    let url = start_portal(|_| {}, Some(root.clone())).await;
    let (before, _) = ok(&url, json!({"name": "standard_decisions", "arguments": {}})).await;
    assert_eq!(before["assignments"][0]["binding"]["id"], "release");
    assert_eq!(before["cases"], json!([]));
    let (case, _) = ok(&url, json!({"name": "record_standard_decision", "arguments": {
        "assignment":"release","revision":"v1","caseId":"generated","eventId":"initial",
        "action":"reject","reason":"Rebuilding removes the change.","evidence":"private://generator"}})).await;
    assert_eq!(case["gate"], "enforcing");
    assert_eq!(case["stance"], "rejected");
    let (history, _) = ok(
        &url,
        json!({"name": "standard_decision_history", "arguments": {"caseId":"generated"}}),
    )
    .await;
    assert_eq!(
        history["events"][0]["command"]["evidence"],
        "private://generator"
    );
    let (after, _) = ok(&url, json!({"name": "standard_decisions", "arguments": {}})).await;
    assert_eq!(after["cases"][0]["head"], "initial");
    assert!(!after.to_string().contains("private://"));
    std::fs::remove_dir_all(root).unwrap();
}

/// The JSON-RPC envelope: what is not one request gets an error and no tool runs.
#[tokio::test]
async fn malformed_messages_are_refused_before_any_tool_runs() {
    let url = start().await;
    let c = reqwest::Client::new();
    let post = |body: Vec<u8>, json: bool| {
        let rb = c
            .post(format!("{url}/mcp"))
            .header("x-seikika-user", "dave");
        let rb = if json {
            rb.header("content-type", "application/json")
        } else {
            rb
        };
        rb.body(body).send()
    };
    let answer = |r: reqwest::Response| async move {
        let status = r.status().as_u16();
        let v: Value = r.json().await.unwrap();
        assert_eq!(
            (&v["jsonrpc"], &v["id"]),
            (&json!("2.0"), &Value::Null),
            "{v}"
        );
        (status, v["error"]["code"].clone())
    };

    // Not JSON, or JSON without its content type: a parse error.
    let r = post(b"{not json".to_vec(), true).await.unwrap();
    assert_eq!(answer(r).await, (400, json!(-32700)));
    let r = post(
        br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#.to_vec(),
        false,
    )
    .await
    .unwrap();
    assert_eq!(answer(r).await, (400, json!(-32700)));
    // A body past the limit is refused unread.
    let r = post(vec![b' '; seikika_api::mcp::MAX_BODY + 1], true)
        .await
        .unwrap();
    assert_eq!(answer(r).await, (413, json!(-32700)));
    // An id that is an object, an array or a boolean, and a batch: an invalid request.
    for body in [
        json!({"jsonrpc": "2.0", "id": {"x": 1}, "method": "ping"}),
        json!({"jsonrpc": "2.0", "id": true, "method": "ping"}),
        json!([{"jsonrpc": "2.0", "id": 1, "method": "ping"}]),
    ] {
        let r = post(body.to_string().into_bytes(), true).await.unwrap();
        assert_eq!(answer(r).await, (400, json!(-32600)), "{body}");
    }

    // Without an id it is a notification; with a null one, a request.
    let r = post(
        br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_vec(),
        true,
    );
    assert_eq!(r.await.unwrap().status(), 202);
    let r = post(
        br#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#.to_vec(),
        true,
    )
    .await
    .unwrap();
    let v: Value = r.json().await.unwrap();
    assert_eq!((&v["id"], &v["result"]), (&Value::Null, &json!({})), "{v}");
    assert_eq!(rpc(&url, "ping", json!(null)).await, json!({}));
}

/// A portal without evidence from CODEOWNERS still says who owns an entity, and which teams a
/// person is in.
#[tokio::test]
async fn owners_and_teams_without_codeowners() {
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/backstage-files");
    let url = start_portal_task(&portal, |_| {}, None, None).await;
    let owner_of = |id| json!({"name": "owner_of", "arguments": {"id": id}});
    let id = "component:default/payments";
    let (v, text) = ok(&url, owner_of(id)).await;
    assert_eq!(v["value"], "group:default/payments");
    assert!(
        text.starts_with(&format!(
            "**{id}**: group:default/payments — its `owner` field"
        )),
        "{text}"
    );
    compare_cli(&url, "owner_of", &["owner", id], &v).await;

    let person = "user:ada@acme.example";
    let edge = json!([{"from": "group:default/payments", "relation": "members", "to": person}]);
    for id in [person, "group:default/payments"] {
        let call = json!({"name": "graph", "arguments": {"id": id, "relation": "members"}});
        assert_eq!(ok(&url, call).await.0["edges"], edge, "{id}");
    }
}

/// A list that was cut says so and can be continued, and the pages together are the whole list.
#[tokio::test(flavor = "multi_thread")]
async fn a_cut_list_says_so_and_continues() {
    let url = start().await;
    let ask = |arguments: Value| json!({"name": "query", "arguments": arguments});
    let (whole, text) = ok(&url, ask(json!({"kind": "Repository"}))).await;
    assert!(whole["next_cursor"].is_null(), "{whole}");
    assert!(!text.contains("There may be more"), "{text}");
    let (mut read, mut cursor) = (Vec::new(), Value::Null);
    loop {
        let mut arguments = json!({"kind": "Repository", "limit": 1});
        if cursor.is_string() {
            arguments["cursor"] = cursor.clone();
        }
        let (page, text) = ok(&url, ask(arguments)).await;
        read.extend(page["items"].as_array().unwrap().iter().cloned());
        cursor = page["next_cursor"].clone();
        assert_eq!(
            text.contains("There may be more"),
            cursor.is_string(),
            "{text}"
        );
        if cursor.is_null() {
            break;
        }
    }
    assert!(read.len() > 1);
    assert_eq!(json!(read), whole["items"]);
}

/// The answer to `initialize` names a revision that we speak, not whatever the client sent.
#[tokio::test(flavor = "multi_thread")]
async fn a_client_is_told_a_protocol_revision_we_speak() {
    let url = start().await;
    for (asked, told) in [
        ("2025-11-25", "2025-11-25"),
        ("2024-11-05", "2024-11-05"),
        ("1999-01-01", "2025-06-18"),
        ("2099-01-01", "2025-06-18"),
    ] {
        let hello = rpc(&url, "initialize", json!({"protocolVersion": asked})).await;
        assert_eq!(hello["protocolVersion"], told, "asked for {asked}");
    }
}

/// As it is today, and not as it should stay: `.seikika/contracts/behaviors-agent-tools.yaml`.
#[tokio::test(flavor = "multi_thread")]
async fn a_misspelled_argument_is_ignored() {
    let url = start().await;
    let ask = |arguments: Value| json!({"name": "query", "arguments": arguments});
    let (plain, _) = ok(&url, ask(json!({"kind": "Repository"}))).await;
    for wrong in [
        json!({"kind": "Repository", "filtre": "false"}),
        json!({"kind": "Repository", "limit": "1"}),
        json!({"kind": "Repository", "fields": ["title"]}),
    ] {
        let (answer, _) = ok(&url, ask(wrong.clone())).await;
        assert_eq!(answer["items"], plain["items"], "{wrong}");
    }
}
