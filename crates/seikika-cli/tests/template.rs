//! `seikika template import`: the portal's settings for Backstage templates.

use std::path::Path;
use std::process::{Command, Output};

fn seikika(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(args)
        .output()
        .expect("run seikika")
}

/// A checkout with one template, whose steps are `steps`.
fn checkout(steps: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a directory");
    let git = |args: &[&str]| {
        let done = Command::new("git")
            .arg("-C")
            .arg(root.path())
            .args(args)
            .status();
        assert!(done.expect("run git").success());
    };
    git(&["init", "-q"]);
    git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:acme/templates.git",
    ]);
    std::fs::create_dir(root.path().join("job")).expect("a directory");
    let text = format!(
        "apiVersion: scaffolder.backstage.io/v1beta3\nkind: Template\nmetadata: {{name: Cron job}}\n\
         spec:\n  parameters:\n    required: [name]\n    properties: {{name: {{type: string}}}}\n  steps:\n{steps}"
    );
    std::fs::write(root.path().join("job/template.yaml"), text).expect("write the template");
    root
}

fn import(root: &Path, more: &[&str]) -> (Option<i32>, String, String) {
    let root = root.to_str().expect("a plain path");
    let out = seikika(&[&["template", "import", root], more].concat());
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn an_import_is_a_valid_portal() {
    let root = checkout("  - {id: log, action: 'debug:log', input: {message: hello}}\n");
    let (code, manifest, report) = import(root.path(), &[]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report, "cron-job (job/template.yaml): runs unchanged\n");
    let portal = root.path().join("seikika.yaml");
    std::fs::write(&portal, manifest).expect("write the manifest");
    let checked = seikika(&["validate", root.path().to_str().expect("a plain path")]);
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stdout)
    );
}

#[test]
fn a_step_without_a_replacement_fails_the_import_and_is_named() {
    let root = checkout("  - {id: deploy, action: 'harness:create-pipeline', input: {}}\n");
    let (code, manifest, report) = import(root.path(), &[]);
    assert_eq!(code, Some(1));
    assert!(
        report.contains("unsupported: deploy: uses harness:create-pipeline"),
        "{report}"
    );
    assert!(manifest.contains("harness:create-pipeline:"), "{manifest}");
}

#[test]
fn an_import_into_a_portal_prints_only_what_it_lacks() {
    let root = checkout("  - {id: log, action: 'debug:log', input: {message: hello}}\n");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/create-service");
    let example = example.to_str().expect("a plain path");
    let (code, manifest, report) = import(root.path(), &["--portal", example]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        !manifest.contains("apiVersion") && !manifest.contains("kinds:"),
        "{manifest}"
    );
    assert!(manifest.contains("kind: ServiceTemplate"), "{manifest}");
}

/// The manifest and the report of an import, whose manifest is a valid portal.
fn valid(root: &Path, more: &[&str]) -> (serde_json::Value, String) {
    let (_, manifest, report) = import(root, more);
    let portal = root.join("seikika.yaml");
    std::fs::write(&portal, &manifest).expect("write the manifest");
    let checked = seikika(&["validate", root.to_str().expect("a plain path")]);
    let said = String::from_utf8_lossy(&checked.stdout);
    assert!(checked.status.success(), "{said}\n{manifest}");
    std::fs::remove_file(portal).expect("remove the manifest");
    (serde_norway::from_str(&manifest).expect("YAML"), report)
}

const TO_GITLAB: &str = "  - {id: fetch, action: 'fetch:template', input: {url: 'https://gitlab.com/acme/eng/skeletons/-/tree/main/go'}}\n  \
    - {id: publish, action: 'publish:gitlab', input: {repoUrl: 'gitlab.com?owner=acme/eng&repo=x'}}\n  \
    - {id: open, action: 'publish:gitlab:merge-request', input: {repoUrl: 'gitlab.com?owner=acme/ops&repo=y'}}\n";

#[test]
fn a_template_on_github_can_publish_to_gitlab() {
    let root = checkout(TO_GITLAB);
    let (manifest, report) = valid(root.path(), &[]);
    assert!(
        report.starts_with("cron-job (job/template.yaml): check the points below"),
        "{report}"
    );
    assert!(
        report.contains("edit: gitlab: publishes to gitlab.com. Store a GitLab token"),
        "{report}"
    );
    let config = &manifest["connectors"][0]["config"];
    assert_eq!(config["org"], "acme");
    assert_eq!(
        config["gitlab"],
        serde_json::json!({"group": "acme/eng", "token": "${secret:gitlab-token}"})
    );
    let template = &config["templates"]["cron-job"];
    assert_eq!(template["sources"][0], "gitlab.com/acme/eng/skeletons");
    assert_eq!(template["owners"][0], "gitlab.com/acme/ops");
    assert!(!manifest["actions"][0]["expect"].is_null());
}

