//! What commands answer, compared with the last release: the exit status and the JSON of one portal
//! in several states. A script reads members by name and branches on their words, so both stay.
//! New members are fine.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

#[path = "released/portal.rs"]
mod portal;
use portal::{MORE, THINGS, portal, stdout};

/// Files of the portal, by path. The program writes some of them too, such as the baseline.
type Files = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
struct Released {
    files: Files,
    /// By name of the case.
    answers: BTreeMap<String, Answer>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Answer {
    /// The changed files. An empty text removes one.
    files: Files,
    args: Vec<String>,
    exit: Option<i32>,
    /// What it printed, if that is JSON.
    json: Value,
    /// The file that `--verdict` names.
    verdict: Value,
}

/// Sentences for people. Their wording may change, and scripts shouldn't match it.
const PROSE: [&str; 6] = ["message", "detail", "help", "hint", "fix", "error"];

/// The days on which a case ran, and the snapshot that a server answered from.
const DAYS: [&str; 2] = ["recorded", "snapshot"];

/// Whether `now` still says everything that `was` said.
fn keeps(was: &Value, now: &Value, at: &str, lost: &mut Vec<String>) {
    match (was, now) {
        (Value::Object(was), Value::Object(now)) => {
            for (key, value) in was {
                match now.get(key) {
                    None => lost.push(format!("{at}.{key} is gone")),
                    Some(now) if PROSE.contains(&key.as_str()) || DAYS.contains(&key.as_str()) => {
                        if std::mem::discriminant(value) != std::mem::discriminant(now) {
                            lost.push(format!("{at}.{key} has another type"));
                        }
                    }
                    Some(now) => keeps(value, now, &format!("{at}.{key}"), lost),
                }
            }
        }
        (Value::Array(was), Value::Array(now)) if was.len() == now.len() => {
            for (i, (was, now)) in was.iter().zip(now).enumerate() {
                keeps(was, now, &format!("{at}[{i}]"), lost);
            }
        }
        _ if was == now => {}
        _ => lost.push(format!("{at}: {was} is now {now}")),
    }
}

fn write(dir: &Path, files: &Files) {
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        if text.is_empty() {
            let _ = std::fs::remove_file(path);
        } else {
            std::fs::write(path, text).unwrap();
        }
    }
}

/// Runs a case in a fresh copy of the portal.
fn answer(program: &str, files: &Files, case: &Answer) -> Answer {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), files);
    write(dir.path(), &case.files);
    let out = Command::new(program)
        .args(&case.args)
        .current_dir(dir.path())
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .output()
        .unwrap();
    let verdict = std::fs::read(dir.path().join("verdict.json")).unwrap_or_default();
    Answer {
        files: case.files.clone(),
        args: case.args.clone(),
        exit: out.status.code(),
        json: serde_json::from_slice(&out.stdout).unwrap_or_default(),
        verdict: serde_json::from_slice(&verdict).unwrap_or_default(),
    }
}

fn released() -> Released {
    serde_json::from_str(include_str!("released/outputs.json")).unwrap()
}

fn lost(was: &Answer, now: &Answer, name: &str) -> Vec<String> {
    let mut lost = Vec::new();
    if was.exit != now.exit {
        lost.push(format!("{name} exits {:?}, not {:?}", now.exit, was.exit));
    }
    keeps(&was.json, &now.json, name, &mut lost);
    keeps(
        &was.verdict,
        &now.verdict,
        &format!("{name} verdict"),
        &mut lost,
    );
    lost
}

#[test]
fn commands_exit_and_answer_as_in_the_last_release() {
    let released = released();
    let gone: Vec<String> = released
        .answers
        .iter()
        .flat_map(|(name, was)| {
            let now = answer(env!("CARGO_BIN_EXE_seikika"), &released.files, was);
            lost(was, &now, name)
        })
        .collect();
    assert!(gone.is_empty(), "{gone:#?}");
}

/// Each word of a verdict is in a case, or a renamed one goes unnoticed.
#[test]
fn the_cases_cover_every_exit_status_and_every_result() {
    let answers = released().answers;
    let exits: BTreeSet<_> = answers.values().filter_map(|a| a.exit).collect();
    assert_eq!(exits, BTreeSet::from([0, 1, 2]));
    let results: BTreeSet<_> = answers
        .values()
        .filter_map(|a| a.verdict["result"].as_str())
        .collect();
    let words = [
        "error",
        "missing-baseline",
        "pass",
        "regressed",
        "stale",
        "unknown",
    ];
    assert_eq!(results, BTreeSet::from(words));
}

