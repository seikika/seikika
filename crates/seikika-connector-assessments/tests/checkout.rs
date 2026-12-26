//! Quotes and citations resolve from the portal's checkout, as they do for `seikika assess check`,
//! whichever directory the connector runs in (#788).

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// The assessment records the connector reports when it runs in `cwd` for the portal at `portal`,
/// by external id.
fn records(cwd: &Path, portal: &str) -> BTreeMap<String, Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_seikika-connector-assessments"))
        .current_dir(cwd)
        .env(
            "SEIKIKA_CONNECTOR_CONFIG",
            json!({"root": ".", "assessments": ["**/assessments/*.yaml"],
                   "assessmentManifest": portal})
            .to_string(),
        )
        .envs([seikika_connect::STDIO_PROTOCOL])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let resync = json!({"type": "command", "id": "1", "command": "resync", "kind": "assessment"});
    writeln!(child.stdin.take().unwrap(), "{resync}").unwrap(); // then end of input
    let output = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| message["type"] == "record" && message["kind"] == "assessment")
        .map(|message| {
            let id = message["externalId"].as_str().unwrap().to_owned();
            (id, message["data"].clone())
        })
        .collect()
}

#[test]
fn a_nested_portal_resolves_quotes_from_the_checkout_in_every_directory() {
    let dir = tempfile::tempdir().unwrap();
    let portal = dir.path().join("billing");
    for sub in ["assessments", "src"] {
        std::fs::create_dir_all(portal.join(sub)).unwrap();
    }
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .arg(dir.path())
            .status()
            .unwrap()
            .success()
    );
    std::fs::write(portal.join("src/receipt.py"), "return price - tax\n").unwrap();
    std::fs::write(
        portal.join("seikika.yaml"),
        "apiVersion: seikika.com/v1alpha1\n\
         portal: {name: demo, title: Demo, owner: group:a, seikika: \"0.1\"}\n",
    )
    .unwrap();
    // The subject, and a review of it that cites the subject's own file.
    let save = |file: &str, entity: &str, rubric: &str, path: &str, text: &str| {
        std::fs::write(
            portal.join("assessments").join(file),
            format!(
                "apiVersion: seikika.com/assessment/v1\nentity: {entity}\nrubric: {rubric}\n\
                 subjectHash: \"0123456789ab\"\nassessor: {{kind: agent, name: test}}\n\
                 at: \"2026-12-25\"\nverdicts:\n  - criterion: c\n    verdict: fail\n    \
                 reason: See {path}.\n    suggestion: Add it.\n    \
                 quotes: [{{path: {path}, line: 1, text: \"{text}\"}}]\n"
            ),
        )
        .unwrap();
    };
    let everywhere = || {
        [
            records(dir.path(), "billing"),
            records(&portal, "."),
            records(&portal, "seikika.yaml"),
        ]
    };
    let (subject, review) = (
        "assessment:r/receipt:a",
        "assessment:assessment-quality/assessment:r/receipt:a",
    );
    save(
        "review.yaml",
        subject,
        "assessment-quality",
        "billing/assessments/a.yaml",
        "return price - tax",
    );

    save(
        "a.yaml",
        "receipt:a",
        "r",
        "billing/src/receipt.py",
        "return price - tax",
    );
    for found in everywhere() {
        assert_eq!(found[subject]["unverifiedQuotes"], json!([]));
        assert_eq!(found[subject]["cited"], json!(["billing/src/receipt.py"]));
        assert_eq!(
            found[review]["groundedIn"],
            json!(["billing/assessments/a.yaml"])
        );
    }
    save(
        "a.yaml",
        "receipt:a",
        "r",
        "src/receipt.py",
        "return price - tax",
    );
    for missing in everywhere() {
        assert_eq!(
            missing[subject]["unverifiedQuotes"],
            json!(["c: src/receipt.py is not a readable text file; \
                    quote paths start at the root of the Git checkout"])
        );
        assert_eq!(missing[subject]["cited"], json!([]));
    }
}
