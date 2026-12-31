//! Compare two CLI binaries on Linux. See proposal sql-engines for the protocol.
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

fn valid(out: &Value, rows: &Value, requests: usize, expected: usize) -> bool {
    out["ok"] == true
        && out["incomplete"] == false
        && out["rows"] == *rows
        && out["http_reads"] == expected
        && requests == expected
}

fn sha(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn controls() -> Value {
    let expected = json!([{"health_status":"Healthy"}]);
    let mut doc = json!({"ok":true,"incomplete":false,"rows":expected,"http_reads":1});
    let complete = valid(&doc, &expected, 1, 1);
    let excess = valid(&doc, &expected, 2, 1);
    doc["rows"][0]["health_status"] = json!("Degraded");
    let wrong = valid(&doc, &expected, 1, 1);
    json!({"benchmarkSha256":sha(include_bytes!("sql_benchmark.rs")),"complete":complete,"excess":excess,"wrong":wrong})
}

fn fixture(dir: &Path) {
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .arg(dir)
            .status()
            .unwrap()
            .success()
    );
    let mut git = Command::new("git")
        .current_dir(dir)
        .args(["update-index", "--index-info"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = git.stdin.take().unwrap();
    for i in 0..10000 {
        for kind in ["src", "tests"] {
            writeln!(
                pipe,
                "100644 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391\t{kind}/module{i:05}.rs"
            )
            .unwrap();
        }
    }
    drop(pipe);
    assert!(git.wait().unwrap().success());
}

fn endpoint() -> (String, Arc<AtomicUsize>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let counter = Arc::new(AtomicUsize::new(0));
    let calls = counter.clone();
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let mut line = String::new();
            std::io::BufRead::read_line(&mut std::io::BufReader::new(&stream), &mut line).unwrap();
            let name = line
                .split_whitespace()
                .nth(1)
                .unwrap()
                .strip_prefix("/api/v1/applications/")
                .unwrap();
            assert_eq!(name, "app42", "unexpected API key");
            calls.fetch_add(1, Ordering::SeqCst);
            let body=json!({"metadata":{"name":name},"status":{"health":{"status":"Healthy"},"sync":{"status":"Synced"}}}).to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (url, counter)
}

struct Case {
    name: &'static str,
    args: Vec<String>,
    rows: Value,
    requests: usize,
}

fn cases(dir: &Path) -> Vec<Case> {
    let mut apps = vec![];
    for i in 0..100 {
        apps.extend(["--argocd".into(), format!("app{i}")]);
    }
    apps.push(
        "SELECT name,health_status,sync_status FROM argocd.applications WHERE name='app42'".into(),
    );
    vec![
        Case{name:"startup",args:vec!["SELECT 1 AS n".into()],rows:json!([{"n":1}]),requests:0},
        Case{name:"catalog",args:vec!["--portal".into(),"examples/reference-portal".into(),
            "SELECT s.id,s.owner,a.outcome FROM catalog.services s JOIN standards.assessments a ON a.subject=s.id WHERE a.standard='github-app-hygiene' AND s.id='repository:payments-api'".into()],
            rows:json!([{"id":"repository:payments-api","owner":"group:payments","outcome":"pass"}]),requests:0},
        Case{name:"workspace",args:vec!["--workspace".into(),dir.display().to_string(),
            "SELECT count(*) AS pairs FROM workspace.files s JOIN workspace.files t ON t.path=replace(s.path,'src/','tests/') WHERE s.path LIKE 'src/%'".into()],
            rows:json!([{"pairs":10000}]),requests:0},
        Case{name:"keyed",args:apps,rows:json!([{"name":"app42","health_status":"Healthy","sync_status":"Synced"}]),requests:1},
    ]
}

fn sample(bin: &str, case: &Case, url: &str, calls: &AtomicUsize) -> Value {
    let before = calls.load(Ordering::SeqCst);
    let mut command = Command::new(bin);
    command
        .arg("sql")
        .args(&case.args)
        .env_remove("ARGOCD_TOKEN")
        .env("ARGOCD_URL", url)
        .env("NO_PROXY", "127.0.0.1")
        .stdout(Stdio::piped());
    let start = Instant::now();
    let mut child = command.spawn().unwrap();
    // Each expected response fits in one pipe buffer. Drain unexpected large responses too.
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut buf = vec![];
        stdout.read_to_end(&mut buf).unwrap();
        buf
    });
    let path = format!("/proc/{}/status", child.id());
    let mut peak = 0;
    loop {
        if let Ok(status) = std::fs::read_to_string(&path)
            && let Some(line) = status.lines().find(|s| s.starts_with("VmHWM:"))
        {
            peak = peak.max(
                line.split_whitespace()
                    .nth(1)
                    .unwrap()
                    .parse::<u64>()
                    .unwrap(),
            );
        }
        if let Some(exit) = child.try_wait().unwrap() {
            assert!(exit.success(), "{}: {exit}", case.name);
            break;
        }
        if start.elapsed().as_secs() > 30 {
            let _ = child.kill();
            let _ = child.wait();
            panic!("case timed out")
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    let buf = reader.join().unwrap();
    let elapsed = start.elapsed().as_micros();
    let out: Value = serde_json::from_slice(&buf).unwrap();
    let actual = calls.load(Ordering::SeqCst) - before;
    assert!(
        valid(&out, &case.rows, actual, case.requests),
        "{}: {actual} requests, {out}",
        case.name
    );
    assert!(peak > 0, "Linux /proc required");
    json!({"us":elapsed,"peak_kib":peak,"requests":actual,"rows":out["rows"]})
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--controls"] {
        println!("{}", controls());
        return;
    }
    assert_eq!(args.len(), 2, "supply SQLite and DataFusion binaries");
    let dir = tempfile::tempdir().unwrap();
    fixture(dir.path());
    let (url, calls) = endpoint();
    let mut report = json!({});
    let names = ["sqlite", "datafusion"];
    for i in 0..2 {
        report[names[i]]["bytes"] = json!(std::fs::metadata(&args[i]).unwrap().len());
        report[names[i]]["sha256"] = json!(sha(&std::fs::read(&args[i]).unwrap()));
    }
    for case in cases(dir.path()) {
        let mut samples = [vec![], vec![]];
        for round in 0..=8 {
            for i in [round % 2, 1 - round % 2] {
                let row = sample(&args[i], &case, &url, &calls);
                if round > 0 {
                    samples[i].push(row)
                }
            }
        }
        for (i, arm) in samples.iter().enumerate() {
            let median = |k: &str| {
                let mut nums = arm
                    .iter()
                    .map(|x| x[k].as_u64().unwrap())
                    .collect::<Vec<_>>();
                nums.sort();
                (nums[3] + nums[4]) as f64 / 2.0
            };
            report[names[i]][case.name] = json!({"median_us":median("us"),"median_peak_kib":median("peak_kib"),"samples":arm});
        }
    }
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