#[test]
fn a_renamed_member_a_changed_word_and_another_exit_status_are_caught() {
    let answers = released().answers;
    let was = &answers["report regressed"];
    let same = || Answer {
        files: Files::new(),
        args: vec![],
        exit: was.exit,
        json: was.json.clone(),
        verdict: was.verdict.clone(),
    };
    assert!(lost(was, &same(), "it").is_empty());
    let mut now = same();
    now.exit = Some(3);
    assert_eq!(lost(was, &now, "it"), ["it exits Some(3), not Some(1)"]);
    let mut now = same();
    now.verdict["result"] = json!("worse");
    now.verdict.as_object_mut().unwrap().remove("regressions");
    now.json["added"] = json!(true);
    assert_eq!(lost(was, &now, "it").len(), 2);
}

/// The test cases' portal is in `p`, because its waiver names a decision outside it.
fn cases() -> Released {
    let dir = tempfile::tempdir().unwrap();
    let things = |a: Value, parts: &[&str]| {
        let things = [("a", a, parts), ("b", json!(true), &[] as &[&str])];
        portal(dir.path(), &format!("{THINGS}{}", &MORE[1..]), &things);
        let read = |f: &str| std::fs::read_to_string(dir.path().join(f)).unwrap();
        (read("seikika.yaml"), read("fixtures/things.ndjson"))
    };
    let parts: &[&str] = &["intro", "usage"];
    let (manifest, fixture) = things(json!(true), parts);
    let manifest = manifest + "tests: [tests/quality.test.yaml]\n";
    let one = |file: &str, text: &str| Files::from([(format!("p/{file}"), text.to_owned())]);
    let with = |a: Value, parts: &[&str]| one("fixtures/things.ndjson", &things(a, parts).1);
    let test = |level: &str| {
        format!(
            "name: quality\nassert:\n  - name: a reaches {level}\n    expect: score('quality', 'thing:a').level == '{level}'\n"
        )
    };
    let broken = manifest.replace("\"entity.tested\"", "\"entity.nothing\"");
    let broken = one("seikika.yaml", &broken);
    let old = manifest.replace("\"entity.tested\"", "\"!entity.tested\"");
    let report = |more: &str| {
        format!(
            "report p --fixtures -o json --baseline p/results.json --verdict verdict.json{more}"
        )
    };
    let none = Files::new;
    let baseline = |text| one("results.json", text);
    let list = [
        ("validate", none(), "validate p --format json".into()),
        (
            "validate wrong",
            broken.clone(),
            "validate p --format json".into(),
        ),
        ("validate wrong as text", broken, "validate p".into()),
        (
            "validate nothing",
            none(),
            "validate nowhere --format json".into(),
        ),
        ("test", none(), "test p --format json".into()),
        (
            "test wrong",
            one("tests/quality.test.yaml", &test("silver")),
            "test p --format json".into(),
        ),
        ("report", none(), report("")),
        ("report regressed", with(json!(false), parts), report("")),
        (
            "report stale",
            with(json!(true), &["intro"]),
            report(" --ci"),
        ),
        ("report unknown", with(json!(null), parts), report(" --ci")),
        ("report without baseline", baseline(""), report(" --ci")),
        ("report unreadable baseline", baseline("{"), report("")),
        (
            "plan",
            none(),
            "plan p --base old.yaml --format json".into(),
        ),
        (
            "assess check",
            none(),
            "assess check p --fixtures -o json".into(),
        ),
    ];
    let answers = list.into_iter().map(|(name, files, args): (_, _, String)| {
        let args = args.split(' ').map(str::to_owned).collect();
        let (exit, json, verdict) = (None, Value::Null, Value::Null);
        let case = Answer {
            files,
            args,
            exit,
            json,
            verdict,
        };
        (name.to_owned(), case)
    });
    let decision = "docs/decisions/D01MAV06R7TGJ01ZZ9BJKTCR2Y2.md";
    let files = [
        ("p/seikika.yaml", manifest),
        ("p/fixtures/things.ndjson", fixture),
        ("p/tests/quality.test.yaml", test("bronze")),
        ("old.yaml", old),
        (decision, "# Approved\n".to_owned()),
    ];
    Released {
        answers: answers.collect(),
        files: files.map(|(name, text)| (name.to_owned(), text)).into(),
    }
}

