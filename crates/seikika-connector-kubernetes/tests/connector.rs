//! The connector binary over stdio against a stand-in API server (`common/mock.rs`) that serves
//! what a real cluster returned: reads, refreshes, failures, what it never reports, and the
//! conformance kit.

mod common;

use common::identity::{self, ACCESS_TOKEN, CANARY, POD_TOKEN};
use common::mock::{self, Cluster, Shared, TOKEN};
use serde_json::{Value, json};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

const BIN: &str = env!("CARGO_BIN_EXE_seikika-connector-kubernetes");
const KIND: &str = "kubernetes-workload";

struct Conn {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    /// Every line the connector wrote, to look for what it must not say.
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
            child,
            stdin,
            lines,
            seen: vec![],
            next: 0,
        };
        let register = c.read().await.expect("register");
        c.send(json!({"type": "welcome", "protocol": "v1", "seikika": "test", "features": []}))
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
            if m["type"] != "ack" {
                out.push(m);
            }
            if done {
                return out;
            }
        }
        panic!("no complete for {id}: {out:?}");
    }

    async fn resync(&mut self) -> Vec<Value> {
        self.command(json!({"command": "resync", "kinds": [KIND]}))
            .await
    }

    async fn refresh(&mut self, ids: &[&str]) -> Vec<Value> {
        self.command(json!({"command": "refresh", "kind": KIND, "external_ids": ids}))
            .await
    }

    async fn live(&mut self, id: &str, read: &str, inputs: Value) -> Vec<Value> {
        self.command(
            json!({"command": "read", "kind": KIND, "external_ids": [id], "read": read,
                            "inputs": inputs}),
        )
        .await
    }
}

/// What a live read answered, after a check that it stored nothing.
fn answer(msgs: &[Value]) -> &Value {
    assert!(records(msgs).is_empty(), "{msgs:?}");
    let end = msgs.last().unwrap();
    assert_eq!(end["status"], "succeeded", "{end}");
    &end["outputs"]
}

fn config(url: &str) -> Value {
    json!({"cluster": "prod", "url": url, "token": TOKEN})
}

async fn cluster(edit: impl FnOnce(&mut Cluster)) -> (Shared, String) {
    let mut c = Cluster::recorded();
    edit(&mut c);
    let shared = Arc::new(Mutex::new(c));
    let url = mock::serve(shared.clone()).await;
    (shared, url)
}

fn records(msgs: &[Value]) -> Vec<&Value> {
    msgs.iter().filter(|m| m["type"] == "record").collect()
}

fn ids(msgs: &[Value]) -> Vec<&str> {
    let ids = records(msgs).into_iter().map(|r| &r["externalId"]);
    ids.map(|id| id.as_str().unwrap()).collect()
}

fn record<'a>(msgs: &'a [Value], id: &str) -> &'a Value {
    let found = records(msgs).into_iter().find(|r| r["externalId"] == id);
    &found.unwrap_or_else(|| panic!("no record {id}"))["data"]
}

fn closed(msgs: &[Value]) -> bool {
    msgs.iter().any(|m| m["type"] == "snapshot_complete")
}

/// The message a failed command ends with.
fn failure(msgs: &[Value]) -> &str {
    let end = msgs.last().unwrap();
    assert_eq!(end["status"], "failed", "{end}");
    end["errors"][0]["message"].as_str().unwrap()
}

const ALL: [&str; 6] = [
    "kubernetes:prod/payments/cronjob/settle",
    "kubernetes:prod/payments/deployment/payments-api",
    "kubernetes:prod/payments/deployment/payments-worker",
    "kubernetes:prod/platform/daemonset/node-agent",
    "kubernetes:prod/platform/deployment/ledger-export",
    "kubernetes:prod/platform/statefulset/ledger",
];