#[test]
fn a_template_can_live_on_gitlab() {
    let steps = TO_GITLAB.replace("gitlab.com", "git.acme.dev");
    let root = checkout(&steps);
    let more = [
        "--host",
        "git.acme.dev",
        "--host-kind",
        "gitlab",
        "--repository",
        "acme/eng/templates",
    ];
    let (manifest, report) = valid(root.path(), &more);
    assert!(!report.contains("unsupported"), "{report}");
    let connector = &manifest["connectors"][0];
    assert_eq!(connector["package"], "builtin:gitlab");
    let config = &connector["config"];
    assert_eq!(
        (&config["group"], &config["url"]),
        (&"acme/eng".into(), &"https://git.acme.dev".into())
    );
    let template = &config["templates"]["cron-job"];
    assert_eq!(template["repository"], "acme/eng/templates");
    assert_eq!(template["sources"][0], "acme/eng/skeletons");
    assert_eq!(template["owners"][0], "acme/ops");
}

#[test]
fn a_directory_without_templates_is_an_error() {
    let root = tempfile::tempdir().expect("a directory");
    let (code, _, report) = import(root.path(), &[]);
    assert_ne!(code, Some(0));
    assert!(report.contains("holds no Backstage template"), "{report}");
}

/// A template named `name` whose form is `parameters`, as YAML in flow style.
fn template(name: &str, parameters: &str) -> String {
    format!(
        "apiVersion: scaffolder.backstage.io/v1beta3\nkind: Template\nmetadata: {{name: {name}}}\n\
         spec:\n  parameters: {parameters}\n  steps: [{{action: 'debug:log', input: {{message: hi}}}}]\n"
    )
}

#[test]
fn every_template_gets_a_name_of_its_own_and_none_is_lost() {
    let root = checkout("  - {action: 'debug:log', input: {}}\n");
    let write = |file: &str, text: &str| {
        std::fs::write(root.path().join("job").join(file), text).expect("write a template");
    };
    write("a.yaml", &template("svc-2", "{}"));
    write("b.yaml", &template("svc", "{}"));
    write("c.yaml", &template("svc", "{}"));
    write(
        "d.yaml",
        &format!("{}---\n{}", template("one", "{}"), template("two", "{}")),
    );
    write(
        "e.yaml",
        "apiVersion: scaffolder.backstage.io/v1beta3\nkind: Template\nmetadata: {name: bad}\nspec: {steps: [{id: x}]}\n",
    );
    write(
        "f.yaml",
        "apiVersion: backstage.io/v1beta2\nkind: Template\nmetadata: {name: old}\nspec: {}\n",
    );
    let again = root.path().join("job/b.yaml");
    let again = again.to_str().expect("a plain path");
    let (code, manifest, report) = import(root.path(), &[again]);
    assert_eq!(code, Some(1), "{report}");
    for line in [
        "svc-2 (job/a.yaml): runs unchanged",
        "svc (job/b.yaml): runs unchanged",
        "svc-3 (job/c.yaml): runs unchanged",
        "one (job/d.yaml): runs unchanged",
        "not imported: job/d.yaml: the template two is not the first in its file",
        "not imported: job/e.yaml: a step names no action",
        "not imported: job/f.yaml: backstage.io/v1beta2 templates are not supported",
    ] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    let portal = root.path().join("seikika.yaml");
    std::fs::write(portal, manifest).expect("write the manifest");
    let checked = seikika(&["validate", root.path().to_str().expect("a plain path")]);
    assert!(checked.status.success());

    // Now the portal has them.
    let portal = root.path().to_str().expect("a plain path");
    let (_, manifest, report) = import(&root.path().join("job"), &["--portal", portal]);
    assert!(
        report.contains("job/a.yaml: already in the portal"),
        "{report}"
    );
    assert!(
        !manifest.contains("debug:log") && !manifest.contains("svc"),
        "{manifest}"
    );
}