/// `SEIKIKA_RELEASED_BIN` names a published program instead of this one.
#[test]
#[ignore = "scripts/version-packages.sh runs this at release: rewrites tests/released/outputs.json"]
fn write_released_outputs() {
    let program = std::env::var("SEIKIKA_RELEASED_BIN");
    let program = program.unwrap_or_else(|_| env!("CARGO_BIN_EXE_seikika").into());
    let mut all = cases();
    // The baseline that the other cases compare with.
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &all.files);
    let update = "report p --fixtures --baseline p/results.json --update";
    let made = Command::new(&program)
        .args(update.split(' '))
        .current_dir(dir.path())
        .output()
        .unwrap();
    stdout(&made);
    let baseline = std::fs::read_to_string(dir.path().join("p/results.json")).unwrap();
    all.files.insert("p/results.json".into(), baseline);
    let answers = std::mem::take(&mut all.answers);
    for (name, case) in answers {
        let answer = answer(&program, &all.files, &case);
        all.answers.insert(name, answer);
    }
    let text = serde_json::to_string_pretty(&all).unwrap() + "\n";
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    std::fs::write(tests.join("released/outputs.json"), text).unwrap();
}

/// The reference portal of a release and what that release made of it.
#[derive(Serialize, Deserialize)]
struct Reference {
    files: Files,
    /// The files that `seikika derive --out` writes: entities, scores, tuples and form options.
    derived: BTreeMap<String, Value>,
    /// What the commands that read a served portal print as JSON, by their arguments.
    reads: BTreeMap<String, Value>,
}

const READS: [&str; 7] = [
    "get repository:payments-api",
    "query --kind Repository",
    "score repository:payments-api",
    "scorecard github-app-hygiene",
    "search payments",
    "graph repository:payments-api",
    "owner repository:payments-api",
];

/// Serves the portal with `program` and reads it with the same one.
fn reads(program: &str, files: &Files) -> BTreeMap<String, Value> {
    struct Server(std::process::Child);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("p"), files);
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let listen = free.local_addr().unwrap().to_string();
    drop(free);
    let quiet = || std::process::Stdio::null();
    let server = Command::new(program)
        .args(["serve", "p", "--fixtures", "--listen", &listen])
        .current_dir(dir.path())
        .env("SEIKIKA_STATE_DIR", dir.path().join("state"))
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .env("SEIKIKA_CONNECTORS", "off")
        .env("SEIKIKA_SURFACES", "off")
        .env_remove("DATABASE_URL")
        .stdout(quiet())
        .stderr(quiet())
        .spawn();
    let mut server = Server(server.unwrap());
    let url = format!("http://{listen}");
    let read = |args: &str| {
        Command::new(program)
            .args(args.split(' '))
            .args(["--url", &url, "--as", "alice", "-o", "json"])
            .output()
            .unwrap()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !read(READS[0]).status.success() {
        assert!(server.0.try_wait().unwrap().is_none(), "the server ended");
        assert!(
            std::time::Instant::now() < deadline,
            "the server isn't ready"
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    READS
        .iter()
        .map(|args| {
            let answer = serde_json::from_str(&stdout(&read(args)));
            ((*args).to_owned(), answer.unwrap())
        })
        .collect()
}

/// Every text file under `dir`, by its path from there.
fn texts(dir: &Path) -> Files {
    let mut out = Files::new();
    let mut left = vec![dir.to_owned()];
    while let Some(at) = left.pop() {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.push(path);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                let name = path.strip_prefix(dir).unwrap().to_str().unwrap();
                out.insert(name.replace('\\', "/"), text);
            }
        }
    }
    out
}

