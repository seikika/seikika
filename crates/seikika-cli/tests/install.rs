//! Executable connectors and tools (D90), end to end through the binary: `seikika install`
//! downloads a released connector from a local release server, pins it in seikika.lock, refuses a
//! tampered archive, and `seikika doctor` reports connectors and tools. A connector that carries
//! out an action is the same package: nothing else is installed for it.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output};

/// A minimal HTTP/1.0 server for files under `root` (GET only), for the test's lifetime.
fn serve(root: std::path::PathBuf) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req
                .split_whitespace()
                .nth(1)
                .unwrap_or("/")
                .trim_start_matches('/');
            match std::fs::read(root.join(path)) {
                Ok(body) => {
                    let _ = write!(
                        s,
                        "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    let _ = s.write_all(&body);
                }
                Err(_) => {
                    let _ = s.write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                }
            }
        }
    });
    url
}

fn seikika(args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_seikika"));
    c.args(args);
    for (k, v) in envs {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[cfg(unix)]
fn write_report_connector(path: &Path) {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fs::write(
        path,
        r#"#!/bin/sh
printf '%s\n' '{"type":"register","connector":"test","version":"1","instance":"test","capabilities":{}}'
read -r command
printf '%s\n' '{"type":"record","kind":"thing","externalId":"thing:one","data":{"title":"One"}}'
printf '%s\n' '{"type":"snapshot_complete","kind":"thing","command_id":"cmd_report"}'
printf '%s\n' '{"type":"complete","status":"succeeded","command_id":"cmd_report"}'
"#,
    )
    .unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn local_connector_paths_follow_the_declaring_file() {
    use seikika_model::reserved::{ASSESSMENTS, CONNECTOR};
    use std::fs;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let portal = root.join("portal");
    let included = portal.join("included");
    let package = root.join("package");
    let fragments = package.join("fragments");
    for dir in [&included, &fragments] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(
        portal.join("seikika.yaml"),
        r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
include: [included/source.yaml, {package: ../package}]
connectors:
  - {name: declared, package: ./declared, runtime: in-image, records: [thing]}
"#,
    )
    .unwrap();
    fs::write(
        package.join("seikika-package.yaml"),
        "apiVersion: seikika.com/package/v0\nname: tools\n",
    )
    .unwrap();
    for (dir, name) in [(&included, "included"), (&fragments, "packaged")] {
        fs::write(
            dir.join("source.yaml"),
            format!("connectors:\n  - {{name: {name}, package: ./{name}, runtime: in-image, records: [thing]}}\n"),
        )
        .unwrap();
    }
    for (dir, name) in [
        (&portal, "declared"),
        (&included, "included"),
        (&fragments, "packaged"),
    ] {
        write_report_connector(&dir.join(name));
    }

    let from_parent = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .current_dir(root)
            .args(args)
            .output()
            .unwrap()
    };
    let reserved = format!("{CONNECTOR},{ASSESSMENTS}");
    let report = || from_parent(&["report", "portal", "--skip", &reserved, "-o", "json"]);
    let collected = report();
    assert!(collected.status.success(), "{}", text(&collected));
    // A workspace test build need not install the reserved connector binaries.
    let doctor = text(&from_parent(&["doctor", "portal"]));
    for name in ["declared", "included", "packaged"] {
        let package = format!("(./{name})");
        assert!(
            doctor.lines().any(|line| line.split_whitespace().eq([
                "ok",
                "connector",
                name,
                &package
            ])),
            "{doctor}"
        );
        let records = from_parent(&["connector", "records", "--name", name, "--portal", "portal"]);
        assert!(records.status.success(), "{}", text(&records));
        let record: serde_json::Value = serde_json::from_slice(&records.stdout).unwrap();
        assert_eq!(record["externalId"], "thing:one");
    }
    let strict = || {
        let read = ["connector", "records", "--name", "declared", "--strict"];
        from_parent(&[&read[..], &["--portal", "portal"]].concat())
    };
    assert_eq!(strict().status.code(), Some(0));
    let program = portal.join("declared");
    let logs = r#"printf '%s\n' '{"type":"log","level":"error","message":"a.yaml is broken"}'"#;
    let said = fs::read_to_string(&program).unwrap();
    fs::write(
        &program,
        said.replace("read -r command", &format!("read -r command\n{logs}")),
    )
    .unwrap();
    let refused = strict();
    assert_eq!(refused.status.code(), Some(1), "{}", text(&refused));
    assert!(!refused.stdout.is_empty(), "the records are printed too");
    let lax = from_parent(&[
        "connector",
        "records",
        "--name",
        "declared",
        "--portal",
        "portal",
    ]);
    assert_eq!(lax.status.code(), Some(0));

    let path = included.join("included");
    fs::remove_file(&path).unwrap();
    let missing = report();
    assert_eq!(missing.status.code(), Some(2), "{}", text(&missing));
    assert!(
        text(&missing).contains(path.to_str().unwrap()),
        "{}",
        text(&missing)
    );
}

/// A release of `fake` (a shell script connector) at `<root>/acme/conns/releases/download/v1.0.0/`.
fn release(root: &Path, target: &str, body: &str) {
    release_of(root, "acme/conns", "1.0.0", "fake", target, body);
}

/// A release of the shell script `app`, as `dist` lays one out.
fn release_of(root: &Path, repo: &str, version: &str, app: &str, target: &str, body: &str) {
    let dir = root.join(format!("{repo}/releases/download/v{version}"));
    let stage = root.join(format!("stage/{app}-{target}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(stage.join(app), body).unwrap();
    let archive = dir.join(format!("{app}-{target}.tar.xz"));
    assert!(
        Command::new("tar")
            .arg("-cJf")
            .arg(&archive)
            .arg("-C")
            .arg(root.join("stage"))
            .arg(format!("{app}-{target}"))
            .status()
            .unwrap()
            .success()
    );
    let sum = Command::new("sha256sum").arg(&archive).output().unwrap();
    let hash = String::from_utf8_lossy(&sum.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    std::fs::write(
        dir.join(format!("{app}-{target}.tar.xz.sha256")),
        format!("{hash} *{app}-{target}.tar.xz\n"),
    )
    .unwrap();
}

#[test]
#[cfg(target_os = "linux")]
fn install_pins_verifies_and_doctor_reports() {
    let base = std::env::temp_dir().join(format!("seikika-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (rel, portal, cache) = (base.join("rel"), base.join("portal"), base.join("cache"));
    std::fs::create_dir_all(portal.join("fixtures")).unwrap();
    let target = seikika_api::artifacts::target();
    release(&rel, target, "#!/bin/sh\necho fake\n");
    std::fs::write(
        portal.join("seikika.yaml"),
        r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
connectors:
  - {name: fake, package: "github:acme/conns/fake@1.0.0", runtime: in-image, records: [thing]}
kinds:
  - name: Thing
    identityFrom: [connector:fake]
    fields: {title: {type: string}}
    sources: {default: [connector:fake]}
    map: [{from: fake/thing, id: "'thing:' + record.name", set: "{'title': record.name}"}]
surfaces:
  - {name: costs, package: ./no-such-program}
actions:
  - name: poke
    kind: Thing
    description: Poke a thing.
    unverified: true
    inputs: {type: object}
    executor: {type: connector, connector: fake}
tools:
  sh-tool: {version: "9.9.9", mise: "aqua:acme/sh-tool"}
"#,
    )
    .unwrap();
    let url = serve(rel.clone());
    let env = [
        ("SEIKIKA_RELEASES_URL", url.as_str()),
        ("SEIKIKA_CACHE_DIR", cache.to_str().unwrap()),
    ];
    let p = portal.to_str().unwrap();

    // Not pinned yet: --frozen refuses; a plain install pins it.
    assert_eq!(
        seikika(&["install", p, "--frozen"], &env).status.code(),
        Some(2)
    );
    let o = seikika(&["install", p], &env);
    assert!(o.status.success(), "{}", text(&o));
    let lock: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(portal.join("seikika.lock")).unwrap())
            .unwrap();
    let pinned = lock["connectors"]["github:acme/conns/fake@1.0.0"][target]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(pinned.len(), 64);
    assert!(lock.get("executors").is_none(), "{lock}");
    let bin = cache.join(format!("connectors/acme/conns/1.0.0/{target}/fake"));
    assert!(bin.is_file(), "{}", bin.display());

    // Doctor: the connector resolves; the tool is missing; --mise prints how to install it.
    let o = seikika(&["doctor", p], &env);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains("ok      connector fake"), "{}", text(&o));
    let program = portal.join("no-such-program");
    let surface = format!(
        "MISSING surface costs (./no-such-program): {} not found",
        program.display()
    );
    assert!(text(&o).contains(&surface), "{}", text(&o));
    assert!(
        text(&o).contains("MISSING tool sh-tool 9.9.9"),
        "{}",
        text(&o)
    );
    let o = seikika(&["doctor", p, "--mise"], &env);
    assert!(
        text(&o).contains("\"aqua:acme/sh-tool\" = \"9.9.9\""),
        "{}",
        text(&o)
    );

    // A lock that cannot be read has pins that nobody can check, so it is not taken for an empty one.
    let good = std::fs::read_to_string(portal.join("seikika.lock")).unwrap();
    let conflict = format!("<<<<<<< HEAD\n{good}");
    // The last one is not even text.
    for damaged in [conflict.as_bytes(), b"", b"[]", b"\xff"] {
        std::fs::write(portal.join("seikika.lock"), damaged).unwrap();
        let o = seikika(&["install", p], &env);
        assert_eq!(o.status.code(), Some(2), "{}", text(&o));
        assert!(text(&o).contains("seikika.lock: "), "{}", text(&o));
        assert_eq!(std::fs::read(portal.join("seikika.lock")).unwrap(), damaged);
    }
    std::fs::write(portal.join("seikika.lock"), good).unwrap();

    // A re-published (tampered) archive no longer matches the lock: install refuses it.
    release(&rel, target, "#!/bin/sh\necho evil\n");
    let o = seikika(&["install", p, "--frozen"], &env);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o).contains("doesn't match") && text(&o).contains("seikika.lock"),
        "{}",
        text(&o)
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// `seikika install` with only the CLI on the machine: the CLI is copied away from the other
/// binaries of this workspace, and the connectors come from a local release server.
#[test]
#[cfg(target_os = "linux")]
fn install_fetches_what_the_machine_lacks() {
    let base = tempfile::tempdir().unwrap();
    let (rel, portal, cache) = (
        base.path().join("rel"),
        base.path().join("portal"),
        base.path().join("cache"),
    );
    std::fs::create_dir_all(portal.join("authz")).unwrap();
    let cli = base.path().join("seikika");
    std::fs::copy(env!("CARGO_BIN_EXE_seikika"), &cli).unwrap();
    std::fs::write(
        portal.join("seikika.yaml"),
        r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
connectors:
  - {name: files, package: "builtin:git-files", runtime: in-image, records: [thing]}
  - {name: elsewhere, package: "builtin:scim", runtime: remote, records: [person]}
authz: {model: authz/model.fga, tuples: []}
"#,
    )
    .unwrap();
    std::fs::write(
        portal.join("authz/model.fga"),
        "model\n  schema 1.1\n\ntype user\n",
    )
    .unwrap();
    let target = seikika_api::artifacts::target();
    let version = env!("CARGO_PKG_VERSION");
    let publish = |app: &str, body: &str| {
        release_of(&rel, "seikika/seikika", version, app, target, body);
    };
    publish("seikika-connector-git-files", "#!/bin/sh\necho files\n");
    let url = serve(rel.clone());
    let run = |args: &[&str]| {
        Command::new(&cli)
            .args(args)
            .arg(&portal)
            .env("PATH", "/usr/bin:/bin")
            .env("SEIKIKA_CACHE_DIR", &cache)
            .env("SEIKIKA_RELEASES_URL", &url)
            .env_remove("SEIKIKA_CONNECTORS_DIR")
            .env_remove("SEIKIKA_OPENFGA_BIN")
            .output()
            .unwrap()
    };

    // Unpinned under --frozen, and programs the release lacks, are warnings: a portal may skip them.
    let frozen = text(&run(&["install", "--frozen"]));
    assert!(
        frozen.contains("warning: files is not installed"),
        "{frozen}"
    );
    let first = run(&["install"]);
    let said = text(&first);
    assert!(first.status.success(), "{said}");
    assert!(said.contains("warning: seikika is not installed"), "{said}");
    assert!(said.contains("warning: OpenFGA is not installed"), "{said}");
    assert!(
        !said.contains("elsewhere"),
        "a remote connector runs elsewhere: {said}"
    );
    let doctor = text(&run(&["doctor"]));
    assert!(doctor.contains("ok      connector files"), "{doctor}");
    assert!(
        doctor.contains("note    OpenFGA for permissions"),
        "{doctor}"
    );
    let lock = std::fs::read_to_string(portal.join("seikika.lock")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(&lock).unwrap();
    let key = format!("github:seikika/seikika/seikika-connector-git-files@v{version}");
    assert_eq!(lock["connectors"][&key][target].as_str().unwrap().len(), 64);

    // A pinned program that cannot be fetched is no warning under --frozen, as in CI.
    std::fs::remove_dir_all(&cache).unwrap();
    std::fs::rename(&rel, base.path().join("away")).unwrap();
    assert_eq!(run(&["install", "--frozen"]).status.code(), Some(2));
    assert!(run(&["install"]).status.success());
    std::fs::rename(base.path().join("away"), &rel).unwrap();

    // Another machine with the same lock refuses a release that changed.
    let _ = std::fs::remove_dir_all(&cache);
    publish("seikika-connector-git-files", "#!/bin/sh\necho evil\n");
    let changed = run(&["install"]);
    assert_eq!(changed.status.code(), Some(2), "{}", text(&changed));
    assert!(
        text(&changed).contains("doesn't match"),
        "{}",
        text(&changed)
    );

    // An OpenFGA archive that is not the pinned one is refused too, and nothing is kept.
    publish("seikika-connector-git-files", "#!/bin/sh\necho files\n");
    std::fs::remove_file(portal.join("seikika.lock")).unwrap();
    let (openfga, _) = seikika_api::artifacts::openfga_archive("", target).unwrap();
    let archive = rel.join(openfga.trim_start_matches('/'));
    std::fs::create_dir_all(archive.parent().unwrap()).unwrap();
    std::fs::write(&archive, "not OpenFGA").unwrap();
    let forged = run(&["install"]);
    assert_eq!(forged.status.code(), Some(2), "{}", text(&forged));
    assert!(text(&forged).contains("OpenFGA:"), "{}", text(&forged));
    assert!(
        !cache
            .join("tools/openfga/1.22.1")
            .join(target)
            .join("openfga")
            .exists()
    );
}

/// A bare git host under `host/acme/pkg.git` with tag `v0.1.0`, branch `main`, and a package tree.
fn git_package_host(base: &Path) -> (String, String) {
    let work = base.join("work");
    let bare = base.join("host/acme/pkg.git");
    std::fs::create_dir_all(bare.parent().unwrap()).unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-q", "--bare"])
            .arg(&bare)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .arg(&work)
            .status()
            .unwrap()
            .success()
    );
    let pkg = work.join("packages/demo");
    std::fs::create_dir_all(pkg.join("fragments")).unwrap();
    std::fs::write(
        pkg.join("seikika-package.yaml"),
        "apiVersion: seikika.com/package/v0\nname: demo\nversion: \"0.1.0\"\n",
    )
    .unwrap();
    // No kinds/connectors: only prove the tree is cloned and hashed.
    std::fs::write(pkg.join("fragments/empty.yaml"), "{}\n").unwrap();
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["config", "user.email", "t@example.com"])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["config", "user.name", "t"])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["add", "."])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["commit", "-q", "-m", "pkg"])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["branch", "-M", "main"])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["tag", "v0.1.0"])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["remote", "add", "origin"])
            .arg(&bare)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["push", "-q", "origin", "main", "v0.1.0"])
            .status()
            .unwrap()
            .success()
    );
    let sha = String::from_utf8(
        Command::new("git")
            .args(["-C"])
            .arg(&work)
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap()
    .trim()
    .to_owned();
    let url = format!("file://{}", base.join("host").display());
    (url, sha)
}

