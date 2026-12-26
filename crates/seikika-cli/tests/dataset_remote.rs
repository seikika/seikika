//! Exercise remote dataset reads with real files, loopback and adapter processes.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: org, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [project]}
kinds:
  - name: Project
    identityFrom: [connector:inventory]
    fields: {tier: {type: integer}}
    sources: {default: [connector:inventory]}
    map:
      - from: inventory/project
        id: "'project:' + record.name"
        set: "{'tier': record.tier}"
scorecards:
  - name: quality
    kind: Project
    owner: group:owners
    levels: [gold]
    rules:
      - {name: critical, level: gold, check: "entity.tier == 1", fix: "Check tier."}
"#;
const ROW: &str = r#"{"type":"record","kind":"project","externalId":"project:api","data":{"name":"api","tier":1}}"#;

fn digest(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn init(root: &Path, origin: Value) -> String {
    fs::write(root.join("origin.json"), origin.to_string()).unwrap();
    fs::write(root.join("seikika.yaml"), PORTAL).unwrap();
    fs::create_dir(root.join("store")).unwrap();
    let hash = digest(ROW.as_bytes());
    fs::write(root.join(format!("store/{hash}.ndjson")), ROW).unwrap();
    let manifest=json!({"format":"seikika.dataset/1","issuer":"ci","scope":"team","id":"sample","portal":"org",
        "state":{"scheme":"sql","value":"inventory-1"},"createdAt":seikika_connect::hub::now(),
        "extensions":{},"requires":[],"parts":[{"type":"seikika.records/1","source":"inventory","sha256":hash}]}).to_string();
    fs::write(root.join("store/dataset.json"), &manifest).unwrap();
    digest(manifest.as_bytes())
}

fn cli(root: &Path, pin: &str) -> Command {
    replay(root, pin, "sql:inventory-1")
}

fn replay(root: &Path, pin: &str, state: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_seikika"));
    c.current_dir(root).args([
        "report",
        ".",
        "-o",
        "json",
        "--skip",
        "seikika,seikika-assessments",
        "--input-state",
        state,
        "--dataset",
        "cache",
        "--dataset-origin",
        "origin.json",
        "--max-input-age",
        "3600",
        "--inputs-sha256",
        pin,
    ]);
    c
}

fn passed(out: Output) {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["scores"]["quality"]["project:api"]["level"], "gold");
}
fn refused(out: Output) {
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("secret-canary"));
}

#[test]
fn materializes_by_digest_and_never_replaces_corrupted_hits() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let pin = init(root, json!({"kind":"directory","path":"store"}));
    passed(cli(root, &pin).output().unwrap());
    assert_eq!(fs::read_dir(root.join("cache")).unwrap().count(), 2);
    let file = root.join(format!("cache/{pin}.json"));
    assert_eq!(
        fs::read(&file).unwrap(),
        fs::read(root.join("store/dataset.json")).unwrap()
    );
    fs::write(&file, "broken").unwrap();
    refused(cli(root, &pin).output().unwrap());
    assert_eq!(fs::read(&file).unwrap(), b"broken");
}

#[test]
fn protects_the_source_and_config_even_on_early_failure() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    init(root, json!({"kind":"directory","path":"store"}));
    for path in [
        "origin.json",
        "store/dataset.json",
        "store/other",
        "cache/other",
    ] {
        let before = fs::read(root.join(path)).ok();
        refused(
            cli(root, &"0".repeat(64))
                .args(["--verdict", path])
                .output()
                .unwrap(),
        );
        assert_eq!(fs::read(root.join(path)).ok(), before);
    }
}

#[test]
fn fetches_once_and_rechecks_state_even_on_a_warm_cache() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let script = r#"import os,sys,pathlib
assert "PRIVATE_TOKEN" not in os.environ
assert os.environ["ALLOWED"] == "read"
with open("calls","a") as f:
    print(sys.argv[1],file=f)
sys.stdout.buffer.write((pathlib.Path("store")/sys.argv[1]).read_bytes())"#;
    let pin = init(
        root,
        json!({"kind":"command","argv":["python3","-I","-c",script],"env":["ALLOWED"]}),
    );
    for _ in 0..2 {
        passed(
            cli(root, &pin)
                .env("PRIVATE_TOKEN", "secret-canary")
                .env("ALLOWED", "read")
                .output()
                .unwrap(),
        );
    }
    let log = fs::read_to_string(root.join("calls")).unwrap();
    assert_eq!(
        log,
        format!("dataset.json\n{}.ndjson\n", digest(ROW.as_bytes()))
    );
    fs::write(
        root.join("origin.json"),
        json!({"kind":"command","argv":["unavailable"]}).to_string(),
    )
    .unwrap();
    passed(cli(root, &pin).output().unwrap());
    refused(replay(root, &pin, "sql:inventory-2").output().unwrap());
    refused(cli(root, &"f".repeat(64)).output().unwrap());
}

