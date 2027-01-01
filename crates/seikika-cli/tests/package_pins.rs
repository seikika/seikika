//! `seikika install` and package pins, against a Git host in a temporary directory: what a moved
//! tag can no longer do, and how a lock with old pins moves to the current format.
#![cfg(unix)]

use seikika_model::package::{content_hash, pin};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SPEC: &str = "github:acme/pkg@1.0.0";
const META: &str = "apiVersion: seikika.com/package/v0\nname: demo\nversion: 1.0.0\n";
const FRAGMENT: &str = "{}\n";

struct Host {
    dir: tempfile::TempDir,
}

impl Host {
    fn new() -> Self {
        let host = Host {
            dir: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(host.portal()).unwrap();
        std::fs::write(
            host.portal().join("seikika.yaml"),
            format!("apiVersion: seikika.com/v1alpha1\nportal: {{name: demo, title: Demo, owner: group:maintainers, seikika: \"0.1\"}}\ninclude:\n  - package: '{SPEC}'\n"),
        )
        .unwrap();
        host
    }

    fn portal(&self) -> PathBuf {
        self.dir.path().join("portal")
    }

    fn cache(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    fn cached(&self) -> PathBuf {
        self.cache().join("packages/acme/pkg/1.0.0")
    }

    /// Serve `files` as the only commit, tagged v1.0.0; returns the published directory.
    fn publish(&self, files: &[(&str, &str)]) -> PathBuf {
        let repo = self.dir.path().join("host/acme/pkg.git");
        let _ = std::fs::remove_dir_all(&repo);
        for (path, content) in files {
            let file = repo.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, content).unwrap();
        }
        self.tag(&repo);
        repo
    }

    fn tag(&self, repo: &Path) {
        for args in [
            "init -q",
            "add -A",
            "-c user.name=t -c user.email=t@example.com commit -q -m x",
            "tag -f v1.0.0",
        ] {
            let mut git = Command::new("git");
            git.arg("-C").arg(repo).args(args.split(' '));
            git.env("GIT_CONFIG_GLOBAL", "/dev/null");
            assert!(git.output().unwrap().status.success(), "git {args}");
        }
    }

    fn seikika(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_seikika"));
        c.args(args).arg(self.portal());
        c.env_remove("SEIKIKA_PACKAGE_MIRROR");
        c.env("SEIKIKA_CACHE_DIR", self.cache());
        let url = format!("file://{}", self.dir.path().join("host").display());
        c.env("SEIKIKA_GIT_URL", url);
        c
    }

    fn write_pin(&self, pin: &str) {
        let lock = serde_json::json!({"format": pin::LOCK_FORMAT, "packages": {SPEC: pin}});
        std::fs::write(self.portal().join("seikika.lock"), lock.to_string()).unwrap();
    }

    fn read_pin(&self) -> String {
        let text = std::fs::read_to_string(self.portal().join("seikika.lock")).unwrap();
        let lock = pin::parse_lock(&text).unwrap();
        assert!(seikika_model::schema::lock().is_valid(&lock), "{lock}");
        lock["packages"][SPEC].as_str().unwrap().to_owned()
    }
}

fn text(o: &Output) -> String {
    [&o.stdout, &o.stderr]
        .map(|b| String::from_utf8_lossy(b))
        .concat()
}

fn passes(o: &Output) -> String {
    assert!(o.status.success(), "{}", text(o));
    text(o)
}

fn fails(o: &Output) -> String {
    assert!(!o.status.success(), "{}", text(o));
    text(o)
}

fn honest() -> [(&'static str, &'static str); 3] {
    [
        ("seikika-package.yaml", META),
        ("README.md", "Read me"),
        ("fragments/a.yaml", FRAGMENT),
    ]
}

/// The bytes of [`honest`], with the fragment inside the README.
fn rearranged(readme: &str) -> [(&str, &str); 2] {
    [("seikika-package.yaml", META), ("README.md", readme)]
}

#[test]
fn a_moved_tag_with_rearranged_files_is_refused() {
    let host = Host::new();
    let old = content_hash(&host.publish(&honest()));
    passes(&host.seikika(&["install"]));
    assert!(host.read_pin().starts_with(pin::PREFIX));
    passes(&host.seikika(&["validate"]));

    let readme = format!("Read mefragments/a.yaml\0{FRAGMENT}");
    let served = host.publish(&rearranged(&readme));
    assert_eq!(content_hash(&served), old, "the old pin does not notice");
    std::fs::remove_dir_all(host.cache()).unwrap();
    for args in [&["install", "--frozen"][..], &["install"], &["validate"]] {
        let said = fails(&host.seikika(args));
        assert!(said.contains("doesn't match seikika.lock"), "{said}");
    }
}

#[test]
fn install_renews_an_old_pin_and_frozen_only_warns() {
    let host = Host::new();
    let old = content_hash(&host.publish(&honest()));
    host.write_pin(&old);

    let said = passes(&host.seikika(&["install", "--frozen"]));
    assert!(
        said.contains("warning: ") && said.contains("old format"),
        "{said}"
    );
    assert_eq!(host.read_pin(), old, "--frozen leaves the lock alone");
    passes(&host.seikika(&["validate"]));
    assert!(text(&host.seikika(&["doctor"])).contains("OLD PIN package github:acme/pkg"));

    let said = passes(&host.seikika(&["install"]));
    assert!(!said.contains("warning"), "{said}");
    assert_eq!(host.read_pin(), pin::pin(&host.cached()).unwrap());
    for args in [&["install", "--frozen"][..], &["validate"], &["doctor"]] {
        let said = passes(&host.seikika(args));
        assert!(
            !said.contains("old format") && !said.contains("OLD PIN"),
            "{said}"
        );
    }
}

#[test]
fn an_old_pin_is_not_renewed_when_two_packages_match_it() {
    let host = Host::new();
    let old = content_hash(&host.publish(&honest()));
    host.write_pin(&old);
    passes(&host.seikika(&["install", "--frozen"]));

    let readme = format!("Read mefragments/a.yaml\0{FRAGMENT}");
    host.publish(&rearranged(&readme));
    let said = fails(&host.seikika(&["install"]));
    assert!(said.contains("different packages"), "{said}");
    assert_eq!(host.read_pin(), old);
}

#[test]
fn an_old_pin_stays_while_the_origin_cannot_be_reached() {
    let host = Host::new();
    let old = content_hash(&host.publish(&honest()));
    host.write_pin(&old);
    passes(&host.seikika(&["install", "--frozen"]));
    std::fs::remove_dir_all(host.dir.path().join("host")).unwrap();
    let said = passes(&host.seikika(&["install"]));
    assert!(said.contains("could not clone"), "{said}");
    assert_eq!(host.read_pin(), old);
}

#[test]
fn a_package_with_a_link_gets_no_pin_but_keeps_an_old_one() {
    let host = Host::new();
    let repo = host.publish(&honest());
    std::os::unix::fs::symlink("README.md", repo.join("CLAUDE.md")).unwrap();
    host.tag(&repo);
    let said = fails(&host.seikika(&["install"]));
    assert!(
        said.contains("CLAUDE.md: a package holds only files"),
        "{said}"
    );
    assert!(!host.portal().join("seikika.lock").exists());

    let old = content_hash(&host.cached());
    host.write_pin(&old);
    let said = passes(&host.seikika(&["install"]));
    assert!(
        said.contains("old format") && said.contains("CLAUDE.md"),
        "{said}"
    );
    assert_eq!(host.read_pin(), old);
}

#[test]
fn a_machine_that_converts_line_endings_pins_the_same_package() {
    let host = Host::new();
    let published = pin::pin(&host.publish(&honest())).unwrap();
    let config = host.dir.path().join("gitconfig");
    std::fs::write(&config, "[core]\n\tautocrlf = true\n").unwrap();
    let mut install = host.command(&["install"]);
    passes(&install.env("GIT_CONFIG_GLOBAL", &config).output().unwrap());
    assert_eq!(host.read_pin(), published);
}

#[test]
fn a_lock_that_0_20_0_wrote_is_read_and_renewed() {
    // The published 0.20.0 CLI wrote this for the package in `honest`; its connector pins are left out.
    let written = include_str!("fixtures/lock-0.20.0.json");
    let host = Host::new();
    host.publish(&honest());
    let lock = host.portal().join("seikika.lock");
    std::fs::write(&lock, written).unwrap();
    passes(&host.seikika(&["install", "--frozen"]));
    assert_eq!(std::fs::read_to_string(&lock).unwrap(), written);
    passes(&host.seikika(&["install"]));
    assert_eq!(host.read_pin(), pin::pin(&host.cached()).unwrap());
}

#[test]
fn a_cached_package_without_a_pin_loads_and_only_frozen_refuses_it() {
    let host = Host::new();
    host.publish(&honest());
    passes(&host.seikika(&["install"]));
    std::fs::remove_file(host.portal().join("seikika.lock")).unwrap();
    let said = passes(&host.seikika(&["validate"]));
    assert!(!said.contains("seikika.lock"), "{said}");
    let said = fails(&host.seikika(&["install", "--frozen"]));
    assert!(said.contains("not pinned"), "{said}");
}

#[test]
fn a_lock_entry_is_found_by_the_exact_include_text() {
    let host = Host::new();
    host.publish(&honest());
    passes(&host.seikika(&["install"]));
    let lock = host.portal().join("seikika.lock");
    let other = std::fs::read_to_string(&lock)
        .unwrap()
        .replace("@1.0.0", "@v1.0.0");
    std::fs::write(&lock, other).unwrap();
    let said = fails(&host.seikika(&["install", "--frozen"]));
    assert!(said.contains(&format!("{SPEC}: not pinned")), "{said}");
}

#[test]
fn a_package_for_later_releases_is_not_pinned() {
    let host = Host::new();
    let meta = format!("{META}seikika: '>=9000.0'\n");
    host.publish(&[
        ("seikika-package.yaml", &meta),
        ("fragments/a.yaml", FRAGMENT),
    ]);
    let out = fails(&host.seikika(&["install"]));
    assert!(out.contains(SPEC) && out.contains(">=9000.0.0"), "{out}");
    assert!(!host.portal().join("seikika.lock").exists());
}