fn derived(program: &str, files: &Files) -> BTreeMap<String, Value> {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("p"), files);
    let made = Command::new(program)
        .args(["derive", "p", "--out", "out"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    stdout(&made);
    texts(&dir.path().join("out"))
        .into_iter()
        .map(|(name, text)| (name, serde_json::from_str(&text).unwrap()))
        .collect()
}

/// A portal that nobody edits keeps its entities, owners, scores and permissions after an upgrade.
#[test]
fn a_portal_of_the_last_release_means_the_same() {
    let released: Reference =
        serde_json::from_str(include_str!("released/reference.json")).unwrap();
    assert!(released.derived.len() > 3);
    let now = derived(env!("CARGO_BIN_EXE_seikika"), &released.files);
    let mut lost = Vec::new();
    for (name, was) in &released.derived {
        keeps(was, now.get(name).unwrap_or(&Value::Null), name, &mut lost);
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

/// A script that reads a portal with these commands finds what it looked for.
#[test]
fn reads_of_a_portal_answer_as_in_the_last_release() {
    let released: Reference =
        serde_json::from_str(include_str!("released/reference.json")).unwrap();
    assert_eq!(released.reads.len(), READS.len());
    let now = reads(env!("CARGO_BIN_EXE_seikika"), &released.files);
    let mut lost = Vec::new();
    for (name, was) in &released.reads {
        keeps(was, &now[name], name, &mut lost);
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

/// `SEIKIKA_RELEASED_FROM` names another checkout, for an older release.
#[test]
#[ignore = "scripts/version-packages.sh runs this at release: rewrites tests/released/reference.json"]
fn write_released_reference() {
    let program = std::env::var("SEIKIKA_RELEASED_BIN");
    let program = program.unwrap_or_else(|_| env!("CARGO_BIN_EXE_seikika").into());
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = std::env::var_os("SEIKIKA_RELEASED_FROM");
    let root = root.map_or_else(|| here.join("../.."), Into::into);
    let mut files = texts(&root.join("examples/reference-portal"));
    // What a portal loads, without its tools and its recorded answers.
    files.retain(|name, _| {
        !["tools/", "expected/", ".github/", "README.md", "Dockerfile"]
            .iter()
            .any(|part| name.starts_with(part))
            && !name.ends_with(".expected.json")
    });
    let derived = derived(&program, &files);
    let reads = reads(&program, &files);
    let all = Reference {
        files,
        derived,
        reads,
    };
    let text = serde_json::to_string_pretty(&all).unwrap() + "\n";
    std::fs::write(here.join("tests/released/reference.json"), text).unwrap();
}

/// A script that reads a portal must notice that it got nothing.
#[test]
fn a_read_that_the_portal_refuses_does_not_exit_with_0() {
    use std::io::{Read as _, Write as _};
    let refused = r#"{"jsonrpc":"2.0","id":1,"result":{"isError":true,"content":[{"type":"text","text":"no"}],"structuredContent":{"code":"not-found"}}}"#;
    let found = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"yes"}],"structuredContent":{}}}"#;
    let reads: [&[&str]; 3] = [
        &["get", "thing:a"],
        &["query", "--kind", "Thing"],
        &["score", "thing:a"],
    ];
    for (status, body, exit) in [
        ("200 OK", found, 0),
        ("200 OK", refused, 1),
        ("403 Forbidden", "{}", 1),
        ("401 Unauthorized", "{}", 2),
    ] {
        for read in reads {
            let portal = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", portal.local_addr().unwrap());
            let answering = std::thread::spawn(move || {
                let (mut stream, _) = portal.accept().unwrap();
                // The body, a JSON object, can come after the headers.
                let mut request = Vec::new();
                while !request.ends_with(b"}") {
                    let mut part = [0; 8192];
                    let length = stream.read(&mut part).unwrap();
                    assert!(length > 0, "the request ended early");
                    request.extend(&part[..length]);
                }
                let length = body.len();
                write!(stream, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}").unwrap();
            });
            let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
                .args(read)
                .args(["--url", &url])
                .output()
                .unwrap();
            assert_eq!(
                out.status.code(),
                Some(exit),
                "{read:?} after {status}: {body}"
            );
            answering.join().unwrap();
        }
    }
    // Nobody listens there any more.
    for read in reads {
        let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", gone.local_addr().unwrap());
        drop(gone);
        let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
        let out = command.args(read).args(["--url", &url]).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{read:?} without a portal");
    }
}