#[test]
fn failed_fetch_cannot_publish_a_valid_prefix() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let script = r#"import sys,pathlib
print('secret-canary', file=sys.stderr)
sys.stdout.buffer.write((pathlib.Path("store")/sys.argv[1]).read_bytes())
sys.exit(1)"#;
    let pin = init(
        root,
        json!({"kind":"command","argv":["python3","-I","-c",script]}),
    );
    refused(cli(root, &pin).output().unwrap());
    assert!(!root.join(format!("cache/{pin}.json")).exists());
}

#[test]
fn malformed_pins_never_select_files_or_start_processes() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    init(
        root,
        json!({"kind":"command","argv":["python3","-I","-c","open('ran','w')"]}),
    );
    for bad in ["../store/dataset", "bad", &"A".repeat(64)] {
        refused(cli(root, bad).output().unwrap());
    }
    assert!(!root.join("ran").exists());
}

fn serve(root: &Path, status: u16) -> (String, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/export", listener.local_addr().unwrap());
    let store = root.join("store");
    let worker = std::thread::spawn(move || {
        let mut names = Vec::new();
        for _ in 0..if status == 200 { 2 } else { 1 } {
            let (mut stream, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
            let line = lines.next().unwrap();
            let file = line
                .strip_prefix("GET /export/")
                .unwrap()
                .strip_suffix(" HTTP/1.1")
                .unwrap();
            for header in lines.take_while(|s| !s.is_empty()) {
                assert!(!header.to_ascii_lowercase().contains("authorization"));
            }
            names.push(file.to_string());
            let data = if status == 200 {
                fs::read(store.join(file)).unwrap()
            } else {
                b"secret-canary".to_vec()
            };
            write!(stream,"HTTP/1.1 {status} Reply\r\nLocation: /secret-canary\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",data.len()).unwrap();
            stream.write_all(&data).unwrap();
        }
        names
    });
    (base, worker)
}

#[test]
fn fetches_pinned_http_objects_and_replays_without_the_server() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let (base, worker) = serve(root, 200);
    let pin = init(root, json!({"kind":"http","base":base}));
    passed(cli(root, &pin).output().unwrap());
    assert_eq!(
        worker.join().unwrap(),
        [
            "dataset.json".to_string(),
            format!("{}.ndjson", digest(ROW.as_bytes()))
        ]
    );
    passed(cli(root, &pin).output().unwrap());
}

#[test]
fn rejects_redirects_and_denials_without_caching_response_bodies() {
    for status in [302, 401, 403] {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let (base, worker) = serve(root, status);
        let pin = init(root, json!({"kind":"http","base":base}));
        let out = cli(root, &pin).output().unwrap();
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(&status.to_string()),
            "{out:?}"
        );
        refused(out);
        assert_eq!(worker.join().unwrap(), ["dataset.json"]);
        assert_eq!(fs::read_dir(root.join("cache")).unwrap().count(), 0);
    }
}

#[cfg(unix)]
fn fake(root: &Path, pin: &str, tool: &str, script: &str) -> Command {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join(tool);
    fs::write(&path, format!("#!/usr/bin/env python3\n{script}")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    let original = std::env::var_os("PATH").unwrap();
    let dirs = std::iter::once(root.to_path_buf()).chain(std::env::split_paths(&original));
    let mut c = cli(root, pin);
    c.env("PATH", std::env::join_paths(dirs).unwrap());
    c
}

#[test]
#[cfg(unix)]
fn s3_uses_the_operator_endpoint_and_only_object_reads() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let pin = init(
        root,
        json!({"kind":"s3","prefix":"s3://bucket/export/","endpoint":"https://objects.example"}),
    );
    let aws = r#"import os,sys,pathlib
assert sys.argv[1:5]==['--endpoint-url','https://objects.example','s3','cp']
assert sys.argv[5].startswith('s3://bucket/export/')
assert sys.argv[6:]==['-','--only-show-errors']
assert os.environ['AWS_EC2_METADATA_DISABLED']=='true'
assert 'AWS_ENDPOINT_URL' not in os.environ
sys.stdout.buffer.write(pathlib.Path("store",sys.argv[5].split("/")[-1]).read_bytes())"#;
    passed(
        fake(root, &pin, "aws", aws)
            .env("AWS_ENDPOINT_URL", "secret-canary")
            .output()
            .unwrap(),
    );
}

