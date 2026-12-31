//! The connector binary over stdio against stand-in tools (`common/mock.rs`): what it asks, what
//! it refuses, what it says when a tool fails, and the conformance kit.

mod common;

use common::mock::{self, Tools};
use serde_json::{Value, json};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

const BIN: &str = env!("CARGO_BIN_EXE_seikika-connector-http");
const CANARY: &str = "sonarqube-canary-token";

struct Conn {
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    next: u32,
}

impl Conn {
    async fn start(config: &Value) -> (Self, Value) {
        let mut child = Command::new(BIN)
            .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut c = Conn {
            stdin: child.stdin.take().unwrap(),
            lines: BufReader::new(child.stdout.take().unwrap()).lines(),
            _child: child,
            next: 0,
        };
        let register = c.read().await;
        c.send(json!({"type": "welcome", "protocol": "v1", "seikika": "test", "features": []}))
            .await;
        (c, register)
    }

    async fn read(&mut self) -> Value {
        let line = tokio::time::timeout(Duration::from_secs(30), self.lines.next_line());
        let line = line.await.unwrap().unwrap().expect("a line");
        assert!(
            !line.contains("canary"),
            "a credential or an answer: {line}"
        );
        let m: Value = serde_json::from_str(&line).expect("a JSON line");
        // Every message must pass the protocol schema Seikika checks it against.
        let invalid = seikika_connect::core::conformance::invalid(std::slice::from_ref(&m));
        assert!(invalid.is_empty(), "{invalid:?} in {m}");
        m
    }

    async fn send(&mut self, v: Value) {
        let line = format!("{v}\n");
        self.stdin.write_all(line.as_bytes()).await.unwrap();
        self.stdin.flush().await.unwrap();
    }

    /// Sends a command and returns every message up to and including its `complete`.
    async fn command(&mut self, body: Value) -> Vec<Value> {
        self.next += 1;
        let id = format!("cmd_{}", self.next);
        let mut c = json!({"type": "command", "command_id": id, "reason": "test",
                           "priority": "interactive", "deadline": "2099-01-01T00:00:00Z"});
        let fields = body.as_object().unwrap().clone();
        c.as_object_mut().unwrap().extend(fields);
        self.send(c).await;
        let mut out = vec![];
        loop {
            let m = self.read().await;
            let done = m["type"] == "complete";
            if m["type"] != "ack" {
                out.push(m);
            }
            if done {
                return out;
            }
        }
    }

    async fn items(&mut self, kind: &str, key: &str) -> Vec<Value> {
        let id = format!("key:{key}");
        self.command(
            json!({"command": "read", "kind": kind, "external_ids": [id],
                            "read": "items", "inputs": {}}),
        )
        .await
    }

    async fn resync(&mut self, kind: &str) -> Vec<Value> {
        self.command(json!({"command": "resync", "kinds": [kind]}))
            .await
    }
}

fn outputs(msgs: &[Value]) -> &Value {
    let end = msgs.last().unwrap();
    assert_eq!(end["status"], "succeeded", "{end}");
    &end["outputs"]["items"]
}

/// The message a failed command ends with.
fn failure(msgs: &[Value]) -> &str {
    let end = msgs.last().unwrap();
    assert_eq!(end["status"], "failed", "{end}");
    end["errors"][0]["message"].as_str().unwrap()
}

/// SonarQube's API: a kind that is asked for by key, and one that is read in full.
fn sonarqube(url: &str) -> Value {
    json!({
        "tool": "SonarQube", "url": format!("{url}/sonarqube"), "auth": {"bearer": CANARY},
        "kinds": {
            "analysis": {
                "key": "[a-z_/]+",
                "get": {"path": "/api/project_analyses/search", "query": {"project": "{{ key }}", "ps": "1"}},
                "items": "response.analyses",
                "record": "{'at': item.date}",
            },
            "project": {
                "get": {"path": "/api/projects"},
                "items": "response.projects",
                "next": {"cursor": {"query": "from", "value": "has(response.next) ? response.next : null"}},
                "id": "'project:' + item.key",
                "record": "{'name': item.name}",
            },
        },
    })
}

