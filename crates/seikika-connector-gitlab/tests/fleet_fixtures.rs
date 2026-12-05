//! The committed GitLab fixtures that portals replay are this connector's own output. Each fleet
//! directory below is served by a fake GitLab API (the endpoints `repository` reads, shaped as
//! GitLab 19.6 answers them), the connector reads it with the config its portal declares, and the
//! records must equal the portal's `fixtures/<connector>.ndjson`. `SEIKIKA_UPDATE_FIXTURES=1`
//! rewrites them. `examples/frontend-lint-fleet/acceptance-gitlab.py` seeds the same fleets into
//! a real GitLab and checks the connector reads the same records there.
//!
//! A fleet is `<group>/…/<project>/` directories, each with a `.fleet.json`:
//! `{"id", "status": "read" | "empty" | "forbidden", "pipeline"?: {"current", "status",
//! "jobs": [{"name", "status", "allowFailure", "artifacts": [path]}]}}`. A project's files are the
//! directory's files except `.fleet.json` and `.fleet/`; a job's artifact `p` is
//! `.fleet/artifacts/<job>/<p>`. The default branch is `main` at `HEAD`; a pipeline that is not
//! `current` ran on `PREVIOUS`.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const HEAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PREVIOUS: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// (portal whose `gitlab` connector config is used, fleet directory, portals replaying the records)
const FLEETS: &[(&str, &str, &[&str])] = &[
    (
        "packages/frontend-lint/tests",
        "packages/frontend-lint/tests/fleet",
        &[
            "packages/frontend-lint/tests",
            "packages/frontend-lint/tests/eslint-only",
            "packages/frontend-lint/tests/any-compatible",
            "packages/frontend-lint/tests/defaults",
        ],
    ),
    (
        "examples/frontend-lint-fleet",
        "examples/frontend-lint-fleet/fleet",
        &["examples/frontend-lint-fleet"],
    ),
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Project {
    id: u64,
    path: String,
    dir: PathBuf,
    meta: Value,
    files: Vec<String>,
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        let rel = p
            .strip_prefix(base)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel == ".fleet.json" || rel == ".fleet" {
            continue;
        }
        if p.is_dir() {
            walk(&p, base, out);
        } else {
            out.push(rel);
        }
    }
}

fn projects(fleet: &Path) -> Vec<Project> {
    let mut found = Vec::new();
    let mut stack = vec![fleet.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let meta = dir.join(".fleet.json");
        if meta.exists() {
            let meta: Value =
                serde_json::from_str(&std::fs::read_to_string(&meta).unwrap()).unwrap();
            let mut files = Vec::new();
            walk(&dir, &dir, &mut files);
            let path = dir
                .strip_prefix(fleet)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            found.push(Project {
                id: meta["id"].as_u64().expect("id"),
                path,
                dir,
                meta,
                files,
            });
            continue;
        }
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            }
        }
    }
    found.sort_by_key(|p| p.id);
    found
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// The fake API's answer to `target` (path and query): status and body.
fn answer(group: &str, projects: &[Project], target: &str) -> (u16, String) {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let page: u32 = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("page="))
        .and_then(|p| p.parse().ok())
        .unwrap_or(1);
    let list = |items: Vec<Value>| {
        (
            200,
            if page > 1 {
                "[]".into()
            } else {
                Value::Array(items).to_string()
            },
        )
    };
    let seg: Vec<String> = path
        .trim_start_matches('/')
        .split('/')
        .map(decode)
        .collect();
    let seg: Vec<&str> = seg.iter().map(String::as_str).collect();
    let project = |id: &str| projects.iter().find(|p| p.id.to_string() == id);
    match seg.as_slice() {
        ["groups", g, "projects"] if *g == group => list(
            projects
                .iter()
                .map(|p| {
                    // As GitLab CE answers a Reporter token: an empty project still shows its
                    // default branch; one whose repository is closed to the token shows none.
                    let mut row = json!({"id": p.id, "path_with_namespace": p.path,
                           "name": p.path.rsplit('/').next(), "archived": false,
                           "empty_repo": p.meta["status"] == "empty", "default_branch": "main",
                           "repository_access_level": "enabled",
                           "web_url": format!("https://gitlab.example.com/{}", p.path)});
                    if p.meta["status"] == "forbidden" {
                        row["repository_access_level"] = json!("disabled");
                        row.as_object_mut().unwrap().remove("default_branch");
                    }
                    row
                })
                .collect(),
        ),
        ["projects", id, "repository", "branches", "main"] => match project(id) {
            Some(p) if p.meta["status"] == "forbidden" => (403, r#"{"message":"403 Forbidden"}"#.into()),
            Some(_) => (200, json!({"name": "main", "commit": {"id": HEAD}}).to_string()),
            None => (404, "{}".into()),
        },
        ["projects", id, "repository", "tree"] => match project(id) {
            Some(p) => list(p.files.iter().map(|f| json!({"type": "blob", "path": f})).collect()),
            None => (404, "{}".into()),
        },
        ["projects", id, "repository", "files", file, "raw"] => {
            match project(id).filter(|p| p.files.iter().any(|f| f == file)) {
                Some(p) => (200, std::fs::read_to_string(p.dir.join(file)).unwrap()),
                None => (404, "{}".into()),
            }
        }
        ["projects", id, "pipelines"] => match project(id) {
            Some(p) => {
                // A stale project's default branch moved on with a `[skip ci]` commit, whose
                // pipeline GitLab lists first, as finished and skipped.
                let pipelines = match p.meta.get("pipeline") {
                    Some(pl) if pl["current"] == true => {
                        vec![json!({"id": p.id * 10, "status": pl["status"], "sha": HEAD})]
                    }
                    Some(pl) => vec![
                        json!({"id": p.id * 10 + 1, "status": "skipped", "sha": HEAD}),
                        json!({"id": p.id * 10, "status": pl["status"], "sha": PREVIOUS}),
                    ],
                    None => vec![],
                };
                (200, Value::Array(pipelines).to_string())
            }
            None => (404, "{}".into()),
        },
        ["projects", id, "pipelines", _, "jobs"] => match project(id) {
            Some(p) => list(
                p.meta["pipeline"]["jobs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .map(|(i, j)| {
                        let kept = j["artifacts"].as_array().is_some_and(|a| !a.is_empty());
                        json!({"id": p.id * 100 + i as u64, "name": j["name"], "stage": "test",
                               "status": j["status"], "allow_failure": j["allowFailure"],
                               "artifacts": if kept { json!([{"file_type": "archive"}]) } else { json!([]) }})
                    })
                    .collect(),
            ),
            None => (404, "{}".into()),
        },
        ["projects", id, "jobs", job, "artifacts", rest @ ..] => {
            let Some(p) = project(id) else { return (404, "{}".into()) };
            let jobs = p.meta["pipeline"]["jobs"].as_array().cloned().unwrap_or_default();
            let i = job.parse::<u64>().ok().and_then(|j| j.checked_sub(p.id * 100));
            let Some(j) = i.and_then(|i| jobs.get(i as usize)) else { return (404, "{}".into()) };
            let file = rest.join("/");
            if !j["artifacts"].as_array().into_iter().flatten().any(|a| a == file.as_str()) {
                return (404, "{}".into());
            }
            let on_disk = p.dir.join(".fleet/artifacts").join(j["name"].as_str().unwrap()).join(&file);
            (200, std::fs::read_to_string(on_disk).unwrap())
        }
        _ => (404, "{}".into()),
    }
}

