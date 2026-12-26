//! The self-portal pilot must not change the public command surface.
use std::process::Command;

#[test]
fn no_public_import_flag_or_ambient_evidence() {
    let cli = env!("CARGO_BIN_EXE_seikika");
    for cmd in [vec!["report"], vec!["assess", "check"]] {
        let help = Command::new(cli).args(&cmd).arg("--help").output().unwrap();
        assert!(help.status.success());
        assert!(!String::from_utf8_lossy(&help.stdout).contains("evidence-plan"));
        let old = Command::new(cli)
            .args(&cmd)
            .args(["--evidence-plan", "plan.json"])
            .output()
            .unwrap();
        assert_eq!(old.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&old.stderr).contains("unexpected argument"));
    }
}

#[cfg(all(unix, debug_assertions))]
mod pilot {
    use super::*;
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::path::Path;
    use std::process::Output;
    fn digest(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    const MANIFEST: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: seikika, owner: group:owners, seikika: "0.1"}
connectors:
  - name: rust-coverage
    package: builtin:runner
    runtime: in-image
    records: [crate-coverage]
kinds:
  - name: Crate
    identityFrom: [connector:rust-coverage]
    fields: {percent: {type: integer}}
    sources: {default: [connector:rust-coverage]}
    map:
      - {from: rust-coverage/crate-coverage, id: "'crate:' + record.name", set: "{'percent': record.linePercent}"}
scorecards:
  - name: quality
    kind: Crate
    owner: group:owners
    levels: [gold]
    rules:
      - {name: covered, level: gold, check: "entity.percent == 100", fix: "Cover code."}
"#;