#[tokio::test]
async fn resync_reads_every_workload_with_what_is_in_front_of_it() {
    let (state, url) = cluster(|_| {}).await;
    let (mut c, register) = Conn::start(config(&url)).await;
    assert_eq!(
        register["capabilities"],
        json!({"refresh": {KIND: ["external_ids"]}, "resync": [KIND],
               "reads": {KIND: ["activity", "logs"]}})
    );
    let msgs = c.resync().await;
    assert_eq!(
        ids(&msgs),
        ALL,
        "replica sets, jobs and pods are not listed"
    );
    assert!(closed(&msgs));
    assert_eq!(msgs.last().unwrap()["status"], "succeeded");

    let api = record(&msgs, ALL[1]);
    assert_eq!(api["status"], "healthy");
    assert_eq!(api["podCount"], 2);
    assert_eq!(api["services"][0]["name"], "payments-api");
    assert_eq!(
        api["ingresses"][0]["addresses"],
        json!(["https://payments.example.com/v1"])
    );
    assert_eq!(api["autoscaler"]["max"], 4);
    let worker = record(&msgs, ALL[2]);
    assert_eq!(worker["status"], "degraded");
    assert_eq!(worker["problems"][0]["container"], "worker");
    let export = record(&msgs, ALL[4]).to_string();
    assert!(export.contains("CreateContainerConfigError"), "{export}");

    // Reading an unchanged cluster again gives identical records.
    let again = c.resync().await;
    for id in ALL {
        assert_eq!(record(&msgs, id), record(&again, id));
    }

    // It asks for the lists its role names, and only reads.
    let calls = state.lock().unwrap().calls.clone();
    assert!(calls.iter().all(|c| c.starts_with("GET ")), "{calls:?}");
    for never in [
        "secrets",
        "configmaps",
        "/log",
        "/exec",
        "/proxy",
        "events",
        "metrics",
    ] {
        assert!(!calls.iter().any(|c| c.contains(never)), "{never}");
    }
}

/// The recorded cluster holds `canary-` values where credentials end up: a literal environment
/// value, an annotation, a command, and the log line a crashed container left in its status.
#[tokio::test]
async fn what_a_container_was_given_or_printed_never_leaves_the_connector() {
    let recorded = include_str!("fixtures/k3s-1.34.1.json");
    for planted in [
        "canary-inline-env",
        "canary-annotation",
        "canary-log-line",
        "canary-probe-output",
    ] {
        assert!(
            recorded.contains(planted),
            "{planted} is not in the fixture"
        );
    }
    let (state, url) = cluster(|_| {}).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    c.resync().await;
    c.refresh(&ALL).await;
    for id in ALL {
        c.live(id, "activity", json!({})).await;
    }
    state.lock().unwrap().forbidden.insert("pods");
    c.resync().await;
    let Conn {
        mut child, seen, ..
    } = c;
    let mut said = String::new();
    child.kill().await.unwrap();
    let mut stderr = child.stderr.take().unwrap();
    stderr.read_to_string(&mut said).await.unwrap();
    said.push_str(&seen.join("\n"));
    assert!(!said.contains("canary"), "{said}");
}

#[tokio::test]
async fn activity_tells_what_containers_use_and_the_events_of_the_workload_alone() {
    let (_, url) = cluster(|_| {}).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c.live(ALL[1], "activity", json!({})).await;
    let api = answer(&msgs);
    assert_eq!(api["podCount"], 2);
    let container = &api["pods"][0]["containers"][0];
    assert_eq!(container["state"], "running");
    assert_eq!(container["cpuMillicores"]["request"], 10);
    assert!(container["cpuMillicores"]["used"].is_u64(), "{container}");
    assert!(container["cpuMillicores"]["limit"].is_null());
    assert_eq!(container["memoryBytes"]["limit"], 64 * 1024 * 1024);
    assert!(container["memoryBytes"]["used"].as_u64().unwrap() > 1024 * 1024);
    assert_eq!(api["missing"], json!({"events": null, "usage": null}));
    let events = api["events"].as_array().unwrap();
    let about = |kind: &str| {
        let mut of = events.iter().map(|e| e["object"].as_str().unwrap());
        of.any(|o| o.starts_with(kind))
    };
    for kind in [
        "Pod/",
        "ReplicaSet/",
        "Deployment/",
        "HorizontalPodAutoscaler/",
    ] {
        assert!(about(kind), "{kind}: {events:?}");
    }
    assert!(!api.to_string().contains("payments-worker"), "{api}");
    let times: Vec<&str> = events
        .iter()
        .map(|e| e["lastAt"].as_str().unwrap())
        .collect();
    assert!(times.is_sorted_by(|a, b| a >= b), "newest first: {times:?}");
    // The probe's output is for those who may read logs.
    let probe = |v: &Value| {
        let events = v["events"].as_array().unwrap().clone();
        let e = events.into_iter().find(|e| e["reason"] == "Unhealthy");
        let e = e.unwrap();
        (
            e["message"].as_str().unwrap().to_owned(),
            e["withheld"] == true,
        )
    };
    assert_eq!(probe(api), ("Liveness probe failed".to_owned(), true));
    let msgs = c.live(ALL[1], "activity", json!({"messages": "all"})).await;
    let (told, withheld) = probe(answer(&msgs));
    assert!(told.contains("canary-probe-output") && !withheld);

    // A cron job's events are those of its jobs and their pods too.
    let msgs = c.live(ALL[0], "activity", json!({})).await;
    assert!(answer(&msgs).to_string().contains("Job completed"));
    let gone = "kubernetes:prod/payments/deployment/gone";
    let msgs = c.live(gone, "activity", json!({})).await;
    assert_eq!(msgs[0]["type"], "not_found");
}