#[test]
#[cfg(unix)]
fn actions_reads_one_archive_and_rejects_duplicates() {
    let gh = r#"import io,sys,pathlib,zipfile
assert sys.argv[1:]==['api','--hostname','github.com','repos/team/repo/actions/artifacts/24/zip']
with open('calls','a') as f:
    f.write('x')
buf=io.BytesIO()
with zipfile.ZipFile(buf,'w',zipfile.ZIP_DEFLATED) as z:
    for p in pathlib.Path('store').iterdir():
        z.write(p,p.name)
    if pathlib.Path('duplicate').exists():
        z.write('store/dataset.json','dataset.json')
sys.stdout.buffer.write(buf.getvalue())"#;
    for duplicate in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let pin = init(
            root,
            json!({"kind":"github","repository":"team/repo","artifactId":24}),
        );
        if duplicate {
            fs::write(root.join("duplicate"), "").unwrap();
        }
        let out = fake(root, &pin, "gh", gh).output().unwrap();
        if duplicate {
            refused(out);
        } else {
            passed(out);
        }
        assert_eq!(fs::read(root.join("calls")).unwrap(), b"x");
    }
}

#[test]
#[cfg(unix)]
fn a_refused_actions_download_names_the_cause_without_repeating_the_response() {
    for (body, cause) in [
        (
            json!({"message":"API rate limit exceeded for secret-canary","status":"403"}),
            "download: HTTP 403, API rate limit exceeded. Try again after it resets",
        ),
        (
            json!({"message":"You have exceeded a secondary rate limit secret-canary","status":"429"}),
            "HTTP 429, API rate limit exceeded",
        ),
        (
            json!({"message":"secret-canary","status":"403"}),
            "HTTP 403. Check the token's Actions read access",
        ),
        (
            json!({"message":"API rate limit exceeded for secret-canary"}),
            "download: API rate limit exceeded. Try again",
        ),
        (
            json!({"message":"secret-canary","status":"401"}),
            "HTTP 401. Check that the token is valid",
        ),
        (
            json!({"message":"secret-canary","status":"200"}),
            "dataset adapter failed",
        ),
        (
            json!({"message":"secret-canary","status":"404"}),
            "HTTP 404. Check the repository",
        ),
        (
            json!({"message":"secret-canary","status":"410"}),
            "HTTP 410. The artifact has expired",
        ),
        (
            json!({"message":"secret-canary","status":"502"}),
            "HTTP 502\n",
        ),
        (
            json!({"message":"secret-canary","status":"secret-canary"}),
            "dataset adapter failed",
        ),
        (json!("secret-canary"), "dataset adapter failed"),
    ] {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let origin = json!({"kind":"github","repository":"team/repo","artifactId":24});
        let pin = init(root, origin);
        fs::write(root.join("body"), body.to_string()).unwrap();
        let gh = "import sys\nprint(open('body').read())\nprint('secret-canary', file=sys.stderr)\nsys.exit(1)";
        let out = fake(root, &pin, "gh", gh).output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(cause), "{stderr}");
        refused(out);
    }
}

#[test]
fn a_command_adapter_that_fails_never_has_its_output_interpreted() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let body = r#"print('{"message":"API rate limit exceeded","status":"403"}'); exit(1)"#;
    let origin = json!({"kind":"command","argv":["python3","-I","-c",body]});
    let pin = init(root, origin);
    let out = cli(root, &pin).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("dataset adapter failed"), "{stderr}");
    assert!(!stderr.contains("403"), "{stderr}");
    refused(out);
}

#[test]
fn a_bad_part_leaves_only_the_verified_root_and_retries_only_missing_bytes() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let pin = init(root, json!({"kind":"directory","path":"store"}));
    let key = format!("{}.ndjson", digest(ROW.as_bytes()));
    let part = root.join("store").join(&key);
    fs::write(&part, "secret-canary").unwrap();
    refused(cli(root, &pin).output().unwrap());
    assert!(root.join(format!("cache/{pin}.json")).exists());
    assert!(!root.join("cache").join(key).exists());
    fs::write(part, ROW).unwrap();
    fs::write(root.join("store/dataset.json"), "no longer available").unwrap();
    passed(cli(root, &pin).output().unwrap());
}

#[test]
fn planning_cannot_start_an_adapter() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let pin = init(
        root,
        json!({"kind":"command","argv":["python3","-I","-c","open('ran','w')"]}),
    );
    let out = cli(root, &pin).arg("--plan-inputs").output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(!root.join("ran").exists());
    assert!(!root.join("cache").exists());
}

#[test]
fn a_directory_origin_cannot_supply_controller_settings_or_policy() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let pin = init(root, json!({"kind":"directory","path":"store"}));
    fs::write(root.join("store/plan.json"), "{}").unwrap();
    let out = cli(root, &pin)
        .args(["--dataset-plan", "store/plan.json"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("outside the dataset origin"),
        "{out:?}"
    );
    refused(out);
    fs::rename(root.join("origin.json"), root.join("store/origin.json")).unwrap();
    let cmd = cli(root, &pin);
    let out = Command::new(cmd.get_program())
        .current_dir(root)
        .args(cmd.get_args().map(|s| {
            if s == "origin.json" {
                std::ffi::OsStr::new("store/origin.json")
            } else {
                s
            }
        }))
        .output()
        .unwrap();
    refused(out);
    assert!(!root.join("cache").exists());
}
