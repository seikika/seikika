//! Validation of fixture files: `fixtures/<connector>.ndjson` lines are connector messages
//! (crates/seikika-model/schema/connector-messages.schema.json), and record kinds must be declared by that connector.

use crate::diagnostics::Diagnostic;
use crate::manifest::Manifest;
use crate::schema;
use serde_json::Value;
use std::path::Path;

/// Validate every `fixtures/*.ndjson` file under `root`. Returns (messages checked, diagnostics).
pub fn validate_fixtures(root: &Path, manifest: Option<&Manifest>) -> (usize, Vec<Diagnostic>) {
    let dir = root.join("fixtures");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "ndjson"))
        .collect();
    files.sort();
    let (mut count, mut out) = (0, Vec::new());
    for path in files {
        let rel = format!(
            "fixtures/{}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        let connector = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let declared = manifest.and_then(|m| m.connectors.iter().find(|c| c.name == connector));
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                out.push(diag("fixture.io", &rel, "", e.to_string()));
                continue;
            }
        };
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            count += 1;
            let at = format!(":{}", i + 1);
            let msg: Value = match serde_json::from_str(line) {
                Ok(v) => v,
                Err(e) => {
                    out.push(diag("fixture.json", &rel, &at, e.to_string()));
                    continue;
                }
            };
            for (ptr, m) in schema::errors(schema::connector_messages(), &msg) {
                out.push(diag("fixture.schema", &rel, &format!("{at}{ptr}"), m));
            }
            if let (Some(c), Some("record"), Some(kind)) = (
                declared,
                msg.get("type").and_then(Value::as_str),
                msg.get("kind").and_then(Value::as_str),
            ) && !c.records.iter().any(|r| r == kind)
            {
                out.push(diag(
                    "fixture.record-kind",
                    &rel,
                    &at,
                    format!("record kind {kind} is not declared by connector {connector}"),
                ));
            }
        }
    }
    (count, out)
}

fn diag(code: &'static str, file: &str, path: &str, message: String) -> Diagnostic {
    Diagnostic {
        code,
        file: file.to_string(),
        path: path.to_string(),
        message,
    }
}

/// Group CEL suites by their independent fixture source. The empty key is the
/// original portal inventory. A named set cannot select a path outside the portal.
pub fn fixture_sets(
    root: &Path,
    files: &[String],
) -> Result<std::collections::BTreeMap<String, Vec<String>>, Diagnostic> {
    let mut sets = std::collections::BTreeMap::<String, Vec<String>>::new();
    for file in files {
        let error = |message: String| diag("fixture.set", file, "/fixtureSet", message);
        let text = std::fs::read_to_string(root.join(file)).map_err(|e| error(e.to_string()))?;
        let suite: serde_norway::Value =
            serde_norway::from_str(&text).map_err(|e| error(e.to_string()))?;
        let name = if let Some(selector) = suite.get("fixtureSet") {
            let name = selector.as_str().unwrap_or_default();
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            {
                return Err(error(
                    "use a nonempty fixture set name with letters, digits, - or _".into(),
                ));
            }
            if suite.get("runs").is_some()
                || !suite
                    .get("assert")
                    .and_then(|v| v.as_sequence())
                    .is_some_and(|v| !v.is_empty())
            {
                return Err(error(
                    "a named fixture set requires CEL assertions and cannot contain action runs"
                        .into(),
                ));
            }
            if !sets.contains_key(name) {
                check_set(root, name).map_err(error)?;
            }
            name
        } else {
            ""
        };
        sets.entry(name.to_owned()).or_default().push(file.clone());
    }
    Ok(sets)
}

fn check_set(root: &Path, name: &str) -> Result<(), String> {
    let mut dir = root.to_owned();
    for part in ["fixture-sets", name, "fixtures"] {
        dir.push(part);
        if dir.is_symlink() || !dir.is_dir() {
            return Err(format!(
                "expected a fixture directory at {} (no symlinks)",
                dir.display()
            ));
        }
    }
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_symlink() || !path.is_file() {
            return Err(format!(
                "expected a regular fixture file at {}",
                path.display()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn validation_counts_each_inventory_once_and_names_its_input() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(
            root.join("seikika.yaml"),
            r#"apiVersion: seikika.com/v1alpha1
portal: {name: sizes, owner: group:a, seikika: "0.17"}
tests: [first.yaml, second.yaml]
"#,
        )
        .unwrap();
        let inputs = root.join("fixture-sets/small/fixtures");
        fs::create_dir_all(&inputs).unwrap();
        for file in ["first.yaml", "second.yaml"] {
            fs::write(
                root.join(file),
                "name: sample\nfixtureSet: small\nassert: [{name: empty, expect: 'true'}]",
            )
            .unwrap();
        }
        fs::write(inputs.join("sample.ndjson"), "bad json").unwrap();
        let report = crate::validate_portal(root).unwrap();
        assert_eq!(report.messages, 1);
        assert!(
            report.errors.iter().any(|d| d.code == "fixture.json"
                && d.file == "fixture-sets/small/fixtures/sample.ndjson")
        );
        for selector in ["../other", "null", "missing", "/tmp", "small\nruns: []"] {
            fs::write(
                root.join("first.yaml"),
                format!("fixtureSet: {selector}\nassert: [{{name: empty, expect: 'true'}}]"),
            )
            .unwrap();
            let report = crate::validate_portal(root).unwrap();
            assert!(
                report.errors.iter().any(|d| d.code == "fixture.set"),
                "{selector}"
            );
        }
        fs::create_dir(inputs.join("nested")).unwrap();
        assert!(fixture_sets(root, &["second.yaml".into()]).is_err());
    }
}