#[tokio::test]
async fn activity_without_events_or_metrics_says_which_and_why() {
    let (_, url) = cluster(|c| {
        c.forbidden.insert("events");
        c.objects.remove("podmetrics");
    })
    .await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c.live(ALL[1], "activity", json!({})).await;
    let api = answer(&msgs);
    assert_eq!(api["events"], json!([]));
    assert_eq!(
        api["missing"],
        json!({"events": "The connector's token may not read them.",
               "usage": "This cluster has no metrics server."})
    );
    let used = &api["pods"][0]["containers"][0]["memoryBytes"]["used"];
    assert!(used.is_null());
}

#[tokio::test]
async fn a_log_is_read_only_for_a_pod_and_container_of_the_workload() {
    let (state, url) = cluster(|_| {}).await;
    let pod = |label: &str| {
        let c = state.lock().unwrap();
        let mut pods = c.objects["pods"].iter();
        let p = pods.find(|p| p["metadata"]["labels"]["app"] == label);
        p.unwrap()["metadata"]["name"].as_str().unwrap().to_owned()
    };
    let (worker, api) = (pod("payments-worker"), pod("payments-api"));
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c
        .live(ALL[2], "logs", json!({"pod": worker, "lines": 50}))
        .await;
    let log = answer(&msgs);
    assert!(log["text"].as_str().unwrap().contains("canary-log-line"));
    assert_eq!(
        (&log["container"], &log["cut"]),
        (&json!("worker"), &json!(false))
    );
    let asked = state.lock().unwrap().calls.last().unwrap().clone();
    assert!(asked.contains("tailLines=50&previous=false"), "{asked}");

    let previous = json!({"pod": "ledger-0", "previous": true});
    let msgs = c.live(ALL[5], "logs", previous).await;
    let problem = answer(&msgs)["problem"].as_str().unwrap();
    assert!(problem.contains("no earlier run"), "{problem}");

    // Nothing else in the namespace, whatever the request names.
    state.lock().unwrap().calls.clear();
    for inputs in [
        json!({"pod": api}),
        json!({"pod": "../secrets"}),
        json!({"pod": worker, "container": "other&previous=true"}),
        json!({}),
    ] {
        let msgs = c.live(ALL[2], "logs", inputs.clone()).await;
        assert_eq!(msgs[0]["type"], "not_found", "{inputs}: {msgs:?}");
    }
    let calls = state.lock().unwrap().calls.clone();
    assert!(!calls.iter().any(|c| c.contains("/log")), "{calls:?}");

    // A container that never started has no log, which is not a failure.
    let export = {
        let c = state.lock().unwrap();
        let mut pods = c.objects["pods"].iter();
        let p = pods.find(|p| p["metadata"]["labels"]["tier"] == "batch");
        p.unwrap()["metadata"]["name"].clone()
    };
    let msgs = c.live(ALL[4], "logs", json!({"pod": export})).await;
    let problem = answer(&msgs)["problem"].as_str().unwrap();
    assert!(problem.contains("not started"), "{problem}");

    state.lock().unwrap().forbidden.insert("logs");
    let msgs = c.live(ALL[2], "logs", json!({"pod": worker})).await;
    assert!(failure(&msgs).contains("may not read pod logs"));
}