/// Serve `projects` until the process ends; returns the API base URL.
fn serve(group: String, projects: Vec<Project>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let api = format!("http://{}/api/v4", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap() == 0 || header.trim().is_empty() {
                    break;
                }
            }
            let target = line.split_whitespace().nth(1).unwrap_or_default();
            let target = target.strip_prefix("/api/v4").unwrap_or(target);
            let (status, body) = answer(&group, &projects, target);
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    api
}

/// The `builtin:gitlab` connector a portal declares: its name, config and record kinds.
fn declared(portal: &Path) -> (String, Value, Vec<String>) {
    let text = std::fs::read_to_string(portal.join("seikika.yaml")).unwrap();
    let manifest: Value = serde_norway::from_str(&text).unwrap();
    let c = manifest["connectors"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["package"] == "builtin:gitlab")
        .unwrap_or_else(|| panic!("{} declares no builtin:gitlab connector", portal.display()));
    let kinds = c["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap().to_owned())
        .collect();
    (
        c["name"].as_str().unwrap().to_owned(),
        c["config"].clone(),
        kinds,
    )
}

fn resync(config: &Value, kinds: &[String]) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_seikika-connector-gitlab"))
        .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
        .env_remove("GITLAB_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let cmd = json!({"type": "command", "command_id": "c1", "command": "resync", "kinds": kinds});
    writeln!(child.stdin.take().unwrap(), "{cmd}").unwrap();
    let out = child.wait_with_output().unwrap();
    let mut lines = String::new();
    for m in String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        match m["type"].as_str() {
            Some("record") => {
                let r = json!({"type": "record", "kind": m["kind"], "externalId": m["externalId"], "data": m["data"]});
                lines.push_str(&r.to_string());
                lines.push('\n');
            }
            Some("complete") => assert_eq!(m["status"], "succeeded", "{m}"),
            _ => {}
        }
    }
    lines
}

#[test]
fn committed_gitlab_fixtures_are_this_connectors_output() {
    let update = std::env::var_os("SEIKIKA_UPDATE_FIXTURES").is_some();
    let mut stale = Vec::new();
    for (portal, fleet, replays) in FLEETS {
        let (name, mut config, kinds) = declared(&repo().join(portal));
        let group = config["group"].as_str().unwrap().to_owned();
        let found = projects(&repo().join(fleet));
        assert!(!found.is_empty(), "{fleet} holds no project");
        config["apiUrl"] = json!(serve(group, found));
        config["token"] = json!("fake");
        let records = resync(&config, &kinds);
        assert!(
            records.contains("\"kind\":\"lint\""),
            "{fleet}: no lint records"
        );
        for replay in *replays {
            let dir = repo().join(replay);
            let (n, c, k) = declared(&dir);
            assert_eq!(
                (&n, &k),
                (&name, &kinds),
                "{replay} declares another gitlab connector than {portal}"
            );
            let mut c = c;
            c["apiUrl"] = config["apiUrl"].clone();
            c["token"] = config["token"].clone();
            assert_eq!(
                c, config,
                "{replay}'s gitlab config differs from {portal}'s"
            );
            let file = dir.join("fixtures").join(format!("{name}.ndjson"));
            if update {
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(&file, &records).unwrap();
            } else if std::fs::read_to_string(&file).ok().as_deref() != Some(records.as_str()) {
                stale.push(file.display().to_string());
            }
        }
    }
    assert!(
        stale.is_empty(),
        "stale fixtures (rerun with SEIKIKA_UPDATE_FIXTURES=1 cargo test -p seikika-connector-gitlab --test fleet_fixtures): {stale:?}"
    );
}
