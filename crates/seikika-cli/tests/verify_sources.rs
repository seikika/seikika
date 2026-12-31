//! `seikika verify --sources`: whether a running portal serves what its catalog files say.

use std::fs;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const READER: &str = "tbx_verify-sources-0123456789abcdef";
const ADMIN: &str = "tbx_verify-admin-0123456789abcdef";

/// A directory with the connectors alone, as `seikika install` keeps them: `seikika` is neither
/// beside them nor on the PATH. Cargo builds them for no test of this package, so this one does.
fn connectors() -> tempfile::TempDir {
    let names =
        ["git-files", "http", "runner", "assessments"].map(|n| format!("seikika-connector-{n}"));
    let seikika = Path::new(env!("CARGO_BIN_EXE_seikika"));
    let target = seikika.ancestors().nth(2).unwrap();
    let built = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--locked"])
        .args(names.iter().flat_map(|name| ["--package", name]))
        .arg("--target-dir")
        .arg(target)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status();
    assert!(built.unwrap().success());
    let alone = tempfile::tempdir().unwrap();
    for name in names {
        fs::copy(target.join("debug").join(&name), alone.path().join(&name)).unwrap();
    }
    alone
}

fn seikika(connectors: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("SEIKIKA_")) {
        command.env_remove(name);
    }
    command.env("SEIKIKA_CONNECTORS_DIR", connectors);
    command.env("PATH", "/usr/bin:/bin");
    command
}

/// A portal over one component file, without an access model.
fn portal(dir: &Path) {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let packages = packages.canonicalize().unwrap();
    let backstage = packages.join("backstage").display().to_string();
    // Only its panels ask GitHub, so no secret for it is needed.
    let github = packages.join("tools/github").display().to_string();
    fs::create_dir_all(dir.join("repos/web")).unwrap();
    owned_by(dir, "platform");
    let manifest = format!(
        "apiVersion: seikika.com/v1alpha1
portal: {{name: acme, title: Acme, owner: group:maintainers, seikika: \"0.17\"}}
include: [{{package: {backstage}}}, {{package: {github}}}]
connectors:
- name: catalog
  package: builtin:git-files
  runtime: in-image
  config: {{org: acme, root: {root}, paths: [catalog-info.yaml], backstage: {{deployment: default, orgFrom: []}}}}
  records: [backstage-api, backstage-component, backstage-domain, backstage-group, backstage-resource, backstage-system, backstage-user]
",
        root = dir.join("repos").display()
    );
    fs::write(dir.join("seikika.yaml"), manifest).unwrap();
}

fn owned_by(dir: &Path, owner: &str) {
    let text = format!(
        "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: {{name: web}}\nspec: {{type: service, lifecycle: production, owner: {owner}}}\n"
    );
    fs::write(dir.join("repos/web/catalog-info.yaml"), text).unwrap();
}

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(connectors: &Path, dir: &Path) -> (Server, String) {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = free.local_addr().unwrap().to_string();
    drop(free);
    let server = seikika(connectors)
        .arg("serve")
        .arg(dir)
        .args(["--listen", &address])
        .env("SEIKIKA_STATE_DIR", dir.join("state"))
        .env("SEIKIKA_AUTH_MODE", "token")
        .env("SEIKIKA_ALLOW_UNRESTRICTED", "1")
        .env("SEIKIKA_PATS", format!("catalog-reader={READER}"))
        // Only the server has it: nothing asks GitHub until somebody opens a panel.
        .env("SEIKIKA_SECRET_GITHUB_TOKEN", "unused")
        .env_remove("DATABASE_URL")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    while TcpStream::connect(&address).is_err() {
        assert!(Instant::now() < end, "the server does not listen");
        std::thread::sleep(Duration::from_millis(50));
    }
    (Server(server), format!("http://{address}"))
}

#[test]
fn a_reader_can_tell_whether_a_portal_serves_its_sources() {
    let temp = tempfile::tempdir().unwrap();
    let connectors = connectors();
    let connectors = connectors.path();
    portal(temp.path());
    let (_server, url) = serve(connectors, temp.path());
    let verify = |token: &str, timeout: &str| {
        let output = seikika(connectors)
            .arg("verify")
            .arg(temp.path())
            .args(["--sources", "--token", token, "--timeout", timeout])
            // The default address of the command, moved by the variable that all commands read.
            .env("SEIKIKA_URL", &url)
            .output()
            .unwrap();
        let said = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
        (output.status.code(), said)
    };

    let (code, said) = verify(READER, "30");
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("1 Component"), "{said}");

    let (code, said) = verify(ADMIN, "0");
    assert_eq!(code, Some(1), "a token that nobody has: {said}");

    // What the command compares with is another version of the files than the portal reads.
    let other = tempfile::tempdir().unwrap();
    portal(other.path());
    owned_by(other.path(), "somebody-else");
    let output = seikika(connectors)
        .arg("verify")
        .arg(other.path())
        .args([
            "--sources",
            "--token",
            READER,
            "--timeout",
            "0",
            "--url",
            &url,
        ])
        .output()
        .unwrap();
    let said = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{said}");
    let why = said.lines().find(|line| line.starts_with("FAIL  sources"));
    let why = why.unwrap_or_else(|| panic!("{said}"));
    assert!(why.contains("component:default/web has owner"), "{why}");
}