#[test]
fn the_report_says_where_a_form_differs() {
    let root = checkout("  - {action: 'debug:log', input: {}}\n");
    let form = "{properties: {\
        env: {type: string, default: prod, 'ui:readonly': true}, \
        pin: {type: string, 'ui:widget': password}, \
        size: {type: number, exclusiveMinimum: 0}, \
        constructor: {type: string}, \
        limits: {type: object, default: {cpu: 2}, properties: {cpu: {type: integer}, ram: {type: integer}, key: {type: string, 'ui:widget': password}}}, \
        repo: {type: string, 'ui:field': RepoUrlPicker, 'ui:options': {allowedOwners: [acme-labs]}}}, \
        if: {properties: {size: {const: 1}}}, then: {required: [constructor]}}";
    std::fs::write(
        root.path().join("job/template.yaml"),
        template("form", form),
    )
    .expect("write");
    let (code, manifest, report) = import(root.path(), &[]);
    assert_eq!(code, Some(1));
    for line in [
        "note: env: cannot be changed in Backstage. The form leaves it out, and the template always gets \"prod\"",
        "edit: pin: asks for a password",
        "note: size: has the rule exclusiveMinimum. The preview checks it, not the form",
        "edit: owners: changes repositories of acme-labs",
        "unsupported: limits.key: asks for a password inside another field",
    ] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    assert!(!report.contains("constructor"), "{report}");
    let manifest: serde_json::Value = serde_norway::from_str(&manifest).expect("YAML");
    let inputs = &manifest["actions"][0]["inputs"];
    assert_eq!(
        inputs["properties"]["limits"]["properties"]["cpu"]["default"],
        2
    );
    // A missing answer meets the condition, as JSON Schema says and the preview decides.
    assert_eq!(
        inputs["allOf"][0]["if"]["required"],
        serde_json::Value::Null
    );
    let settings = &manifest["connectors"][0]["config"]["templates"]["form"];
    assert_eq!(settings["owners"][0], "acme-labs");
    assert_eq!(settings["passwords"]["pin"], "${secret:template-form-pin}");
}

#[test]
fn a_template_that_publishes_to_gitea_and_deploys_brings_their_settings() {
    let root = checkout("  - {action: 'debug:log', input: {}}\n");
    let form = "{properties: {repoUrl: {type: string, 'ui:field': RepoUrlPicker, \
        'ui:options': {allowedHosts: ['gitea.example:8443'], allowedOwners: [platform]}}}}";
    let steps = "  - {action: 'publish:gitea', input: {repoUrl: '${{ parameters.repoUrl }}'}}\n  \
        - {action: 'argocd:create-resources', input: {argoInstance: Main, appName: a, namespace: b, repoUrl: c, path: d}}\n  \
        - {action: 'kube:apply', input: {namespaced: true, manifest: '{}', token: '${{ secrets.OIDC }}'}}\n  \
        - {action: 'cnoe:kubernetes:apply', input: {namespaced: true, manifestPath: a.yaml}}\n";
    let one = " [{action: 'debug:log', input: {message: hi}}]\n";
    let text = template("deploy", form).replace(one, &format!("\n{steps}"));
    std::fs::write(root.path().join("job/template.yaml"), &text).expect("write");
    let other = text.replace("gitea.example:8443", "other.example");
    std::fs::create_dir(root.path().join("later")).expect("a directory");
    std::fs::write(root.path().join("later/template.yaml"), other).expect("write");
    let (code, manifest, report) = import(root.path(), &[]);
    assert_eq!(code, Some(1), "{report}");
    for line in [
        "publishes to other.example, and the connector has access to one Gitea, gitea.example:8443",
        "edit: gitea: publishes to gitea.example:8443",
        "changes Argo CD Main. Under `argocd`",
        "changes the cluster main. Under `kubernetes`",
        "uses the input token",
    ] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    let manifest: serde_json::Value = serde_norway::from_str(&manifest).expect("YAML");
    let config = &manifest["connectors"][0]["config"];
    assert_eq!(
        config["gitea"],
        serde_json::json!({"url": "https://gitea.example:8443", "org": "platform", "token": "${secret:gitea-token}"})
    );
    assert_eq!(
        config["argocd"]["Main"]["token"],
        "${secret:argocd-main-token}"
    );
    assert_eq!(
        config["kubernetes"]["main"]["url"],
        "https://FILL-IN.example"
    );
}

#[test]
fn a_template_can_live_on_github_enterprise_server() {
    let root = checkout(
        "  - {action: 'publish:github', input: {repoUrl: 'ghe.example?owner=acme&repo=x'}}\n",
    );
    let git = ["-C", root.path().to_str().expect("a plain path")];
    let moved = [
        "remote",
        "set-url",
        "origin",
        "https://ghe.example/acme/templates.git",
    ];
    assert!(
        Command::new("git")
            .args(git)
            .args(moved)
            .status()
            .expect("git")
            .success()
    );
    let (code, manifest, report) = import(root.path(), &[]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        manifest.contains("apiUrl: https://ghe.example/api/v3"),
        "{manifest}"
    );
    let (code, _, report) = import(root.path(), &["--repository", "a/b/c"]);
    assert_ne!(code, Some(0));
    assert!(report.contains("is not OWNER/NAME"), "{report}");
}