const ONE: &str = "/sonarqube/api/project_analyses/search?project=acme_payments&ps=1";

async fn started() -> (Arc<Tools>, String) {
    let tools = Tools::recorded();
    let url = mock::serve(tools.clone()).await;
    (tools, url)
}

#[tokio::test]
async fn a_key_is_asked_for_and_nothing_is_stored() {
    let (tools, url) = started().await;
    let (mut c, register) = Conn::start(&sonarqube(&url)).await;
    assert_eq!(register["capabilities"]["resync"], json!(["project"]));
    assert_eq!(
        register["capabilities"]["reads"],
        json!({"analysis": ["items"]})
    );
    let msgs = c.items("analysis", "acme_payments").await;
    let at = outputs(&msgs)[0]["at"].as_str().unwrap();
    assert!(at.starts_with("2026-12-26T"), "{at}");
    assert_eq!(msgs.len(), 1, "no record is sent: {msgs:?}");
    assert_eq!(tools.calls(), [format!("GET {ONE}")]);

    // A tool that has no such thing is not a failure.
    let msgs = c.items("analysis", "gone").await;
    assert_eq!(msgs[0]["type"], "not_found");
    assert_eq!(msgs[1]["status"], "succeeded");
}

#[tokio::test]
async fn a_wrong_address_is_not_taken_for_an_unknown_key() {
    const PROBE: &str = "/sonarqube/api/system";
    let (tools, url) = started().await;
    let mut config = sonarqube(&url);
    config["probe"] = json!({"path": "/api/system"});
    let (mut c, _) = Conn::start(&config).await;
    let ok = || (200, vec![], "{}".to_owned());
    // A refusal is an answer of the API, so the address is right.
    for there in [ok(), (403, vec![], String::new())] {
        tools.answer_with(PROBE, there);
        let msgs = c.items("analysis", "gone").await;
        assert_eq!(msgs[0]["type"], "not_found", "{msgs:?}");
    }
    let page = || (200, vec![], "<html>".to_owned());
    for (status, says) in [
        (
            (404, vec![], String::new()),
            "does not seem to lead to SonarQube",
        ),
        (page(), "with JSON"),
        ((503, vec![], String::new()), "HTTP 503"),
    ] {
        tools.answer_with(PROBE, status);
        let msgs = c.items("analysis", "gone").await;
        let said = failure(&msgs);
        assert!(said.contains(says), "{said}");
        // Neither the host nor the path the tool stands under is for readers.
        assert!(
            !said.contains("127.0.0.1") && !said.contains("/sonarqube"),
            "{said}"
        );
    }
    // A key that the tool knows costs no further request.
    tools.calls();
    outputs(&c.items("analysis", "acme_payments").await);
    assert_eq!(tools.calls(), [format!("GET {ONE}")]);
}

#[tokio::test]
async fn a_key_cannot_lead_a_request_elsewhere() {
    let (tools, url) = started().await;
    let mut config = sonarqube(&url);
    config["kinds"]["analysis"]["get"] = json!({"path": "/api/{{+ key }}/analyses"});
    config["kinds"]["analysis"]["key"] = json!(".*");
    let (mut c, _) = Conn::start(&config).await;
    for key in ["../admin", "a/../../admin", "a//b", "./a", ""] {
        let msgs = c.items("analysis", key).await;
        failure(&msgs);
    }
    assert_eq!(tools.calls(), [""; 0], "nothing was asked");
    c.items("analysis", "a?b=c#d&e/f%2e").await;
    let encoded = "GET /sonarqube/api/a%3Fb%3Dc%23d%26e/f%252e/analyses";
    assert_eq!(tools.calls(), [encoded]);

    // A key that does not fit the pattern is refused before anything is asked.
    let (mut c, _) = Conn::start(&sonarqube(&url)).await;
    let msgs = c.items("analysis", "Acme payments").await;
    assert!(failure(&msgs).contains("does not look like a key"));
    let msgs = c.items("project", "acme_payments").await;
    assert!(failure(&msgs).contains("not read by key"));
    assert_eq!(tools.calls(), [""; 0]);
}

