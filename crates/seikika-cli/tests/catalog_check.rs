//! `seikika catalog check` against real repositories, with the real connector.

use serde_json::{Value, json};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

fn component(name: &str, owner: &str) -> String {
    format!(
        "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: {{name: {name}}}\nspec: \
         {{type: service, lifecycle: production, owner: {owner}}}\n"
    )
}

/// A repository with one commit, and a change to it.
struct Repo {
    dir: tempfile::TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(repo.path().join("svc")).unwrap();
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo.write(
            "catalog-info.yaml",
            "apiVersion: backstage.io/v1alpha1\nkind: Location\nmetadata: {name: all}\nspec: \
             {targets: [./svc/pay.yaml, ./svc/web.yaml]}\n",
        );
        repo.write("svc/pay.yaml", &component("pay", "payments"));
        repo.write("svc/web.yaml", &component("web", "platform"));
        repo.commit("Declare two components");
        repo
    }

    fn path(&self) -> PathBuf {
        self.dir.path().join("shop")
    }

    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.path().join(path), text).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.path(), args)
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
    }

    fn check(&self, args: &[&str]) -> (i32, String) {
        check(&self.path(), args, &[])
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=a", "-c", "user.email=a@acme.example"])
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// The connector's program. Cargo builds it for no test of this package, so the first test does.
fn connector() -> &'static Path {
    static BUILT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let target = target_dir();
        let built = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--locked", "--package"])
            .args(["seikika-connector-git-files", "--target-dir"])
            .arg(&target)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .status();
        assert!(built.unwrap().success());
        target.join("debug")
    })
}

/// The directory that Cargo built this test in.
fn target_dir() -> PathBuf {
    let seikika = Path::new(env!("CARGO_BIN_EXE_seikika"));
    seikika.ancestors().nth(2).unwrap().to_owned()
}

/// Run the check outside of the CI system that may run this test.
fn check(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
    command.args(["catalog", "check"]).arg(dir).args(args);
    for (name, _) in std::env::vars() {
        if ["GITHUB_", "CI_", "SEIKIKA_"]
            .iter()
            .any(|p| name.starts_with(p))
        {
            command.env_remove(name);
        }
    }
    command.env("SEIKIKA_CONNECTORS_DIR", connector());
    let output = command.envs(env.iter().copied()).output().unwrap();
    let said = [output.stdout, output.stderr].concat();
    (
        output.status.code().unwrap(),
        String::from_utf8(said).unwrap(),
    )
}

/// Each mistake loses, freezes or hands over an entity in a portal, and names the file.
#[test]
fn a_mistake_fails_with_its_file_and_reason() {
    let two = component("web", "platform") + &component("more", "platform");
    let web = component("web", "platform");
    let index = "apiVersion: backstage.io/v1alpha1\nkind: Location\nmetadata: {name: all}\nspec: ";
    for (path, text, said) in [
        ("svc/web.yaml", two, "A `---` may be missing"),
        (
            "svc/web.yaml",
            web.replace("Component", "Componet"),
            "\"Componet\" is not a kind that is read, and component:default/web was declared here",
        ),
        (
            "svc/web.yaml",
            web.replace("owner", "ownr"),
            "Component \"web\" has no spec.owner",
        ),
        (
            "svc/web.yaml",
            web.replace("name: web", "name: wbe"),
            "component:default/web is no longer declared",
        ),
        (
            "catalog-info.yaml",
            format!("{index}{{targets: [./svc/pya.yaml, ./svc/web.yaml]}}\n"),
            "shop/svc/pya.yaml: no such file",
        ),
        (
            "catalog-info.yaml",
            format!("{index}{{targets: [./svc/web.yaml]}}\n"),
            "shop/svc/pay.yaml: component:default/pay is no longer declared",
        ),
        (
            "svc/pay.yaml",
            component("pay", "payments") + "---\n" + &component("web", "payments"),
            "component:default/web is declared in shop/svc/pay.yaml, shop/svc/web.yaml",
        ),
        (
            "svc/pay.yaml",
            component("pay", "payments")
                + "---\napiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {name: x}\n\
                   spec: {type: team, children: []}\n",
            "groups and users in shop/svc/pay.yaml are not read",
        ),
        (
            "svc/pay.yaml",
            component("pay", "payments") + "---\nmetadata: {name: x}\n",
            "shop/svc/pay.yaml: an entry has no kind, so it is not read",
        ),
    ] {
        let repo = Repo::new();
        repo.write(path, &text);
        let (code, output) = repo.check(&["--base", "main"]);
        assert_eq!(code, 1, "{output}");
        assert!(output.contains("error: "), "{output}");
        assert!(output.contains(said), "{said}: {output}");
        assert!(output.contains("mistakes: 1"), "{output}");
    }
}