#[tokio::test]
async fn a_long_log_keeps_its_newest_lines() {
    let (state, url) = cluster(|_| {}).await;
    let key = {
        let mut c = state.lock().unwrap();
        let logs = c.objects.get_mut("logs").unwrap()[0]
            .as_object_mut()
            .unwrap();
        let key = logs
            .keys()
            .find(|k| k.contains("/worker/"))
            .unwrap()
            .clone();
        let line = "x".repeat(1000);
        let long: String = (0..2000).map(|n| format!("{n} {line}\n")).collect();
        logs.insert(key.replace("/true", "/false"), json!(long));
        key
    };
    let (mut c, _) = Conn::start(config(&url)).await;
    let pod = key.split('/').nth(1).unwrap();
    let msgs = c
        .live(ALL[2], "logs", json!({"pod": pod, "lines": 2000}))
        .await;
    let log = answer(&msgs);
    let text = log["text"].as_str().unwrap();
    assert_eq!(log["cut"], true);
    assert!(text.len() <= 256 * 1024 && text.lines().last().unwrap().starts_with("1999 "));
    let first = text.lines().next().unwrap();
    assert_eq!(first.len(), "1999 ".len() + 1000, "a whole line first");
}

#[tokio::test]
async fn pages_are_joined_and_an_expired_list_starts_again() {
    let (state, url) = cluster(|c| {
        c.page = 1;
        c.expired = 2;
    })
    .await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c.resync().await;
    assert_eq!(ids(&msgs), ALL);
    assert!(closed(&msgs));
    // A list that keeps expiring fails, and removes nothing.
    state.lock().unwrap().expired = 100;
    let msgs = c.resync().await;
    assert!(failure(&msgs).contains("HTTP 410"));
    assert!(!closed(&msgs) && records(&msgs).is_empty());
}

#[tokio::test]
async fn a_token_that_may_not_list_ingresses_still_reads_workloads_and_says_so() {
    let (_, url) = cluster(|c| {
        c.forbidden.insert("ingresses");
        c.objects.remove("horizontalpodautoscalers");
    })
    .await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c.resync().await;
    assert_eq!(ids(&msgs), ALL);
    let api = record(&msgs, ALL[1]);
    assert_eq!(api["ingresses"], json!([]));
    assert_eq!(
        api["unread"],
        json!(["horizontalpodautoscalers", "ingresses"])
    );
    let logs = msgs.iter().filter(|m| m["type"] == "log").count();
    assert_eq!(logs, 2, "{msgs:?}");
}

#[tokio::test]
async fn a_failed_read_removes_nothing_and_says_what_to_fix() {
    let (state, url) = cluster(|c| {
        c.forbidden.insert("pods");
    })
    .await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let msgs = c.resync().await;
    assert!(failure(&msgs).contains("cannot list resource \"pods\""));
    assert!(!closed(&msgs) && records(&msgs).is_empty());
    let msgs = c.refresh(&ALL[1..2]).await;
    assert!(!msgs.iter().any(|m| m["type"] == "not_found"), "{msgs:?}");

    // A login page answers HTTP 200, and is not an empty cluster.
    state.lock().unwrap().html = true;
    let msgs = c.resync().await;
    assert!(failure(&msgs).contains("check that url is the API server"));
    assert!(!closed(&msgs));

    state.lock().unwrap().html = false;
    let mut wrong = config(&url);
    wrong["token"] = json!("kubernetes-wrong-token");
    let (mut c, _) = Conn::start(wrong).await;
    let msgs = c.resync().await;
    assert!(failure(&msgs).contains("HTTP 401"));
    assert!(!c.seen.join("\n").contains("kubernetes-wrong-token"));
}

#[tokio::test]
async fn refresh_reads_only_the_namespaces_of_the_ids_it_is_given() {
    let (state, url) = cluster(|_| {}).await;
    let (mut c, _) = Conn::start(config(&url)).await;
    let all = c.resync().await;
    state.lock().unwrap().calls.clear();
    let gone = "kubernetes:prod/payments/deployment/gone";
    let msgs = c
        .refresh(&[
            ALL[1],
            gone,
            "kubernetes:other/payments/deployment/payments-api",
            "kubernetes:prod/payments/secret/payments-api",
        ])
        .await;
    assert_eq!(record(&msgs, ALL[1]), record(&all, ALL[1]));
    let missing = msgs.iter().filter(|m| m["type"] == "not_found").count();
    assert_eq!((records(&msgs).len(), missing), (1, 3), "{msgs:?}");
    let calls = state.lock().unwrap().calls.clone();
    assert!(
        calls.iter().all(|c| c.contains("/namespaces/payments/")),
        "{calls:?}"
    );
}