#[tokio::test]
async fn a_failure_names_the_tool_and_quotes_nothing_it_said() {
    let (tools, url) = started().await;
    let (mut c, _) = Conn::start(&sonarqube(&url)).await;
    let secret = "canary: what the tool answered".to_owned();
    for (status, headers, body, says) in [
        (
            401,
            vec![],
            secret.clone(),
            "does not accept the portal's credentials",
        ),
        (403, vec![], secret.clone(), "may not read this"),
        (500, vec![], secret.clone(), "HTTP 500"),
        (
            302,
            vec![("location", "https://login.example/canary".to_owned())],
            String::new(),
            "redirects",
        ),
        (200, vec![], format!("<html>{secret}</html>"), "with JSON"),
        (200, vec![], format!("{{\"other\": \"{secret}\"}}"), ""),
        (200, vec![], " ".repeat((8 << 20) + 1), "more than 8 MiB"),
    ] {
        tools.answer_with(ONE, (status, headers, body));
        let msgs = c.items("analysis", "acme_payments").await;
        let said = failure(&msgs);
        assert!(said.contains("SonarQube") && said.contains(says), "{said}");
    }

    // An expression that fails on the answer does not repeat it either.
    let mut config = sonarqube(&url);
    config["kinds"]["analysis"]["record"] = json!("{'at': item.date + 1}");
    let (mut strict, _) = Conn::start(&config).await;
    let body = json!({"analyses": [{"date": secret}]}).to_string();
    tools.answer_with(ONE, (200, vec![], body));
    let msgs = strict.items("analysis", "acme_payments").await;
    let said = failure(&msgs);
    assert!(said.contains("`record` failed"), "{said}");
    assert!(!said.contains("canary"), "{said}");

    let wait = vec![("retry-after", "30".to_owned())];
    tools.answer_with(ONE, (429, wait, String::new()));
    let msgs = c.items("analysis", "acme_payments").await;
    assert!(failure(&msgs).contains("too many requests"));

    let (mut c, _) = Conn::start(&sonarqube("http://127.0.0.1:1")).await;
    let msgs = c.items("analysis", "acme_payments").await;
    assert!(failure(&msgs).contains("SonarQube could not be reached"));
}

#[tokio::test]
async fn a_full_read_follows_pages_and_never_closes_on_a_part() {
    let (tools, url) = started().await;
    let page = |keys: &[&str], next: Option<&str>| {
        let projects: Vec<Value> = keys.iter().map(|k| json!({"key": k, "name": k})).collect();
        let body = json!({"projects": projects, "next": next}).to_string();
        (200, vec![], body)
    };
    tools.answer_with("/sonarqube/api/projects", page(&["a", "b"], Some("2")));
    tools.answer_with("/sonarqube/api/projects?from=2", page(&["c"], None));
    let (mut c, _) = Conn::start(&sonarqube(&url)).await;
    let msgs = c.resync("project").await;
    let ids: Vec<_> = msgs
        .iter()
        .filter_map(|m| m["externalId"].as_str())
        .collect();
    assert_eq!(ids, ["project:a", "project:b", "project:c"]);
    let closed = |msgs: &[Value]| msgs.iter().any(|m| m["type"] == "snapshot_complete");
    assert!(closed(&msgs));

    // A page that fails, one that repeats, and a list that is gone would each look like deletions.
    for second in [
        (500, vec![], String::new()),
        (404, vec![], String::new()),
        page(&["c"], Some("2")),
    ] {
        tools.answer_with("/sonarqube/api/projects?from=2", second);
        let msgs = c.resync("project").await;
        failure(&msgs);
        assert!(!closed(&msgs), "{msgs:?}");
    }
    tools.answer_with("/sonarqube/api/projects", (404, vec![], String::new()));
    let msgs = c.resync("project").await;
    assert!(failure(&msgs).contains("has nothing at"));
    assert!(!closed(&msgs));
}

