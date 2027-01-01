//! Measure four reads of the reference portal in four CLI processes or one batch.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{path::Path, process::Command, time::Instant};

const QUERIES: [&str; 4] = [
    "SELECT count(*) AS n FROM catalog.entities",
    "SELECT owner FROM catalog.services WHERE id='repository:payments-api'",
    "SELECT outcome FROM standards.assessments WHERE standard='github-app-hygiene' AND subject='repository:payments-api'",
    "SELECT count(*) AS n FROM catalog.relations",
];

fn expected() -> Value {
    json!([[{"n":21}],[{"owner":"group:payments"}],[{"outcome":"pass"}],[{"n":4}]])
}

fn complete(doc: &Value) -> bool {
    doc["http_reads"] == 0
        && doc["ok"] == true
        && doc["incomplete"] == false
        && doc["offline"] == false
}
fn valid(doc: &Value) -> bool {
    complete(doc) && doc["results"] == expected()
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn controls() -> Value {
    let mut doc =
        json!({"ok":true,"incomplete":false,"offline":false,"http_reads":0,"results":expected()});
    let good = valid(&doc);
    doc["incomplete"] = json!(true);
    let partial = valid(&doc);
    doc["incomplete"] = json!(false);
    doc["results"][2][0]["outcome"] = json!("fail");
    let wrong = valid(&doc);
    json!({"good":good,"partial":partial,"wrong":wrong,
        "benchmarkSha256":hex(include_bytes!("sql_batch_benchmark.rs"))})
}

fn query(bin: &str, args: &[&str]) -> Value {
    let out = Command::new(bin)
        .args([
            "sql",
            "--portal",
            "examples/reference-portal",
            "--budget",
            "0",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(complete(&data));
    data
}

fn sample(bin: &str, file: &Path, batch: bool) -> u128 {
    let start = Instant::now();
    if batch {
        let doc = query(bin, &["--batch", file.to_str().unwrap()]);
        assert!(valid(&doc), "{doc}");
    } else {
        for (i, sql) in QUERIES.iter().enumerate() {
            let doc = query(bin, &[sql]);
            assert_eq!(doc["rows"], expected()[i]);
        }
    }
    start.elapsed().as_micros()
}

fn main() {
    let bin = std::env::args().nth(1).expect("CLI path or --controls");
    if bin == "--controls" {
        println!("{}", controls());
        return;
    }
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), serde_json::to_vec(&QUERIES).unwrap()).unwrap();
    let mut samples = [vec![], vec![]];
    for pair in 0..=8 {
        for i in [pair % 2, 1 - pair % 2] {
            let us = sample(&bin, file.path(), i == 1);
            if pair > 0 {
                samples[i].push(us);
            }
        }
    }
    let median = |mut v: Vec<u128>| {
        v.sort();
        (v[3] + v[4]) as f64 / 2.0
    };
    let times = samples.clone().map(median);
    let digest = hex(&std::fs::read(&bin).unwrap());
    println!(
        "{}",
        json!({"sha256":digest,"controls":controls(),"rows":expected(),"separate_us":samples[0],
        "batch_us":samples[1],"separate_median_us":times[0],"batch_median_us":times[1]})
    );
}