#[tokio::test]
async fn named_namespaces_are_all_it_reads() {
    let (state, url) = cluster(|_| {}).await;
    let mut only = config(&url);
    only["namespaces"] = json!(["platform"]);
    let (mut c, _) = Conn::start(only).await;
    let msgs = c.resync().await;
    assert_eq!(ids(&msgs), ALL[3..]);
    let msgs = c.refresh(&ALL[1..2]).await;
    assert_eq!(msgs[0]["type"], "not_found", "{msgs:?}");
    let calls = state.lock().unwrap().calls.clone();
    assert!(
        calls.iter().all(|c| c.contains("/namespaces/platform/")),
        "{calls:?}"
    );
}

/// Kubernetes replaces a pod's token file while the pod runs.
#[tokio::test]
async fn a_replaced_token_file_is_read_again() {
    let (_, url) = cluster(|_| {}).await;
    let file = std::env::temp_dir().join(format!("seikika-k8s-token-{}", std::process::id()));
    std::fs::write(&file, "expired").unwrap();
    let config = json!({"cluster": "prod", "url": url, "tokenFile": file});
    let (mut c, _) = Conn::start(config).await;
    let before = c.resync().await;
    std::fs::write(&file, format!("{TOKEN}\n")).unwrap();
    let after = c.resync().await;
    std::fs::remove_file(&file).unwrap();
    assert!(failure(&before).contains("HTTP 401"));
    assert_eq!(ids(&after), ALL);
}

/// Writes the pod's projected token where the connector is told to read it.
fn pod_token(name: &str, content: &str) -> std::path::PathBuf {
    let file = std::env::temp_dir().join(format!("seikika-k8s-{name}-{}", std::process::id()));
    std::fs::write(&file, format!("{content}\n")).unwrap();
    file
}

/// Whether the stand-in cluster takes a token.
type Accepts = fn(&str) -> bool;

/// Whether a cluster would find this access key in an EKS token.
fn eks(token: &str, key: &str) -> bool {
    use base64::Engine;
    let url = token
        .strip_prefix("k8s-aws-v1.")
        .and_then(|t| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(t)
                .ok()
        })
        .and_then(|t| String::from_utf8(t).ok());
    url.is_some_and(|u| {
        u.starts_with("https://sts.eu-west-1.amazonaws.com/?Action=GetCallerIdentity&")
            && u.contains(&format!("&X-Amz-Credential={key}%2F"))
    })
}

#[tokio::test]
async fn each_cloud_signs_in_for_every_read_and_no_credential_is_told() {
    let clouds = identity::serve().await;
    let file = pod_token("clouds", POD_TOKEN);
    let google = |token: &str| token == ACCESS_TOKEN;
    let cases: [(Value, Accepts); 4] = [
        (
            json!({"eks": {"clusterName": "prod", "region": "eu-west-1", "stsUrl": clouds,
                "roleArn": "arn:aws:iam::123456789012:role/seikika", "tokenFile": file}}),
            |token| eks(token, "ASIASTS"),
        ),
        (
            json!({"eks": {"clusterName": "prod", "region": "eu-west-1",
                "credentialsUrl": format!("{clouds}/v1/credentials"),
                "credentialsTokenFile": file}}),
            |token| eks(token, "ASIAPOD"),
        ),
        (json!({"gke": {"metadataUrl": clouds}}), google),
        (
            json!({"aks": {"tenantId": "my-tenant", "clientId": "1111-2222",
                "tokenFile": file, "authorityUrl": clouds}}),
            google,
        ),
    ];
    for (sign_in, accepts) in cases {
        let (_, url) = cluster(|c| c.accepts = accepts).await;
        let config = json!({"cluster": "prod", "url": url, "signIn": sign_in});
        let (mut c, _) = Conn::start(config).await;
        let msgs = c.resync().await;
        assert_eq!(ids(&msgs), ALL, "{sign_in}: {msgs:?}");
        let msgs = c.refresh(&[ALL[1]]).await;
        assert_eq!(ids(&msgs), [ALL[1]], "{sign_in}");
        assert!(!c.seen.join("\n").contains(CANARY), "{sign_in}");
    }
    std::fs::remove_file(file).unwrap();
}

