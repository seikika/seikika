//! Read declared YAML and JSON records, preserving the identifiers in the input.
use crate::contracts::Contracts;
use crate::data::{Source, sources};
use crate::measure;
use seikika_connect::facts::config;
use serde_json::{Value, json};
use std::cell::OnceCell;
use std::path::Path;

pub(crate) fn run() -> Result<(), String> {
    let cfg = measure::options(json!({}))?;
    let root = measure::root(&cfg);
    let paths = measure::paths(&root, &cfg)?;
    let ci = OnceCell::new();
    for source in sources(&cfg)? {
        for rel in paths.iter().filter(|p| config::matches(&source.globs, p)) {
            match records(&root, rel, &source, &ci) {
                Ok(rows) => {
                    for (id, data) in rows {
                        measure::record(&source.kind, &id, &data);
                    }
                }
                Err(e) => println!(
                    "{}",
                    json!({"type":"log","level":"warn","message":format!("{rel}: {e}")})
                ),
            }
        }
    }
    Ok(())
}

/// The records declared in one file: `(external id, data)`, or why the file was skipped.
fn records<'a>(
    root: &'a Path,
    rel: &str,
    src: &Source,
    ci: &OnceCell<Contracts<'a>>,
) -> Result<Vec<(String, Value)>, String> {
    let text = std::fs::read_to_string(root.join(rel)).map_err(|e| e.to_string())?;
    let doc: Value = serde_norway::from_str(&text).map_err(|e| e.to_string())?;
    let entries = doc.as_array().or_else(|| doc["records"].as_array());
    let mut out = Vec::new();
    for (i, e) in entries.into_iter().flatten().enumerate() {
        let Some(id) = e["id"].as_str() else {
            return Err(format!("entry {i} has no string `id`"));
        };
        let mut data = src.measure(root, rel, e);
        if !src.ci.is_empty() {
            ci.get_or_init(|| Contracts::read(root))
                .measure(e, &src.ci, &mut data);
        }
        out.push((format!("{}:{id}", src.kind), data));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch;

    #[test]
    fn contracts_sharing_a_workflow_only_see_their_own_jobs() {
        let tmp = scratch(&[
            (
                ".github/workflows/ci.yml",
                "jobs:
  unit: {steps: [{run: python unit.py}, {if: false, run: python api.py}]}
  api: {steps: [{run: python api.py}]}",
            ),
            (
                "contracts.yaml",
                "
- {id: one, ci: .github/workflows/ci.yml, tests: [api.py], ciCommands: {unit: [python unit.py]}}
- {id: two, ci: .github/workflows/ci.yml, tests: [api.py], ciCommands: {api: [python api.py]}}
- {id: three, ci: .github/workflows/ci.yml, tests: [api.py], ciCommands: {unit: [python api.py]}}
- {id: four, tests: [unit.py, api.py]}",
            ),
        ]);
        let root = tmp.path();
        let src = sources(&json!({"data":[{"kind":"contract","ci":["tests"]}]})).unwrap();
        let ci = OnceCell::new();
        let rows = records(root, "contracts.yaml", &src[0], &ci).unwrap();
        assert_eq!(rows[0].1["notInCi"], json!(["api.py"]));
        assert_eq!(rows[1].1["notInCi"], json!([]));
        assert_eq!(rows[1].1["ciCommands"], json!(["api: python api.py"]));
        assert_eq!(
            rows[2].1["notInCi"],
            json!(["unit: python api.py", "api.py"])
        );
        assert_eq!(rows[3].1["notInCi"], json!([]));
        std::fs::write(root.join(".github/workflows/ci.yml"), "jobs: {}").unwrap();
        assert_eq!(rows, records(root, "contracts.yaml", &src[0], &ci).unwrap());
        assert_ne!(
            rows,
            records(root, "contracts.yaml", &src[0], &OnceCell::new()).unwrap()
        );
    }

    #[test]
    fn declared_records_with_hash_and_missing_paths() {
        let tmp = scratch(&[
            ("docs/a.md", "# A"),
            (
                "stages.yaml",
                "records: [{id: m/build, docs: [docs/a.md#x, docs/gone.md], check: ci.yml}]",
            ),
            ("scripts/ok.sh", ""),
            (
                "cmds.yaml",
                "- {id: x, commands: [echo hi, 'A=1 ./scripts/ok.sh', cargo test, scripts/gone.sh]}",
            ),
            (
                ".github/workflows/ci.yml",
                "jobs:
  t:
    steps:
      - name: uses rust-toolchain.toml
        run: scripts/ok.sh --fast
      - uses: ./actions/report
        with: {portal: portal}",
            ),
            (
                "ci.yaml",
                "- {id: y, checks: [scripts/ok.sh, rust-toolchain.toml, actions/report/action.yml, portal/tests/a.yaml]}",
            ),
            (
                "named.yaml",
                "- {id: z, name: Pack, docs: [docs/a.md, docs/pack.md, docs/gone.md]}",
            ),
            ("docs/pack.md", "# How we pack"),
            ("bad.yaml", "- {name: no-id}"),
        ]);
        let dir = tmp.path();
        let mut src = sources(
            &json!({"data":[{"kind":"stage", "paths":["docs","check"], "commands":["commands"]}]}),
        )
        .unwrap()
        .remove(0);
        let ci = OnceCell::new();
        let read = |file, src: &Source| records(dir, file, src, &ci);
        let r = read("stages.yaml", &src).unwrap();
        assert_eq!(r[0].0, "stage:m/build");
        assert_eq!(r[0].1["missingPaths"], json!(["docs/gone.md", "ci.yml"]));
        assert_eq!(r[0].1["file"], "stages.yaml");
        assert_eq!(r[0].1["hash"].as_str().unwrap().len(), 12);
        src.hash_paths.push("docs".into());
        let before = read("stages.yaml", &src).unwrap();
        std::fs::write(dir.join("docs/a.md"), "# Changed").unwrap();
        let after = read("stages.yaml", &src).unwrap();
        assert_ne!(before[0].1["hash"], after[0].1["hash"]);
        src.hash_paths.clear();
        assert_eq!(r, read("stages.yaml", &src).unwrap());
        let r = read("cmds.yaml", &src).unwrap();
        assert_eq!(
            r[0].1["unresolvedCommands"],
            json!(["echo hi", "scripts/gone.sh"])
        );
        assert!(ci.get().is_none());
        src.ci.push("checks".into());
        src.naming.push("docs".into());
        let r = read("ci.yaml", &src).unwrap();
        assert_eq!(r[0].1["notInCi"], json!(["rust-toolchain.toml"]));
        let r = read("named.yaml", &src).unwrap();
        assert_eq!(r[0].1["notNaming"], json!(["docs/a.md"]));
        assert_eq!(r[0].1["namedIn"], json!(["docs/pack.md"]));
        assert!(read("bad.yaml", &src).is_err());
    }
}