#[test]
fn what_is_meant_or_old_does_not_fail() {
    let repo = Repo::new();
    assert_eq!(repo.check(&["--base", "main"]).0, 0);
    // A new owner is a reviewer's decision.
    repo.write("svc/web.yaml", &component("web", "payments"));
    let (code, output) = repo.check(&["--base", "main"]);
    assert_eq!(code, 0, "{output}");
    let said = "note: component:default/web goes from group:default/platform to \
                group:default/payments";
    assert!(output.contains(said), "{output}");
    // The last entity of a repository can go too.
    repo.git(&["checkout", "--quiet", "-b", "retire"]);
    repo.git(&["rm", "--quiet", "-r", "--force", "."]);
    repo.commit("Retire both\n\nCatalog-Removes: component:pay, component:default/web");
    let (code, output) = repo.check(&["--base", "main"]);
    assert_eq!(code, 0, "{output}");
    assert!(
        output.contains("0 entities in shop, compared with"),
        "{output}"
    );
    // What was wrong before is said, and fails only a check that compares with nothing.
    repo.git(&["checkout", "--quiet", "main"]);
    repo.write("svc/web.yaml", "a: [");
    repo.commit("Break a file");
    let (code, output) = repo.check(&["--base", "main"]);
    assert_eq!(code, 0, "{output}");
    assert!(output.contains("(not from this change)"), "{output}");
    let (code, output) = repo.check(&[]);
    assert_eq!(code, 1, "{output}");
    assert!(output.contains("not compared"), "{output}");
}

#[test]
fn a_check_that_can_tell_nothing_does_not_pass() {
    let repo = Repo::new();
    for (args, said) in [
        (&["--path", "nowhere.yaml"][..], "name its catalog files"),
        (&["--base", "nowhere"], "fetch-depth: 0"),
        (&["--url", "http://127.0.0.1:9"], "set SEIKIKA_TOKEN"),
        (
            &[
                "--base",
                "HEAD",
                "--url",
                "http://127.0.0.1:9",
                "--token",
                "t",
            ],
            "http://127.0.0.1:9",
        ),
    ] {
        repo.write("svc/web.yaml", &component("new", "platform"));
        let (code, output) = repo.check(args);
        assert_eq!(code, 2, "{output}");
        assert!(output.contains(said), "{said}: {output}");
    }
}

/// A shallow checkout of the merge that GitHub makes for a pull request, as actions/checkout does.
#[test]
fn a_name_that_is_no_directory_of_its_own_empties_nothing() {
    let repo = Repo::new();
    // The check works in a directory below this one.
    let temporary = tempfile::tempdir().unwrap();
    let kept = temporary.path().join("kept");
    std::fs::write(&kept, "").unwrap();
    let env = [("TMPDIR", temporary.path().to_str().unwrap())];
    for name in ["..", ".", "../kept", "a/b", "/tmp"] {
        let args = ["--base", "HEAD", "--name", name];
        let (code, said) = check(&repo.path(), &args, &env);
        assert_eq!(code, 2, "{said}");
        assert!(said.contains("cannot name the repository"), "{said}");
        assert!(kept.exists());
    }
}

#[test]
fn a_pull_request_needs_no_options() {
    let repo = Repo::new();
    repo.git(&["config", "uploadpack.allowAnySHA1InWant", "true"]);
    repo.git(&["config", "uploadpack.allowFilter", "true"]);
    repo.git(&["checkout", "--quiet", "-b", "change"]);
    repo.write("svc/pay.yaml", "a: [");
    repo.write(
        "catalog-info.yaml",
        "apiVersion: backstage.io/v1alpha1\nkind: Location\nmetadata: {name: all}\nspec: \
         {targets: [./svc/pay.yaml]}\n",
    );
    repo.commit("Retire web\n\nCatalog-Removes: component:web");
    // The target went on, which is no part of the change.
    repo.git(&["checkout", "--quiet", "main"]);
    repo.write("other.txt", "");
    repo.commit("Go on");
    repo.git(&[
        "merge",
        "--quiet",
        "--no-ff",
        "--message",
        "Merge",
        "change",
    ]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let work = tempfile::tempdir().unwrap();
    let from = format!("file://{}", repo.path().display());
    git(
        work.path(),
        &["clone", "--quiet", "--depth=1", &from, "copy"],
    );
    let env = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_SHA", head.as_str()),
        ("GITHUB_REPOSITORY", "acme/shop"),
    ];
    let (code, output) = check(&work.path().join("copy"), &[], &env);
    assert_eq!(code, 1, "{output}");
    assert!(
        output.contains("::error file=svc/pay.yaml,title=Catalog check::shop/svc/pay.yaml: "),
        "{output}"
    );
    assert!(output.contains("as a commit message says"), "{output}");
    assert!(output.contains("mistakes: 1"), "{output}");
}

/// A portal that has one component and one group.
fn portal() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buffer = [0u8; 4096];
            let n = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..n]).to_lowercase();
            let path = request.split_whitespace().nth(1).unwrap_or_default();
            let id = path.trim_start_matches("/v1/entities/").replace("%2f", "/");
            let place = |place: &str| {
                json!({"id": id, "fields": {"annotations":
                    {"backstage.io/managed-by-location": place}}})
            };
            let (status, body): (_, Value) = match id.as_str() {
                _ if !request.contains("authorization: bearer good") => {
                    ("401 Unauthorized", json!({"detail": "no token"}))
                }
                "component:default/taken" => ("200 OK", place("file:api/catalog-info.yaml")),
                "component:default/mine" => ("200 OK", place("file:shop/svc/web.yaml")),
                // As in a portal, which has no file for a group.
                "group:default/platform" => ("200 OK", json!({"id": id, "fields": {}})),
                _ => ("404 Not Found", json!({"code": "not-found"})),
            };
            let body = body.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\n\
                 Content-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