#[tokio::test]
async fn a_refused_sign_in_removes_nothing_and_says_why_without_the_credential() {
    let clouds = identity::serve().await;
    let file = pod_token("refused", "another-canary-token");
    let gone = "http://127.0.0.1:1";
    for (sign_in, want) in [
        (
            json!({"eks": {"clusterName": "prod", "region": "eu-west-1", "stsUrl": clouds,
                "roleArn": "arn:aws:iam::123456789012:role/seikika", "tokenFile": file}}),
            "AWS STS returned HTTP 403: Not authorized to perform sts:AssumeRoleWithWebIdentity",
        ),
        (
            json!({"eks": {"clusterName": "prod", "region": "eu-west-1",
                "credentialsUrl": format!("{clouds}/v1/credentials"),
                "credentialsTokenFile": file}}),
            "AWS container credentials returned HTTP 401",
        ),
        (
            json!({"gke": {"metadataUrl": gone}}),
            "Google metadata server: could not connect",
        ),
        (
            json!({"aks": {"tenantId": "my-tenant", "clientId": "1111-2222",
                "tokenFile": file, "authorityUrl": clouds}}),
            "Microsoft Entra ID returned HTTP 401: AADSTS700213: No matching federated identity record found.",
        ),
        (
            json!({"aks": {"tenantId": "my-tenant", "clientId": "1111-2222",
                "tokenFile": "/nonexistent"}}),
            "cannot read aks.tokenFile",
        ),
    ] {
        let (state, url) = cluster(|_| {}).await;
        let config = json!({"cluster": "prod", "url": url, "signIn": sign_in});
        let (mut c, _) = Conn::start(config).await;
        let msgs = c.resync().await;
        assert!(failure(&msgs).contains(want), "{}", failure(&msgs));
        assert!(!failure(&msgs).contains("Trace ID"));
        assert!(!closed(&msgs), "{sign_in}");
        assert!(!c.seen.join("\n").contains(CANARY), "{sign_in}");
        let calls = &state.lock().unwrap().calls;
        assert!(calls.is_empty(), "the cluster is not asked: {calls:?}");
    }
    std::fs::remove_file(file).unwrap();
}

#[tokio::test]
async fn a_config_error_names_the_setting_and_not_its_value() {
    let secret = "kubernetes-canary-value";
    for (config, says) in [
        (json!({"cluster": "prod"}), "url"),
        (
            json!({"cluster": "prod", "url": "http://k8s.example.com"}),
            "https",
        ),
        (
            json!({"cluster": "prod", "url": format!("https://a:{secret}@k8s.example.com")}),
            "credentials",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "token": [secret]}),
            "invalid SEIKIKA_CONNECTOR_CONFIG",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "ca": secret}),
            "certificate authority",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "token": secret,
                   "tokenFile": "/x"}),
            "only one of token, tokenFile and signIn",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "namespaces": ["a/../b"]}),
            "not a namespace name",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "token": secret,
                   "signIn": {"gke": {}}}),
            "only one of token, tokenFile and signIn",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "signIn":
                   {"eks": {"clusterName": "prod", "region": "eu-west-1", "roleArn": secret}}}),
            "eks needs roleArn and tokenFile, or credentialsUrl alone",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "signIn":
                   {"eks": {"clusterName": "prod", "region": "evil.example.com/"}}}),
            "eks.region is not valid",
        ),
        (
            json!({"cluster": "prod", "url": "https://k8s.example.com", "signIn":
                   {"aks": {"tenantId": "t", "clientId": "c", "tokenFile": "/x",
                            "authorityUrl": "http://login.example.com"}}}),
            "aks.authorityUrl must use https",
        ),
    ] {
        let out = Command::new(BIN)
            .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
            .output()
            .await
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{config}");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains(says) && !said.contains(secret), "{said}");
    }
}

#[tokio::test]
async fn passes_the_conformance_kit() {
    let (_, url) = cluster(|_| {}).await;
    let envs = [(
        "SEIKIKA_CONNECTOR_CONFIG".to_owned(),
        config(&url).to_string(),
    )];
    let results = seikika_connect::conformance::run(BIN, &[], &envs, &[KIND.into()]).await;
    let failed: Vec<_> = results.iter().filter(|r| !r.passed).collect();
    assert!(!results.is_empty() && failed.is_empty(), "{failed:#?}");
}
