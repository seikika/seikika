//! Exercise the published fixture report in every first-party connector example.
//! Only accept the two documented CLI forms. Markdown is never shell input.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;

#[test]
fn worked_examples_expose_the_subject_of_the_operators_decision() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guides = root.join("npm/site/src/content/docs/connectors");
    let mut seen = 0;
    for entry in fs::read_dir(root.join("crates")).unwrap() {
        let entry = entry.unwrap();
        let file = entry.file_name();
        let Some(name) = file
            .to_str()
            .and_then(|n| n.strip_prefix("seikika-connector-"))
        else {
            continue;
        };
        seen += 1;
        let guide = fs::read_to_string(guides.join(name).join("example.md")).unwrap();
        let line = guide
            .lines()
            .find(|l| l.starts_with("seikika report "))
            .unwrap();
        let words: Vec<_> = line.split_whitespace().collect();
        let temp = tempfile::tempdir().unwrap();
        let html = temp.path().join("example.html");
        let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
        command.current_dir(&root).arg("report");
        let portal = words[2];
        assert!(portal.starts_with("examples/") || portal.starts_with("packages/"));
        assert!(!portal.contains(".."));
        command.args([portal, "--fixtures"]);
        let rendered = match words[3..] {
            ["--fixtures", "--all"] => {
                command.arg("--all");
                false
            }
            ["--fixtures", "-o", "html", "--out", file] if file.ends_with(".html") => {
                command.args(["-o", "html", "--out"]).arg(&html);
                true
            }
            _ => panic!("review the changed fixture recipe in {name}: {line}"),
        };
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{line}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = if rendered {
            fs::read_to_string(html).unwrap()
        } else {
            String::from_utf8(output.stdout).unwrap()
        };
        check(name, &report);
    }
    assert!(seen > 0);
}

/// Backstage's own sample radar writes `HOLD`, so the example's rule may not depend on the case.
#[test]
fn the_radar_rule_finds_entries_on_hold_however_the_file_spells_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("examples/tool-panels");
    let packages = root.join("packages").canonicalize().unwrap();
    let manifest = fs::read_to_string(example.join("seikika.yaml")).unwrap();
    let radar = fs::read_to_string(example.join("fixtures/tech-radar.ndjson")).unwrap();
    for ring in ["Hold", "HOLD", "hold"] {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir(temp.path().join("fixtures")).unwrap();
        let here = manifest.replace("../../packages", packages.to_str().unwrap());
        fs::write(temp.path().join("seikika.yaml"), here).unwrap();
        let respelled = radar.replace("\"Hold\"", &format!("\"{ring}\""));
        fs::write(temp.path().join("fixtures/tech-radar.ndjson"), respelled).unwrap();
        fs::write(
            temp.path().join("radar.test.yaml"),
            "name: radar\nassert:\n  - name: only the entry without a reason fails\n    expect: >-\n      \
             score('radar-advice', 'technology:force-push').rules['says-why'] == 'fail' &&\n      \
             score('radar-advice', 'technology:mongodb').rules['says-why'] == 'pass' &&\n      \
             score('radar-advice', 'technology:kotlin').rules['says-why'] == 'pass'\n",
        )
        .unwrap();
        let mut portal = fs::OpenOptions::new()
            .append(true)
            .open(temp.path().join("seikika.yaml"))
            .unwrap();
        writeln!(portal, "tests: [radar.test.yaml]").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("test")
            .arg(temp.path())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{ring}: {said}");
        assert!(said.contains("1 passed, 0 failed"), "{ring}: {said}");
    }
}

/// An observation in the report data, independent of labels in the embedded UI.
fn check(name: &str, report: &str) {
    if name == "backstage" {
        assert!(report.contains("**bronze** `component:acme/design-system`: in-a-system"));
        return;
    }
    let data = report
        .split_once(r#"<script id="seikika-report-data" type="application/json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    let doc: serde_json::Value = serde_json::from_str(data).unwrap();
    let fields = &doc["entities"];
    let scores = &doc["scores"];
    let production = &fields["service-environment:seikika-demo@production"]["fields"];
    match name {
        "argocd" => assert_eq!(
            scores["delivery"]["application:argocd.guestbook"]["rules"]["in-sync"],
            "fail"
        ),
        "assessments" => assert_eq!(
            scores["review-scorecard"]["scorecard:meta-package-test/open-finding"]["rules"]["no-open-findings"],
            "fail"
        ),
        "cloudflare" => assert_eq!(
            production["deployments"]["recent"][0]["versions"][0]["percentage"],
            80
        ),
        "federation" => assert_eq!(
            scores["repo-hygiene"]["repository:seikika/no-codeowners"]["rules"]["has-codeowners"],
            "fail"
        ),
        "git-files" => assert_eq!(
            fields["repository:payments-api"]["provenance"]["ownerClaim"],
            "git:catalog-info"
        ),
        "github" => assert_eq!(
            scores["ownership"]["repository:checkout-web"]["rules"]["branch-protected"],
            "fail"
        ),
        "gitlab" => assert_eq!(
            fields["project:71"]["fields"]["path"],
            "acme/commerce/payments/platform/store"
        ),
        "grafana" => {
            let metrics = production["metrics"]["metrics"].as_array().unwrap();
            let metric = |id: &str| metrics.iter().find(|m| m["id"] == id).unwrap();
            assert_eq!(metric("unreported")["status"], "no-data");
            assert_eq!(
                metric("unreported").get("value"),
                Some(&serde_json::Value::Null)
            );
            assert_eq!(metric("zero")["status"], "ok");
            assert_eq!(metric("zero")["value"], 0);
        }
        "http" => assert_eq!(
            scores["radar-advice"]["technology:force-push"]["rules"]["says-why"],
            "fail"
        ),
        "kubernetes" => assert_eq!(
            scores["runtime"]["workload:production/payments/Deployment/payments-worker"]["rules"]["runs"],
            "fail"
        ),
        "port" => assert_eq!(
            scores["port-entity-implementation"]["portentity:acme/service/team~2Fledger"]["rules"]
                ["assigned-team"],
            "fail"
        ),
        "runner" => assert!(
            scores["py-lint"]["py-lint:app/messy.py"]["evidence"]["no-findings"][0]
                .as_str()
                .unwrap()
                .contains("line 3: F401")
        ),
        "scim" => assert_eq!(
            fields["group:checkout"]["fields"]["members"],
            serde_json::json!(["bob"])
        ),
        "singer" => assert_eq!(
            scores["operable"]["service:mailer"]["rules"]["has-runbook"],
            "fail"
        ),
        "tokei" => assert!(
            fields["language:typescript"]["fields"]["units"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!("unit:npm/services/web"))
        ),
        "workspace" => assert_eq!(
            fields["doc:README.md"]["fields"]["brokenLinks"][0],
            "docs/runbook.md"
        ),
        _ => panic!("add an expected observation for {name}"),
    }
}