#[tokio::test]
async fn the_credential_goes_to_no_other_host() {
    let (tools, url) = started().await;
    let (elsewhere, other) = started().await;
    let mut config = sonarqube(&url);
    config["kinds"]["project"]["next"] = json!({"link": true});
    let link = format!("<{other}/sonarqube/api/projects>; rel=\"next\"");
    let first = json!({"projects": [{"key": "a", "name": "a"}]}).to_string();
    tools.answer_with(
        "/sonarqube/api/projects",
        (200, vec![("link", link)], first),
    );
    let (mut c, _) = Conn::start(&config).await;
    let msgs = c.resync("project").await;
    assert!(failure(&msgs).contains("another host"));
    assert_eq!(elsewhere.calls(), [""; 0]);
}

#[tokio::test]
async fn the_next_page_is_found_among_several_link_headers() {
    let (tools, url) = started().await;
    let mut config = sonarqube(&url);
    config["kinds"]["project"]["next"] = json!({"link": true});
    let page = |key: &str, links: &[(&str, &str)]| {
        let links = links.iter().map(|(at, rel)| {
            let link = format!("<{url}/sonarqube/api/projects{at}>; rel=\"{rel}\"");
            ("link", link)
        });
        let body = json!({"projects": [{"key": key, "name": key}]});
        (200, links.collect(), body.to_string())
    };
    let first = page("a", &[("", "self"), ("?after=a", "next")]);
    tools.answer_with("/sonarqube/api/projects", first);
    let last = page("b", &[("?after=a", "self")]);
    tools.answer_with("/sonarqube/api/projects?after=a", last);
    let (mut c, _) = Conn::start(&config).await;
    let msgs = c.resync("project").await;
    let ids = msgs.iter().filter_map(|m| m["externalId"].as_str());
    let ids: Vec<_> = ids.collect();
    assert_eq!(ids, ["project:a", "project:b"]);
}

#[tokio::test]
async fn a_further_request_gives_the_items_of_every_page() {
    let (tools, url) = started().await;
    let mut config = sonarqube(&url);
    config["kinds"]["project"]["with"] = json!({"members": {"path": "/api/members/{{ item.key }}",
        "items": "response.users", "next": {"cursor": {"query": "from", "value": "response.next"}}}});
    config["kinds"]["project"]["record"] = json!("{'members': with.members}");
    let answer = |body: Value| (200, vec![], body.to_string());
    tools.answer_with(
        "/sonarqube/api/projects",
        answer(json!({"projects": [{"key": "a"}, {"key": "b"}], "next": null})),
    );
    let members = "/sonarqube/api/members/a";
    tools.answer_with(members, answer(json!({"users": ["ann"], "next": "2"})));
    let second = answer(json!({"users": ["ben"], "next": null}));
    tools.answer_with(&format!("{members}?from=2"), second);
    let (mut c, _) = Conn::start(&config).await;
    let msgs = c.resync("project").await;
    let given: Vec<_> = msgs.iter().filter(|m| m["type"] == "record").collect();
    let given: Vec<_> = given.iter().map(|m| &m["data"]["members"]).collect();
    // The tool has nothing about `b`.
    assert_eq!(given, [&json!(["ann", "ben"]), &Value::Null]);

    // Without its second page the team would seem to have lost a member.
    tools.answer_with(&format!("{members}?from=2"), (500, vec![], String::new()));
    let msgs = c.resync("project").await;
    failure(&msgs);
    assert!(!msgs.iter().any(|m| m["type"] == "snapshot_complete"));
}