fn write_portal_with_package(portal: &Path, package: &str) {
    std::fs::create_dir_all(portal).unwrap();
    std::fs::write(
        portal.join("seikika.yaml"),
        format!(
            r#"
apiVersion: seikika.com/v1alpha1
portal: {{name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}}
include:
  - package: {package}
connectors:
  - {{name: workspace, package: builtin:workspace, runtime: in-image, records: [repo]}}
kinds:
  - name: Repository
    identityFrom: [connector:workspace]
    fields: {{name: {{type: string}}}}
    sources: {{default: [connector:workspace]}}
    map: [{{from: workspace/repo, id: "'repo:' + record.name", set: "{{'name': record.name}}"}}]
"#
        ),
    )
    .unwrap();
}

#[test]
fn install_git_package_tag_branch_and_commit() {
    let base = std::env::temp_dir().join(format!("seikika-pkg-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (git_url, sha) = git_package_host(&base);
    let cache = base.join("cache");

    // Semver tag → v0.1.0
    let portal_tag = base.join("portal-tag");
    write_portal_with_package(&portal_tag, "github:acme/pkg/packages/demo@0.1.0");
    let env = [
        ("SEIKIKA_GIT_URL", git_url.as_str()),
        ("SEIKIKA_CACHE_DIR", cache.to_str().unwrap()),
    ];
    let o = seikika(&["install", portal_tag.to_str().unwrap()], &env);
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        cache
            .join("packages/acme/pkg/0.1.0/packages/demo/seikika-package.yaml")
            .is_file()
    );

    // Branch main (must not become --branch vmain)
    let portal_main = base.join("portal-main");
    write_portal_with_package(&portal_main, "github:acme/pkg/packages/demo@main");
    let cache_main = base.join("cache-main");
    let env_main = [
        ("SEIKIKA_GIT_URL", git_url.as_str()),
        ("SEIKIKA_CACHE_DIR", cache_main.to_str().unwrap()),
    ];
    let o = seikika(&["install", portal_main.to_str().unwrap()], &env_main);
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        cache_main
            .join("packages/acme/pkg/main/packages/demo/seikika-package.yaml")
            .is_file()
    );

    // Full commit SHA (must not become --branch v<sha>)
    let portal_sha = base.join("portal-sha");
    write_portal_with_package(&portal_sha, &format!("github:acme/pkg/packages/demo@{sha}"));
    let cache_sha = base.join("cache-sha");
    let env_sha = [
        ("SEIKIKA_GIT_URL", git_url.as_str()),
        ("SEIKIKA_CACHE_DIR", cache_sha.to_str().unwrap()),
    ];
    let o = seikika(&["install", portal_sha.to_str().unwrap()], &env_sha);
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        cache_sha
            .join(format!(
                "packages/acme/pkg/{sha}/packages/demo/seikika-package.yaml"
            ))
            .is_file(),
        "{}",
        text(&o)
    );
    let lock: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(portal_sha.join("seikika.lock")).unwrap())
            .unwrap();
    let pin = lock["packages"][&format!("github:acme/pkg/packages/demo@{sha}")]
        .as_str()
        .unwrap();
    assert_ne!(
        pin,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let o = seikika(
        &["install", portal_sha.to_str().unwrap(), "--frozen"],
        &env_sha,
    );
    assert!(o.status.success(), "{}", text(&o));

    let _ = std::fs::remove_dir_all(&base);
}

