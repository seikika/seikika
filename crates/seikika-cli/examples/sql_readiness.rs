//! Exercise the built CLI in the maintainer checkout. Emit a runner record
//! containing only stable decisions and the reviewed source identity.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Probe {
    bin: PathBuf,
}

impl Probe {
    fn run(&self, args: &[&str], code: i32) -> Result<(Value, Value)> {
        let out = Command::new(&self.bin)
            .args(["sql", "--metrics", "--budget", "0"])
            .args(args)
            .env_remove("GITHUB_TOKEN")
            .env_remove("ARGOCD_TOKEN")
            .output()?;
        if out.status.code() != Some(code) {
            return Err(format!("expected exit {code}, got {}", out.status).into());
        }
        let event: Value = serde_json::from_slice(
            out.stderr
                .split(|b| *b == b'\n')
                .next()
                .ok_or("missing metric")?,
        )?;
        if event["event"] != "seikika.sql.v1" || event["http_reads"] != 0 {
            return Err("missing SQL metric or unexpected HTTP".into());
        }
        let data = if code == 2 && out.stdout.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&out.stdout)?
        };
        Ok((data, event))
    }

    fn checkout(&self) -> Result<bool> {
        let sql = "SELECT
             (SELECT count(*) FROM catalog.entities WHERE kind='Assessment') AS assessments,
             (SELECT count(*) FROM workspace.files
                WHERE path='crates/seikika-cli/src/sql.rs') AS tracked";
        let (doc, _) = self.run(&["--workspace", ".", "--portal", ".seikika", sql], 0)?;
        Ok(doc["rows"][0]["tracked"] == 1
            && doc["rows"][0]["assessments"]
                .as_u64()
                .is_some_and(|n| n > 0))
    }

    fn controls(&self) -> Result<bool> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("batch.json");
        let queries = [
            "SELECT subject,outcome FROM standards.assessments
             WHERE subject IN ('proposal:reference','proposal:no-task')
             AND rule='explicit-task' ORDER BY subject",
            "SELECT count(*) AS n FROM catalog.entities WHERE id='proposal:reference'",
        ];
        std::fs::write(&file, serde_json::to_vec(&queries)?)?;
        let (doc, evt) = self.run(
            &[
                "--batch",
                file.to_str().ok_or("path")?,
                "--portal",
                ".seikika/author-benchmark",
            ],
            0,
        )?;
        Ok(evt["queries"] == 2
            && doc["results"]
                == json!([
                    [{"subject":"proposal:no-task","outcome":"fail"},{"subject":"proposal:reference","outcome":"pass"}],
                    [{"n":1}]
                ]))
    }

    fn migrate(&self) -> Result<bool> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("new.json");
        let output = file.to_str().ok_or("path")?;
        let legacy = "crates/seikika-cli/tests/fixtures/sqlite-v1.json";
        let (_, rejected) = self.run(
            &[
                "--migrate",
                legacy,
                "--capture",
                output,
                "SELECT 'repository:payments-api' AS subject, 0 AS passed",
            ],
            2,
        )?;
        if file.exists() || rejected["last_stage"] != "result" {
            return Ok(false);
        }
        let (saved, _) = self.run(
            &[
                "--migrate",
                legacy,
                "--capture",
                output,
                "SELECT 'repository:payments-api' AS subject, coalesce(NULL,1) AS passed",
            ],
            0,
        )?;
        let (doc, _) = self.run(&["--replay", output], 0)?;
        Ok(doc["offline"] == true
            && doc["rows"] == saved["rows"]
            && doc["rows"]
                == json!([{"subject":"repository:payments-api","outcome":"pass","standard":"legacy","passed":1}]))
    }

    fn budget(&self) -> Result<bool> {
        let sql = "SELECT full_name AS subject, coalesce(archived,1) AS passed
                   FROM github.repositories";
        let (doc, event) = self.run(
            &["--github", "example/fixture", "--standard", "unknown", sql],
            1,
        )?;
        Ok(doc["rows"][0]["outcome"] == "unknown"
            && doc["incomplete"] == true
            && event["observation_errors"] == 1
            && event["status"] == "failed")
    }

    fn isolation(&self) -> Result<bool> {
        for query in [
            "DROP TABLE catalog.entities",
            "SELECT * FROM read_csv('Cargo.toml')",
            "SELECT 1; SELECT 2",
        ] {
            let (out, event) = self.run(&[query], 2)?;
            if !out.is_null() || event["last_stage"] != "plan" {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn telemetry(&self) -> Result<bool> {
        let (data, event) = self.run(&["SELECT 'probe_marker' AS marker"], 0)?;
        Ok(data["rows"][0]["marker"] == "probe_marker"
            && !event.to_string().contains("probe_marker")
            && event["output_rows"] == 1
            && event["status"] == "ok"
            && event["stages_us"]["execute"].is_number())
    }
}

// Bind manual assessment freshness to SQL sources, contract tests, dependencies
// and the actual probe decisions. Rebuild before evaluating the portal.
fn fingerprint(data: &Value) -> Result<String> {
    let mut digest = Sha256::new();
    let mut paths = std::fs::read_dir("crates/seikika-cli/src/sql")?
        .map(|e| e.map(|v| v.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.retain(|p| p.extension().is_some_and(|s| s == "rs"));
    paths.sort();
    paths.extend(
        [
            "examples/reference-portal/seikika.yaml",
            "examples/reference-portal/fixtures/git-files.ndjson",
            "examples/reference-portal/fixtures/github.ndjson",
            "examples/reference-portal/fixtures/idp.ndjson",
            "examples/reference-portal/fixtures/native.json",
            "Cargo.lock",
            "Cargo.toml",
            "crates/seikika-cli/src/main.rs",
            "crates/seikika-cli/src/entry.rs",
            "crates/seikika-cli/src/query.rs",
            "scripts/check-cli-size.sh",
            "benchmark/sql-packaging.mts",
            "examples/sql-standards/duckdb-engine.mjs",
            "examples/cloudflare-containers/sql-staging/Dockerfile",
            "examples/cloudflare-containers/sql-staging/wrangler.toml",
            "examples/cloudflare-containers/sql-staging/worker.mjs",
            "examples/cloudflare-containers/sql-staging/server.mjs",
            "examples/cloudflare-containers/sql-staging/test.mjs",
            "crates/seikika-cli/Cargo.toml",
            "crates/seikika-cli/src/sql.rs",
            "crates/seikika-cli/tests/sql.rs",
            "crates/seikika-cli/tests/sql_core.rs",
            "crates/seikika-cli/tests/fixtures/sqlite-v1.json",
            "crates/seikika-cli/examples/sql_readiness.rs",
            "crates/seikika-cli/examples/sql_benchmark.rs",
            "crates/seikika-cli/examples/sql_batch_benchmark.rs",
            "scripts/m3-acceptance.sh",
            "scripts/tool-panels-acceptance.sh",
            ".seikika/sql/standards.yaml",
            ".seikika/sql/shadow.yaml",
            "scripts/check-sql-readiness.mjs",
            ".seikika/sql/seikika.yaml",
            ".seikika/sql/checks.test.yaml",
            ".seikika/sql/fixtures/probes.ndjson",
        ]
        .map(PathBuf::from),
    );
    for path in paths {
        digest.update(path.to_string_lossy().as_bytes());
        digest.update(Sha256::digest(std::fs::read(path)?));
    }
    digest.update(serde_json::to_vec(data)?);
    // The assessment v1 subjectHash is a 12-character change identifier.
    Ok(digest.finalize()[..6]
        .iter()
        .map(|n| format!("{n:02x}"))
        .collect())
}

fn main() -> Result<()> {
    let exe = std::env::current_exe()?;
    let bin = exe
        .parent()
        .and_then(Path::parent)
        .ok_or("missing CLI directory")?
        .join(format!("seikika{}", std::env::consts::EXE_SUFFIX));
    let probe = Probe { bin };
    let mut data = json!({
        "id": "engine",
        "checkout": probe.checkout()?,
        "controls": probe.controls()?,
        "migration": probe.migrate()?,
        "budget": probe.budget()?,
        "isolation": probe.isolation()?,
        "telemetry": probe.telemetry()?,
    });
    data["hash"] = json!(fingerprint(&data)?);
    println!(
        "{}",
        json!({"type":"record","externalId":"sql:engine","kind":"probe","data":data})
    );
    Ok(())
}