#[test]
fn a_portal_knows_the_other_repositories() {
    let repo = Repo::new();
    let url = portal();
    let ask = |token: &str| repo.check(&["--base", "main", "--url", &url, "--token", token]);
    let web = component("web", "platform");
    let add = |name: &str, owner: &str| {
        repo.write(
            "svc/web.yaml",
            &(web.clone() + "---\n" + &component(name, owner)),
        );
    };
    add("mine", "platform");
    let (code, output) = ask("good");
    assert_eq!(code, 0, "{output}");
    add("taken", "platform");
    let (code, output) = ask("good");
    assert_eq!(code, 1, "{output}");
    // The words that the connector has for it, when the portal reads both.
    let said = "component:default/taken is declared in api/catalog-info.yaml, shop/svc/web.yaml; \
                api/catalog-info.yaml is used";
    assert!(output.contains(said), "{output}");
    add("new", "platfrom");
    let (code, output) = ask("good");
    assert_eq!(code, 1, "{output}");
    let said = "component:default/new is owned by group:default/platfrom, which the portal does \
                not have";
    assert!(output.contains(said), "{output}");
    assert_eq!(ask("bad").0, 2);
    // A claim that is withdrawn removes nothing, because another repository has the entity.
    add("taken", "platform");
    repo.commit("Claim it");
    repo.write("svc/web.yaml", &web);
    let (code, output) = repo.check(&["--base", "main", "--url", &url, "--token", "good"]);
    assert_eq!(code, 0, "{output}");
    let said = "component:default/taken is no longer declared here. api/catalog-info.yaml is used";
    assert!(output.contains(said), "{output}");
}

/// While the file is broken, the portal has what it declared, and the check does not know that.
#[test]
fn a_repair_of_the_groups_passes() {
    let repo = Repo::new();
    let url = portal();
    let ask = || repo.check(&["--org", "--base", "main", "--url", &url, "--token", "good"]);
    let org = "apiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {name: platform}\n\
               spec: {type: team, children: []}\n---\napiVersion: backstage.io/v1alpha1\n\
               kind: User\nmetadata: {name: ada}\nspec: {profile: {email: ada@acme.example}, \
               memberOf: [platform]}\n";
    repo.write("svc/pay.yaml", org);
    repo.commit("Add a group");
    // The portal's id of a person names them too.
    repo.git(&["checkout", "--quiet", "-b", "leave"]);
    repo.write("svc/pay.yaml", org.split("---").next().unwrap());
    let (code, output) = ask();
    assert_eq!(code, 1, "{output}");
    assert!(output.contains("Catalog-Removes: user:default/ada"));
    repo.commit("Ada leaves\n\nCatalog-Removes: user:ada@acme.example");
    let (code, output) = ask();
    assert_eq!(code, 0, "{output}");
    repo.git(&["checkout", "--quiet", "main"]);
    repo.write(
        "svc/pay.yaml",
        &org.replace("spec: {type", "spec: {type: {"),
    );
    repo.commit("Break it");
    repo.write("other.txt", "");
    let (code, output) = ask();
    assert_eq!(code, 0, "{output}");
    let said =
        "note: groups and users may stay as they were until this is fixed: shop/svc/pay.yaml: ";
    assert!(output.contains(said), "{output}");
    repo.write("svc/pay.yaml", org);
    let (code, output) = ask();
    assert_eq!(code, 0, "{output}");
}

#[test]
fn a_repository_with_groups_knows_who_exists() {
    let repo = Repo::new();
    let group = "---\napiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {name: platform}\n\
                 spec: {type: team, children: []}\n";
    repo.write("svc/web.yaml", &(component("web", "platform") + group));
    repo.commit("Add a group");
    // `payments` owns the other component and is not here, so another repository has groups too.
    repo.write("svc/web.yaml", &(component("web", "others") + group));
    let (code, output) = repo.check(&["--org", "--base", "main"]);
    assert_eq!(code, 0, "{output}");
    repo.write("svc/web.yaml", &(component("web", "platform") + group));
    repo.write("svc/pay.yaml", &component("pay", "platform"));
    repo.commit("Give everything to a known group");
    repo.write("svc/web.yaml", &(component("web", "platfrom") + group));
    let (code, output) = repo.check(&["--org", "--base", "main"]);
    assert_eq!(code, 1, "{output}");
    let said = "component:default/web is owned by group:default/platfrom, which no file declares";
    assert!(output.contains(said), "{output}");
    // Membership that nobody can be sure of stays as it was, for everybody.
    repo.write("svc/web.yaml", "a: [");
    let (code, output) = repo.check(&["--org", "--base", "main"]);
    assert_eq!(code, 1, "{output}");
    assert!(output.contains("mistakes: 1"), "{output}");
}