#[tokio::test]
async fn a_page_that_gives_no_items_is_not_taken_for_the_last() {
    let (tools, url) = started().await;
    let mut config = sonarqube(&url);
    let kind = &mut config["kinds"]["project"];
    kind["next"] = json!({"page": {"query": "p"}});
    kind["items"] = json!("response.projects.filter(p, p.on)");
    let page = |key: &str, on: bool| {
        let paging = json!({"index": 1, "links": []});
        let body = json!({"projects": [{"key": key, "name": key, "on": on}], "paging": paging});
        (200, vec![], body.to_string())
    };
    tools.answer_with("/sonarqube/api/projects?p=1", page("a", true));
    tools.answer_with("/sonarqube/api/projects?p=2", page("b", false));
    tools.answer_with("/sonarqube/api/projects?p=3", page("c", true));
    for index in [4, 5] {
        let none = json!({"projects": [], "index": index, "filters": ["on"]});
        let at = format!("/sonarqube/api/projects?p={index}");
        tools.answer_with(&at, (200, vec![], none.to_string()));
    }
    let (mut c, _) = Conn::start(&config).await;
    let msgs = c.resync("project").await;
    let ids = msgs.iter().filter_map(|m| m["externalId"].as_str());
    assert_eq!(ids.collect::<Vec<_>>(), ["project:a", "project:c"]);
}

#[tokio::test]
async fn a_list_with_pages_that_nothing_asks_for_is_not_the_whole() {
    let (tools, url) = started().await;
    let mut config = sonarqube(&url);
    let kind = config["kinds"]["project"].as_object_mut().unwrap();
    kind.remove("next");
    let body = json!({"projects": [{"key": "a", "name": "a"}]}).to_string();
    let link = format!("<{url}/sonarqube/api/projects?after=a>; rel=\"next\"");
    let first = (200, vec![("link", link)], body);
    tools.answer_with("/sonarqube/api/projects", first);
    let (mut c, _) = Conn::start(&config).await;
    let msgs = c.resync("project").await;
    assert!(failure(&msgs).contains("set `next`"));
    assert!(!msgs.iter().any(|m| m["type"] == "snapshot_complete"));
}

#[tokio::test]
async fn settings_that_cannot_work_are_refused_at_the_start() {
    let good = sonarqube("https://sonarqube.example");
    let edit = |at: &str, to: Value| {
        let mut config = good.clone();
        *config.pointer_mut(at).unwrap() = to;
        config
    };
    for (config, says) in [
        (edit("/auth", json!({})), "is its secret set?"),
        (
            edit("/auth", json!({"none": true, "bearer": ""})),
            "is its secret set?",
        ),
        (edit("/url", json!("ftp://sonarqube.example")), "url"),
        (
            edit("/kinds/analysis/key", json!("[")),
            "kinds.analysis.key",
        ),
        (
            edit("/kinds/analysis/items", json!("nothing.here")),
            "kinds.analysis.items",
        ),
        (edit("/kinds/analysis/get/path", json!("api?x=1")), "path"),
        (edit("/kinds/project/id", Value::Null), "kinds.project"),
        (edit("/tool", json!(5)), "SEIKIKA_CONNECTOR_CONFIG"),
    ] {
        let out = Command::new(BIN)
            .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
            .stdin(Stdio::null())
            .output()
            .await
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{said}");
        assert!(
            said.contains(says) && !said.contains(CANARY),
            "{says}: {said}"
        );
    }
}

#[tokio::test]
async fn passes_the_conformance_kit() {
    let (tools, url) = started().await;
    let body = json!({"projects": [{"key": "a", "name": "a"}]}).to_string();
    tools.answer_with("/sonarqube/api/projects", (200, vec![], body));
    let config = sonarqube(&url).to_string();
    let envs = [("SEIKIKA_CONNECTOR_CONFIG".to_owned(), config)];
    let results = seikika_connect::conformance::run(BIN, &[], &envs, &["project".into()]).await;
    let failed: Vec<_> = results.iter().filter(|r| !r.passed).collect();
    assert!(!results.is_empty() && failed.is_empty(), "{failed:#?}");
}