    fn commit_component(repo: &Path) -> String {
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap())
                .args(args)
                .current_dir(repo)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        git(&["init", "-q"]);
        git(&["add", ".seikika"]);
        git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-qm",
            ".seikika",
        ]);
        git(&["rev-parse", "HEAD"])
    }

    fn setup(dir: &Path) -> Value {
        let repo = dir.join("checkout");
        let portal = repo.join(".seikika");
        fs::create_dir_all(&portal).unwrap();
        fs::write(portal.join("seikika.yaml"), MANIFEST).unwrap();
        let rev = commit_component(&repo);
        let task = "b".repeat(64);
        let at = seikika_connect::hub::rfc3339(seikika_connect::hub::now() - 10);
        let receipt =
            json!({"format":"internal-self-receipt","status":"completed","subject":rev,"task":task,
        "producer":"seikika-self-portal","attempt":"job-1","observedAt":at,
        "records":[{"type":"record","kind":"crate-coverage","externalId":"crate:one",
            "data":{"name":"one","linePercent":75}}]})
            .to_string();
        fs::write(dir.join("rust-coverage.json"), &receipt).unwrap();
        json!({"format":"internal-self-plan","portal":"seikika","checkout":rev,
        "root":repo.canonicalize().unwrap(),"job":["run","1","self"],"sources":[{
        "connector":"rust-coverage","component":".","subject":rev,"task":task,
        "maxAgeSeconds":7200,"expected":{"crate-coverage":["crate:one"]},
        "parts":[{"path":"rust-coverage.json","producer":"seikika-self-portal","attempt":"job-1",
                  "sha256":digest(receipt.as_bytes())}]}]})
    }

    fn command(dir: &Path, plan: &Value, args: &[&str]) -> Command {
        let path = dir.join("plan.json");
        let bytes = plan.to_string();
        fs::write(&path, &bytes).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_seikika"));
        c.current_dir(dir)
            .args(args)
            .args(["--skip", "seikika,seikika-assessments"])
            .env("SEIKIKA_INTERNAL_SELF_PLAN", path)
            .env("SEIKIKA_INTERNAL_SELF_SHA256", digest(bytes.as_bytes()))
            .env("SEIKIKA_CONNECTORS_DIR", dir)
            .env("GITHUB_RUN_ID", "run")
            .env("GITHUB_RUN_ATTEMPT", "1")
            .env("GITHUB_JOB", "self")
            .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES");
        c
    }

    const REPORT: &[&str] = &["report", "checkout/.seikika", "-o", "json"];

    fn rejected(out: Output) {
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert!(
            !String::from_utf8_lossy(&out.stderr).contains("cannot start"),
            "{out:?}"
        );
    }

    #[test]
    fn pilot_reuses_a_failed_measurement_without_publishing_a_contract() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let plan = setup(dir);
        for args in [
            REPORT,
            &["report", "checkout/.seikika", "--tree"],
            &[
                "assess",
                "check",
                "checkout/.seikika",
                "--queue",
                "--with-briefs",
                "-o",
                "json",
            ],
        ] {
            let out = command(dir, &plan, args).output().unwrap();
            assert!(out.status.success(), "{out:?}");
            assert!(String::from_utf8_lossy(&out.stderr).contains("\"reused\""));
            let value: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert!(value.get("evidence").is_none());
            if args[0] == "report" {
                assert_eq!(
                    value["scores"]["quality"]["crate:one"]["rules"]["covered"],
                    "fail"
                );
            }
        }
        // No rubric reads this connector, so a queue without briefs leaves its evidence unread too.
        let queue = ["assess", "check", "checkout/.seikika", "--queue"];
        let out = command(dir, &plan, &queue).output().unwrap();
        let notes = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{notes}");
        assert!(notes.contains("not running rust-coverage"), "{notes}");
        assert!(!notes.contains("\"reused\""), "{notes}");
        for flag in ["--fixtures", "--cache", "--update"] {
            rejected(command(dir, &plan, REPORT).arg(flag).output().unwrap());
        }
        rejected(
            command(
                dir,
                &plan,
                &[
                    "assess",
                    "check",
                    "checkout/.seikika",
                    "--queue",
                    "--run-manifest",
                    "run.json",
                ],
            )
            .output()
            .unwrap(),
        );
        let error: Value =
            serde_json::from_slice(&fs::read(dir.join("run.json")).unwrap()).unwrap();
        assert_eq!(error["status"], "error");
        assert_eq!(error["stage"], "evidence");
        assert!(error.get("evidence").is_none());
    }

    #[test]
    fn a_link_cannot_mix_the_pinned_manifest_with_other_portal_inputs() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let plan = setup(dir);
        fs::create_dir_all(dir.join("other/.seikika")).unwrap();
        std::os::unix::fs::symlink(
            dir.join("checkout/.seikika/seikika.yaml"),
            dir.join("other/.seikika/seikika.yaml"),
        )
        .unwrap();
        for args in [
            vec!["report", "other/.seikika"],
            vec!["assess", "check", "other/.seikika", "--queue"],
        ] {
            rejected(command(dir, &plan, &args).output().unwrap());
        }
    }

    #[test]
    fn an_absent_stale_or_corrupt_part_cannot_fall_back_to_live_execution() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let plan = setup(dir);
        for (field, value) in [
            ("/format", json!("seikika-evidence-plan/v1")),
            ("/checkout", json!("wrong")),
            ("/sources/0/subject", json!("different")),
            ("/sources/0/connector", json!("other")),
            ("/sources/0/component", json!("./child")),
            ("/sources/0/expected/crate-coverage", json!([])),
            ("/sources/0/parts/0/path", json!("../elsewhere")),
            ("/sources/0/parts/0/attempt", json!("other")),
            ("/sources/0/parts/0/sha256", json!("wrong")),
            ("/sources/0/maxAgeSeconds", json!(1)),
            ("/job/1", json!("2")),
            ("/root", json!("/elsewhere")),
        ] {
            let mut bad = plan.clone();
            *bad.pointer_mut(field).unwrap() = value;
            rejected(command(dir, &bad, REPORT).output().unwrap());
        }
        rejected(
            command(dir, &plan, REPORT)
                .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
                .output()
                .unwrap(),
        );
        rejected(
            command(dir, &plan, REPORT)
                .env("SEIKIKA_INTERNAL_SELF_SHA256", "bad")
                .output()
                .unwrap(),
        );
        rejected(
            command(dir, &plan, REPORT)
                .env("GIT_WORK_TREE", dir)
                .output()
                .unwrap(),
        );
        fs::write(dir.join("checkout/untracked"), "edited").unwrap();
        rejected(command(dir, &plan, REPORT).output().unwrap());
        fs::remove_file(dir.join("checkout/untracked")).unwrap();
        let file = dir.join("rust-coverage.json");
        for (field, value) in [
            ("observedAt", json!("1970-01-01T00:00:00Z")),
            ("status", json!("failed")),
            ("records", json!([])),
        ] {
            let mut receipt: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            let original = receipt.clone();
            receipt[field] = value;
            let bytes = receipt.to_string();
            fs::write(&file, &bytes).unwrap();
            let mut bad = plan.clone();
            bad["sources"][0]["parts"][0]["sha256"] = json!(digest(bytes.as_bytes()));
            rejected(command(dir, &bad, REPORT).output().unwrap());
            fs::write(&file, original.to_string()).unwrap();
        }
        fs::remove_file(file).unwrap();
        rejected(command(dir, &plan, REPORT).output().unwrap());
        // A queue rejects a missing part only when its output needs it, and never runs the connector.
        let queue = ["assess", "check", "checkout/.seikika", "--queue"];
        let briefs = [&queue[..], &["--with-briefs"]].concat();
        rejected(command(dir, &plan, &briefs).output().unwrap());
        let out = command(dir, &plan, &queue).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    }
}