/// A missing built-in connector gets a way to obtain it and the `--skip` list that works until
/// then (#316). Outside a Seikika checkout there is no crate to build, so the hint is a release.
#[test]
fn doctor_names_the_skip_list_and_how_to_get_a_missing_connector() {
    let root = std::env::temp_dir().join(format!("seikika-doctor-missing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("seikika.yaml"),
        "apiVersion: seikika.com/v1alpha1\nportal: {name: demo, title: Demo, owner: group:maintainers, seikika: \"0.1\"}\nconnectors:\n  - {name: nowhere, package: \"builtin:nowhere\", runtime: in-image, records: [thing]}\n  - {name: elsewhere, package: \"builtin:elsewhere\", runtime: in-image, records: [thing]}\nkinds:\n  - name: Thing\n    identityFrom: [connector:nowhere]\n    fields: {name: {type: string}}\n    sources: {default: [connector:nowhere]}\n    map: [{from: nowhere/thing, id: \"'thing:' + record.name\", set: \"{'name': record.name}\"}]\n",
    )
    .unwrap();
    let o = seikika(&["doctor", root.to_str().unwrap()], &[]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(
        out.contains("MISSING connector nowhere (builtin:nowhere): seikika-connector-nowhere not found; run seikika install, or point SEIKIKA_CONNECTORS_DIR at a directory that has it"),
        "{out}"
    );
    assert!(
        out.contains(
            "until then, run commands that start connectors with --skip nowhere,elsewhere"
        ),
        "{out}"
    );
    std::fs::remove_dir_all(root).unwrap();
}
