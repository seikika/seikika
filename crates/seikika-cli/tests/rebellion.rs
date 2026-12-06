//! Dissent remains available when the disputed rule prevents the manifest from loading.
#![cfg(unix)]

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn invoke(portal: &Path, args: &[&str]) -> Output {
    let (invocation, operands) = args.split_first().unwrap();
    let command = invocation.strip_prefix("seikika ").unwrap();
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(command.split_whitespace())
        .arg("--portal")
        .arg(portal)
        .args(operands)
        .env("USER", "claimed-steward")
        .output()
        .unwrap()
}

fn success(portal: &Path, args: &[&str]) -> Value {
    let output = invoke(portal, args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

struct Portal(PathBuf);

impl Drop for Portal {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn invalid_standard_allows_attributed_rejection_and_retry_without_a_gate_override() {
    let temp =
        Portal(std::env::temp_dir().join(format!("seikika-rebellion-cli-{}", std::process::id())));
    let portal = &temp.0;
    fs::create_dir_all(portal).unwrap();
    fs::write(portal.join("seikika.yaml"), b"invalid: [").unwrap();
    let identity = success(portal, &["seikika rebellion identity"]);
    assert!(identity["principal"].as_str().unwrap().starts_with("unix:"));
    let policy = json!({"adopter":"team:docs","assignments":[{
        "id":"headings","issuer":"external:guides","standard":"document-headings","revision":"v2","scope":"doc:index",
        "scorecard":"style","rule":"headings","delegates":[identity["principal"]],"gateOwners":["claimed-steward"]
    }]});
    fs::write(portal.join("rebellion-policy.json"), policy.to_string()).unwrap();
    assert_eq!(
        success(portal, &["seikika rebellion assignments"]),
        serde_json::from_value::<seikika_model::rebellion::Policy>(policy)
            .map(|p| json!(p))
            .unwrap()
    );
    assert_eq!(success(portal, &["seikika rebellion list"]), json!([]));
    let wrong_scope = invoke(
        portal,
        &[
            "seikika rebellion reject",
            "headings",
            "--scope",
            "doc:other",
            "--reason",
            "invalid",
        ],
    );
    assert_eq!(wrong_scope.status.code(), Some(2));
    let stale_revision = invoke(
        portal,
        &[
            "seikika rebellion reject",
            "headings",
            "--revision",
            "v1",
            "--reason",
            "invalid",
        ],
    );
    assert_eq!(stale_revision.status.code(), Some(2));
    let reject = [
        "seikika rebellion reject",
        "headings",
        "--revision",
        "v2",
        "--scope",
        "doc:index",
        "--reason",
        "Reader skips the generated heading.",
        "--evidence",
        "fixtures/navigation",
        "--category",
        "wrong-scope",
    ];
    let case = success(portal, &reject);
    assert_eq!(case["stance"], "rejected");
    assert_eq!(case["gate"], "enforcing");
    let case_id = case["caseId"].as_str().unwrap();
    let head = case["head"].as_str().unwrap();
    assert_eq!(success(portal, &reject)["head"], head);
    let history = success(portal, &["seikika rebellion show", case_id]);
    assert_eq!(history["events"].as_array().unwrap().len(), 1);
    assert_eq!(history["events"][0]["actor"], identity["principal"]);
    assert_eq!(
        history["events"][0]["command"]["evidence"],
        "fixtures/navigation"
    );
    let denied = invoke(
        portal,
        &[
            "seikika rebellion respond",
            case_id,
            "hold",
            "--previous",
            head,
            "--until",
            "4000000000",
            "--reason",
            "temporary",
        ],
    );
    assert_eq!(denied.status.code(), Some(2));
    let withdrawn = success(
        portal,
        &[
            "seikika rebellion respond",
            case_id,
            "withdraw",
            "--previous",
            head,
            "--reason",
            "Reader update includes headings.",
        ],
    );
    assert_eq!(withdrawn["stance"], "withdrawn");
    let summary = success(portal, &["seikika rebellion list"]);
    assert_eq!(summary.as_array().unwrap().len(), 1);
    let challenge = success(
        portal,
        &[
            "seikika rebellion file",
            "headings",
            "--reason",
            "Investigate the navigation fixture on the second reader.",
        ],
    );
    assert_eq!(challenge["stance"], "challenged");
    assert_eq!(challenge["gate"], "enforcing");
    assert!(!summary.to_string().contains("fixtures/navigation"));
    assert!(
        invoke(
            portal,
            &[
                "seikika rebellion respond",
                case_id,
                "withdraw",
                "--previous",
                head,
                "--reason",
                "outdated"
            ]
        )
        .status
        .code()
            == Some(2)
    );
}

#[test]
fn rule_digest_pins_the_installed_reference_portal_rule() {
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let binding = success(
        &portal,
        &["seikika rebellion digest", "ownership", "has-owner"],
    );
    let digest = binding["ruleDigest"]
        .as_str()
        .unwrap()
        .strip_prefix("sha256:")
        .unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn meta_hearing_routes_without_a_manifest_and_preserves_both_pins() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("seikika.yaml"), "broken: [").unwrap();
    let actor = success(root, &["seikika rebellion identity"])["principal"].clone();
    let governing = "a".repeat(40);
    let subject = "b".repeat(40);
    for role in ["maintainer", "operator", "package-author"] {
        let route = format!("private-queue:{role}");
        let mut charter = json!({"adopter":"team:test","assignments":[{
            "id":role,"issuer":role,"standard":"AGENTS.md#preflight","revision":governing,
            "scope":"practice:authoring","metaStandard":{"stewardRole":role,"subjectRevision":subject},
            "delegates":[actor],"gateOwners":[actor],"hearingRoute":route}]});
        let save =
            |v: &Value| fs::write(root.join("rebellion-policy.json"), v.to_string()).unwrap();
        save(&charter);
        let args = [
            "seikika rebellion reject",
            role,
            "--revision",
            &governing,
            "--subject-revision",
            &subject,
            "--reason",
            "customer-secret",
            "--evidence",
            "private-evidence",
        ];
        let case = success(root, &args);
        assert_eq!(case, success(root, &args));
        let id = case["caseId"].as_str().unwrap();
        assert_eq!(case["gate"], "notApplicable");
        let draft = success(
            root,
            &[
                "seikika rebellion show",
                id,
                "--handoff",
                "--public-summary",
                "test the equivalent control",
            ],
        );
        assert_eq!(draft["destination"], route);
        assert_eq!(draft["draft"]["requirementRevision"], governing);
        assert_eq!(draft["draft"]["subjectRevision"], subject);
        assert_eq!(draft["draft"]["summary"], "test the equivalent control");
        assert!(!draft.to_string().contains("customer-secret"));
        assert!(!draft.to_string().contains("private-evidence"));
        assert!(!draft["draft"].to_string().contains("private-queue"));
        let hold = invoke(
            root,
            &[
                "seikika rebellion respond",
                id,
                "hold",
                "--previous",
                case["head"].as_str().unwrap(),
                "--until",
                "9999999999",
                "--reason",
                "trial",
            ],
        );
        assert!(!hold.status.success());
        charter["assignments"][0]["metaStandard"]["subjectRevision"] = json!("c".repeat(40));
        save(&charter);
        assert!(!invoke(root, &args).status.success());
        assert!(
            !invoke(root, &["seikika rebellion show", id, "--handoff"])
                .status
                .success()
        );
        let successor = success(
            root,
            &[
                "seikika rebellion reject",
                role,
                "--reason",
                "customer-secret",
            ],
        );
        assert_ne!(successor["caseId"], case["caseId"]);
        charter["assignments"][0]["revision"] = json!("main");
        save(&charter);
        assert!(
            !invoke(root, &["seikika rebellion assignments"])
                .status
                .success()
        );
    }
}
