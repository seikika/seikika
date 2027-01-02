//! `seikika install` and `seikika doctor` (D90): packages from git or an OCI registry, released
//! executable connectors and the upstream tools a portal needs, without building anything.
//!
//! `install` downloads every `github:owner/repo[/app]@version` connector for this platform, checks
//! the archive's SHA-256 against `seikika.lock` (recording it from the release's published
//! `.sha256` the first time, unless `--frozen`), and unpacks the binary into the cache. A connector
//! also carries out the actions it lists, so there is no separate action package. A `builtin:`
//! connector or surface that this machine lacks comes the same way from the CLI's own release, and
//! a portal with permissions gets the OpenFGA server, so one downloaded CLI is enough to serve a
//! portal. Copies the machine already has are used as they are. `doctor` reports
//! whether each connector resolves and each declared tool prints its pinned version; `--mise`
//! prints the `[tools]` section that installs them.

use seikika_api::artifacts::{self, Spec};
use seikika_model::package::pin;
#[cfg(feature = "packages")]
use seikika_model::package::{GitSpec, OciSpec};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const LOCK: &str = "seikika.lock";

pub(crate) fn fail(m: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {m}");
    ExitCode::from(2)
}

pub(crate) fn manifest(portal: &Path) -> Result<(PathBuf, seikika_model::Manifest), String> {
    let src = seikika_model::load::load(portal).map_err(|e| e.to_string())?;
    let m = seikika_serve::manifest::manifest_from(&src)?;
    Ok((src.root, m))
}

/// The pins. Only a missing file means that there are none: taking a damaged one for that would trust
/// whatever is served now.
fn read_lock(root: &Path) -> Result<Value, String> {
    let path = root.join(LOCK);
    let text = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(json!({"format": pin::LOCK_FORMAT, "connectors": {}, "packages": {}}));
        }
        text => text.map_err(|e| format!("{}: {e}", path.display()))?,
    };
    pin::parse_lock(&text).map_err(|e| {
        format!(
            "{}: {e}. The pins cannot be read, so nothing is installed. Restore the file from git, or delete it to pin what is served now",
            path.display()
        )
    })
}

/// A reader finds the old file or the new one, never a part.
#[cfg(feature = "packages")]
fn write_lock(root: &Path, lock: &Value) -> Result<(), String> {
    let path = root.join(LOCK);
    let new = root.join(format!("{LOCK}.new"));
    std::fs::write(&new, seikika_derive::pyjson::pretty(lock))
        .and_then(|()| std::fs::rename(&new, &path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) use seikika_serve::manifest::sha256_hex as hex;

async fn get(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let r = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("{url}: {}", r.status()));
    }
    Ok(r.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

/// Why a program could not be installed.
enum Failure {
    /// It could not be downloaded or unpacked.
    Unavailable(String),
    /// The download is not what was pinned or published.
    Mismatch(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Failure::Unavailable(why) | Failure::Mismatch(why)) = self;
        f.write_str(why)
    }
}

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Failure::Unavailable(why)
    }
}

/// Where releases are downloaded from: GitHub, or a mirror with the same paths.
fn releases_url() -> String {
    std::env::var("SEIKIKA_RELEASES_URL").unwrap_or_else(|_| "https://github.com".into())
}

/// Download, verify and unpack one connector; returns the archive's SHA-256.
async fn install_one(
    client: &reqwest::Client,
    spec: &Spec,
    pinned: Option<&str>,
) -> Result<String, Failure> {
    let url = spec.url(&releases_url(), artifacts::target());
    let archive = get(client, &url).await?;
    let (want, source) = match pinned {
        Some(p) => (p.to_owned(), "seikika.lock"),
        None => {
            // First install: trust the release's published checksum, and record it in the lock.
            let text =
                String::from_utf8_lossy(&get(client, &format!("{url}.sha256")).await?).to_string();
            let hash = text.split_whitespace().next().unwrap_or_default();
            (hash.to_owned(), "the release's .sha256")
        }
    };
    unpack(&url, &archive, &want, source, &spec.installed())?;
    Ok(want)
}

/// The program of a first-party connector: the one this machine has, or else the one of this
/// `seikika`'s release, fetched once and checked against the release's checksum.
#[cfg(feature = "local")]
pub(crate) fn first_party_connector(name: &str) -> Result<String, String> {
    let program = seikika_api::connectors::program_for(name, "seikika-connector-");
    if Path::new(&program).is_file() || which(&program) {
        return Ok(program);
    }
    let app = name.trim_start_matches("builtin:");
    let spec = artifacts::first_party(&format!("seikika-connector-{app}"));
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let fetched = rt.block_on(install_one(&reqwest::Client::new(), &spec, None));
    fetched.map_err(|e| format!("{program} is not installed and cannot be fetched: {e}"))?;
    Ok(spec.installed().display().to_string())
}

/// Check `archive`, downloaded from `url`, against the SHA-256 that `source` gives, and put the
/// program in it that is named like `dest` there.
fn unpack(url: &str, archive: &[u8], want: &str, source: &str, dest: &Path) -> Result<(), Failure> {
    let got = hex(archive);
    if got != want {
        return Err(Failure::Mismatch(format!(
            "{url}: SHA-256 {got} doesn't match {want} ({source})"
        )));
    }
    let cache = dest.parent().ok_or("no cache directory".to_owned())?;
    std::fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let dir = tempfile::tempdir_in(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let file = dir.path().join("archive");
    std::fs::write(&file, archive).map_err(|e| e.to_string())?;
    let ok = std::process::Command::new("tar")
        .arg("-xf")
        .arg(&file)
        .arg("-C")
        .arg(dir.path())
        .status()
        .map_err(|e| format!("tar: {e}"))?
        .success();
    if !ok {
        return Err(format!("{url}: could not unpack").into());
    }
    let name = dest.file_name().unwrap_or_default();
    let found = walkdir::WalkDir::new(dir.path())
        .into_iter()
        .filter_map(Result::ok)
        .find(|e| e.file_type().is_file() && e.file_name() == name)
        .ok_or(format!(
            "{url}: no {} in the archive",
            name.to_string_lossy()
        ))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(found.path(), std::fs::Permissions::from_mode(0o755));
    }
    // A rename, so that a server that runs the old copy keeps it and none runs half a file.
    std::fs::rename(found.path(), dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    Ok(())
}

/// Fetch OpenFGA, which answers the portal's permission checks, unless this machine has it.
#[cfg(feature = "packages")]
async fn install_openfga(client: &reqwest::Client) -> Result<(), Failure> {
    let configured = std::env::var_os("SEIKIKA_OPENFGA_BIN").is_some();
    if configured || Path::new(&seikika_authz::openfga::binary()).is_file() {
        return Ok(());
    }
    let (url, sha256) = artifacts::openfga_archive(&releases_url(), artifacts::target())
        .ok_or("OpenFGA has no release for this platform".to_owned())?;
    let archive = get(client, &url).await?;
    let dest = artifacts::openfga_installed();
    unpack(&url, &archive, sha256, "pinned in this seikika", &dest)?;
    println!(
        "openfga {} → {}",
        artifacts::OPENFGA_VERSION,
        dest.display()
    );
    Ok(())
}

/// The connector and surface programs the portal names that come from a release: every
/// `github:` one with its package as the lock's key, and each `builtin:` one that this machine
/// lacks. `true` marks the second kind. Inside a Seikika checkout that builds the program, a
/// released copy would hide that the build is missing, so it is left out.
#[cfg(feature = "packages")]
fn released(root: &Path, m: &seikika_model::Manifest) -> Vec<(String, String, Spec, bool)> {
    let connectors = m
        .connectors
        .iter()
        .filter(|c| c.runtime == "in-image" || artifacts::parse(&c.package).is_some())
        .map(|c| (&c.name, &c.package, "seikika-connector-"));
    let surfaces = m
        .surfaces
        .iter()
        .map(|s| (&s.name, &s.package, "seikika-surface-"));
    let mut found: Vec<(String, String, Spec, bool)> = Vec::new();
    for (name, package, prefix) in connectors.chain(surfaces) {
        let (key, spec, builtin) = if let Some(spec) = artifacts::parse(package) {
            (package.clone(), spec, false)
        } else if let Some(builtin) = package.strip_prefix("builtin:") {
            let spec = artifacts::first_party(&format!("{prefix}{builtin}"));
            let program = seikika_api::connectors::program_for(package, prefix);
            if Path::new(&program).is_file() || checkout_of(root, &spec.app).is_some() {
                continue;
            }
            let key = format!("github:seikika/seikika/{}@v{}", spec.app, spec.version);
            (key, spec, true)
        } else {
            continue;
        };
        if !found.iter().any(|(_, seen, ..)| *seen == key) {
            found.push((name.clone(), key, spec, builtin));
        }
    }
    found
}

/// Install the portal's released programs, and OpenFGA when it has permissions; whether the lock
/// gained a pin. What a portal could do without before stays a warning: a `builtin:` program or
/// OpenFGA that cannot be fetched, such as offline or for a build that was never released. With
/// `--frozen`, a program that is pinned has to be there.
#[cfg(feature = "packages")]
fn install_programs(
    root: &Path,
    m: &seikika_model::Manifest,
    lock: &mut Value,
    frozen: bool,
    rt: &tokio::runtime::Runtime,
) -> Result<bool, String> {
    let target = artifacts::target();
    let client = reqwest::Client::new();
    let mut changed = false;
    for (name, key, spec, builtin) in released(root, m) {
        let pinned = lock["connectors"][&key][target].as_str().map(str::to_owned);
        let result = if frozen && pinned.is_none() {
            let why = unpinned(&format!("{key} for {target}"));
            Err(Failure::Unavailable(why))
        } else {
            rt.block_on(install_one(&client, &spec, pinned.as_deref()))
        };
        match result {
            Ok(sha) => {
                println!("{name} {key} → {}", spec.installed().display());
                if pinned.is_none() {
                    lock["connectors"][&key][target] = json!(sha);
                    changed = true;
                }
            }
            Err(Failure::Unavailable(why)) if builtin && !(frozen && pinned.is_some()) => {
                eprintln!("warning: {name} is not installed: {why}");
            }
            Err(e) => return Err(format!("{name}: {e}")),
        }
    }
    if m.authz.is_some() {
        match rt.block_on(install_openfga(&client)) {
            Ok(()) => {}
            Err(Failure::Unavailable(why)) => {
                eprintln!("warning: OpenFGA is not installed: {why}");
            }
            Err(e) => return Err(format!("OpenFGA: {e}")),
        }
    }
    Ok(changed)
}

/// Keep a package's bytes as they were committed. Git for Windows converts line endings by default,
/// which would give the package another pin there.
#[cfg(feature = "packages")]
const AS_COMMITTED: [&str; 2] = ["-c", "core.autocrlf=false"];

/// `git clone --branch` for a tag or branch name.
#[cfg(feature = "packages")]
fn clone_named(url: &str, checkout: &Path, name: &str) -> Result<(), String> {
    let ok = std::process::Command::new("git")
        .args(["-c", "advice.detachedHead=false"])
        .args(AS_COMMITTED)
        .args(["clone", "-q", "--depth", "1", "--branch", name, url])
        .arg(checkout)
        .status()
        .map_err(|e| format!("git: {e}"))?
        .success();
    if ok {
        Ok(())
    } else {
        Err(format!("could not clone {url} at {name}"))
    }
}

/// Shallow-fetch a commit SHA into a new checkout (no `--branch v<sha>` mistake).
#[cfg(feature = "packages")]
fn clone_commit(url: &str, checkout: &Path, sha: &str) -> Result<(), String> {
    let path = checkout.to_str().ok_or("checkout path is not UTF-8")?;
    let run = |args: &[&str]| -> Result<(), String> {
        let st = std::process::Command::new("git")
            .args(AS_COMMITTED)
            .args(args)
            .status()
            .map_err(|e| format!("git: {e}"))?;
        if st.success() {
            Ok(())
        } else {
            Err(format!("git {} failed", args.join(" ")))
        }
    };
    run(&["init", "-q", path])?;
    run(&["-C", path, "remote", "add", "origin", url])?;
    let shallow = std::process::Command::new("git")
        .args(["-C", path, "fetch", "-q", "--depth", "1", "origin", sha])
        .status()
        .map_err(|e| format!("git: {e}"))?
        .success();
    if !shallow {
        run(&["-C", path, "fetch", "-q", "origin", sha])
            .map_err(|_| format!("could not fetch {sha} from {url}"))?;
    }
    run(&["-C", path, "checkout", "-q", "FETCH_HEAD"])
        .map_err(|_| format!("could not check out {sha} from {url}"))?;
    Ok(())
}

#[cfg(feature = "packages")]
fn clone_package(url: &str, checkout: &Path, version: &str) -> Result<(), String> {
    use seikika_model::package::GitRef;
    match seikika_model::package::git_ref(version) {
        GitRef::Named(name) => clone_named(url, checkout, &name),
        GitRef::Commit(sha) => clone_commit(url, checkout, &sha),
    }
}

/// Clone beside `checkout` and move it there, so that an interrupted clone is not taken for the
/// package.
#[cfg(feature = "packages")]
fn clone_whole(url: &str, checkout: &Path, version: &str) -> Result<(), String> {
    let cache = checkout.parent().ok_or("no cache directory")?;
    let said = |e: std::io::Error| format!("{}: {e}", cache.display());
    std::fs::create_dir_all(cache).map_err(said)?;
    let dir = tempfile::tempdir_in(cache).map_err(said)?;
    let new = dir.path().join("checkout");
    clone_package(url, &new, version)?;
    match std::fs::rename(&new, checkout) {
        // Another install was faster.
        Err(_) if checkout.is_dir() => Ok(()),
        moved => moved.map_err(said),
    }
}

/// Why `--frozen` refuses `what`, and the way to pin it.
#[cfg(feature = "packages")]
fn unpinned(what: &str) -> String {
    format!(
        "{what}: not pinned in {LOCK}, and --frozen adds no pins; run seikika install without --frozen, then commit {LOCK}"
    )
}

/// Where `seikika install` gets a package from.
#[cfg(feature = "packages")]
enum Origin {
    Git(GitSpec),
    Oci(OciSpec),
    /// `SEIKIKA_PACKAGE_MIRROR`, which may serve only what the lock pins.
    Mirror(OciSpec),
}

#[cfg(feature = "packages")]
impl Origin {
    /// The origin of the include `spec`; `None` for a directory in this repository.
    fn of(spec: &str, mirror: Option<&str>) -> Result<Option<Self>, String> {
        if let Some(oci) = seikika_model::package::parse_oci(spec) {
            return Ok(Some(Origin::Oci(oci?)));
        }
        let Some(git) = seikika_model::package::parse_git(spec) else {
            return Ok(None);
        };
        Ok(Some(match mirror {
            Some(m) => Origin::Mirror(
                crate::oci::mirror_spec(m, &git).map_err(|e| format!("{spec}: {e}"))?,
            ),
            None => Origin::Git(git),
        }))
    }

    /// Put the package at `to`, which must not exist yet; returns what to print about it. A git
    /// package lands there as its whole repository.
    fn fetch(&self, spec: &str, to: &Path, rt: &tokio::runtime::Runtime) -> Result<String, String> {
        match self {
            Origin::Oci(oci) => {
                let p = rt.block_on(crate::oci::pull(oci, to))?;
                Ok(format!(" ({})", p.digest))
            }
            Origin::Mirror(oci) => {
                let p = rt
                    .block_on(crate::oci::pull(oci, to))
                    .map_err(|e| format!("{spec} from SEIKIKA_PACKAGE_MIRROR: {e}"))?;
                Ok(format!(" (mirror {})", p.digest))
            }
            Origin::Git(g) => {
                let base = std::env::var("SEIKIKA_GIT_URL");
                let base = base.unwrap_or_else(|_| "https://github.com".into());
                let url = format!("{}/{}/{}.git", base.trim_end_matches('/'), g.owner, g.repo);
                clone_whole(&url, to, &g.version).map_err(|e| format!("{spec}: {e}"))?;
                Ok(String::new())
            }
        }
    }

    /// Where [`Origin::fetch`] puts the package so that it is found at `dir`.
    fn checkout(&self, dir: &Path) -> PathBuf {
        match self {
            Origin::Git(g) => g.checkout(),
            Origin::Oci(_) | Origin::Mirror(_) => dir.to_path_buf(),
        }
    }
}

/// The current pin for a package whose old pin matches, or why the old one has to stay. Other
/// packages can match an old pin too, so the copy in the cache is compared with a new one from the
/// origin: `Err` when they differ. `fetched` says that `dir` is such a new copy already.
#[cfg(feature = "packages")]
fn renewed(
    spec: &str,
    origin: &Origin,
    dir: &Path,
    old: &str,
    fetched: bool,
    rt: &tokio::runtime::Runtime,
) -> Result<Result<String, String>, String> {
    if matches!(origin, Origin::Mirror(_)) {
        return Ok(Err(
            "a mirror cannot renew it; run seikika install with SEIKIKA_PACKAGE_MIRROR unset"
                .into(),
        ));
    }
    let cached = match pin::pin(dir) {
        Ok(pin) => pin,
        Err(why) => return Ok(Err(why)),
    };
    if fetched {
        return Ok(Ok(cached));
    }
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let new = temp.path().join("package");
    if let Err(why) = origin.fetch(spec, &new, rt) {
        return Ok(Err(why));
    }
    let new = match origin {
        Origin::Git(GitSpec {
            subdir: Some(sub), ..
        }) => new.join(sub),
        _ => new,
    };
    pin::check(&new, old).map_err(|e| format!("{spec}: {e}"))?;
    if pin::pin(&new).as_ref() != Ok(&cached) {
        return Err(format!(
            "{spec}: the copy in {} and the one served now are different packages, and both match the old pin in {LOCK}. Find out which one you reviewed. To accept the one served now, delete that directory and run seikika install again",
            dir.display()
        ));
    }
    Ok(Ok(cached))
}

/// Fetch each package into the cache and check or record its pin: a `github:` package by cloning
/// it (or, with SEIKIKA_PACKAGE_MIRROR, pulling it from that registry), an `oci://` package by
/// pulling it. A pin in the old format is replaced, except with `--frozen`.
#[cfg(feature = "packages")]
fn install_packages(
    root: &Path,
    manifest_file: &str,
    lock: &mut Value,
    frozen: bool,
    rt: &tokio::runtime::Runtime,
) -> Result<bool, String> {
    let text = std::fs::read_to_string(root.join(manifest_file)).map_err(|e| e.to_string())?;
    let doc: Value = serde_norway::from_str(&text).map_err(|e| e.to_string())?;
    let mirror = std::env::var("SEIKIKA_PACKAGE_MIRROR")
        .ok()
        .filter(|m| !m.is_empty());
    let mut changed = false;
    for spec in doc["include"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["package"].as_str())
    {
        let Some(origin) = Origin::of(spec, mirror.as_deref())? else {
            continue; // a directory in this repository: nothing to fetch
        };
        let pinned = lock["packages"][spec].as_str().map(str::to_owned);
        if matches!(origin, Origin::Mirror(_)) && pinned.is_none() {
            return Err(format!(
                "{spec}: not pinned in {LOCK}; SEIKIKA_PACKAGE_MIRROR serves only pinned packages, so pin it from git first (unset the variable and run seikika install)"
            ));
        }
        let dir = seikika_model::package::locate(root, spec);
        let checkout = origin.checkout(&dir);
        let fetched = !checkout.is_dir();
        let pulled = if fetched {
            origin.fetch(spec, &checkout, rt)?
        } else {
            String::new()
        };
        let record = match pinned {
            Some(p) => match pin::check(&dir, &p).map_err(|e| format!("{spec}: {e}"))? {
                pin::Format::Current => None,
                pin::Format::Old if frozen => {
                    old_pin(
                        spec,
                        "run seikika install without --frozen, then commit the lock",
                    );
                    None
                }
                pin::Format::Old => match renewed(spec, &origin, &dir, &p, fetched, rt)? {
                    Ok(new) => Some(new),
                    Err(why) => {
                        old_pin(spec, &why);
                        None
                    }
                },
            },
            None if frozen => return Err(unpinned(spec)),
            None => Some(pin::pin(&dir).map_err(|e| format!("{spec}: {e}"))?),
        };
        if let Some(new) = record {
            lock["packages"][spec] = json!(new);
            changed = true;
        }
        println!("package {spec} → {}{pulled}", dir.display());
    }
    Ok(changed)
}

/// Say that `spec` keeps a pin in the old format, and `why` or what to do.
#[cfg(feature = "packages")]
fn old_pin(spec: &str, why: &str) {
    eprintln!(
        "warning: {spec}: {LOCK} pins it in the old format, which a rearranged package can match: {why}"
    );
}

/// A line for each package that the lock at `root` pins in the old format.
#[cfg(feature = "local")]
fn old_pins(root: &Path) -> Vec<String> {
    let lock = read_lock(root).unwrap_or_default();
    let pins = lock["packages"].as_object().into_iter().flatten();
    pins.filter(|(_, pin)| pin.as_str().is_some_and(|p| !p.contains(':')))
        .map(|(spec, _)| format!("OLD PIN package {spec}: run seikika install, then commit {LOCK}"))
        .collect()
}

/// `seikika install`: fetch git packages, released connectors and the programs this machine lacks,
/// verify them against seikika.lock, and pin new ones.
#[cfg(feature = "packages")]
pub fn install(portal: &Path, frozen: bool) -> ExitCode {
    let (root, manifest_file) = match seikika_model::load::resolve(portal) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let mut lock = match read_lock(&root) {
        Ok(lock) => lock,
        Err(e) => return fail(e),
    };
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let mut changed = match install_packages(&root, &manifest_file, &mut lock, frozen, &rt) {
        Ok(c) => c,
        Err(e) => return fail(e),
    };
    let m = match manifest(portal) {
        Ok((_, m)) => m,
        Err(e) => return fail(e),
    };
    match install_programs(&root, &m, &mut lock, frozen, &rt) {
        Ok(pinned) => changed |= pinned,
        Err(e) => return fail(e),
    }
    if changed {
        if let Err(e) = write_lock(&root, &lock) {
            return fail(e);
        }
        println!("pinned in {}", root.join(LOCK).display());
    }
    ExitCode::SUCCESS
}

/// The version line a tool prints for its version arguments, if it runs (see `version_line`).
/// Each declared tool and whether this host has it at its pinned version: `Ok` with an `ok` line,
/// or `Err` with a `WRONG` or `MISSING` line saying what to do.
#[cfg(feature = "local")]
pub(crate) fn tool_pins(m: &seikika_model::Manifest) -> Vec<(String, Result<String, String>)> {
    m.tools
        .iter()
        .map(|(name, t)| {
            let args = t
                .version_args
                .clone()
                .unwrap_or_else(|| vec!["--version".into()]);
            let status = match tool_version(name, &args) {
                Some(v) if v.contains(&t.version) => Ok(format!("ok      tool {name} {}", t.version)),
                Some(v) => Err(format!("WRONG   tool {name}: wants {}, found \"{v}\"", t.version)),
                None => Err(format!(
                    "MISSING tool {name} {}: install it (seikika tools install, or seikika tools config --for mise)",
                    t.version
                )),
            };
            (name.clone(), status)
        })
        .collect()
}

#[cfg(feature = "local")]
pub(crate) fn tool_version(name: &str, args: &[String]) -> Option<String> {
    let out = std::process::Command::new(name).args(args).output().ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Some(version_line(&text))
}

/// The first line with a digit in it, else the first line. Some tools print a banner or their
/// name before the version (`scorecard version` opens with ASCII art, then `GitVersion: v5.7.0`).
#[cfg(feature = "local")]
fn version_line(text: &str) -> String {
    text.lines()
        .find(|l| l.bytes().any(|b| b.is_ascii_digit()))
        .or_else(|| text.lines().next())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Whether this host would confine in-image connectors, under `SEIKIKA_CONNECTOR_CONFINEMENT`.
/// Only `required` without Landlock (or a bad value) is a problem; `best-effort` without it is
/// said, not failed (D01M88668MR8K559A1NYSNQQTX0).
#[cfg(feature = "local")]
fn confinement_line(
    landlock: bool,
    setting: Result<seikika_api::confine::Confinement, String>,
) -> (bool, String) {
    use seikika_api::confine::Confinement;
    match (landlock, setting) {
        (_, Err(e)) => (true, format!("WRONG   connector confinement: {e}")),
        (true, Ok(s)) => (
            false,
            format!("ok      connector confinement: Landlock ({})", s.as_str()),
        ),
        (false, Ok(Confinement::BestEffort)) => (
            false,
            format!(
                "UNCONFINED connector confinement: no Landlock on this host, so serve starts in-image connectors unconfined ({}=best-effort; set required to refuse them)",
                Confinement::VAR
            ),
        ),
        (false, Ok(Confinement::Required)) => (
            true,
            format!(
                "REFUSED connector confinement: no Landlock on this host and {}=required, so serve would not start in-image connectors",
                Confinement::VAR
            ),
        ),
    }
}

/// Print the confinement line when the portal has in-image connectors; 1 if it is a problem.
#[cfg(feature = "local")]
fn doctor_confinement(m: &seikika_model::Manifest) -> usize {
    if !m.connectors.iter().any(|c| c.runtime == "in-image") {
        return 0;
    }
    let (problem, line) = confinement_line(
        seikika_api::confine::available(),
        seikika_api::confine::Confinement::from_env(),
    );
    println!("{line}");
    usize::from(problem)
}

/// The runner jobs that name a `check` command: (job name, argv). `seikika doctor` runs each one;
/// the connector itself ignores it (#489).
#[cfg(feature = "local")]
fn check_jobs(config: &Value) -> Vec<(String, Vec<String>)> {
    let jobs = config["jobs"].as_array().into_iter().flatten();
    jobs.filter_map(|job| {
        let argv: Vec<String> = job["check"]
            .as_array()?
            .iter()
            .filter_map(|a| a.as_str().map(str::to_owned))
            .collect();
        let name = job["name"].as_str().unwrap_or("job").to_owned();
        (!argv.is_empty()).then_some((name, argv))
    })
    .collect()
}

/// Run one `check` command in `root`: `Err` with what it printed (stdout, else stderr) when it
/// exits non-zero or cannot start.
#[cfg(feature = "local")]
fn run_check(root: &Path, argv: &[String]) -> Result<(), String> {
    let out = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", argv[0]))?;
    if out.status.success() {
        return Ok(());
    }
    let printed = if out.stdout.trim_ascii().is_empty() {
        &out.stderr
    } else {
        &out.stdout
    };
    let text = String::from_utf8_lossy(printed).trim().to_owned();
    Err(if text.is_empty() {
        format!("{} exited with {}", argv[0], out.status)
    } else {
        text
    })
}

/// Print each in-image connector job's `check` result; the names of connectors whose check failed.
#[cfg(feature = "local")]
fn doctor_checks(m: &seikika_model::Manifest) -> Vec<String> {
    let mut failed = Vec::new();
    for c in m.connectors.iter().filter(|c| c.runtime == "in-image") {
        let config = seikika_api::connectors::resolve_config(
            &c.name,
            c.config.as_ref().unwrap_or(&Value::Null),
        );
        let root = PathBuf::from(config["root"].as_str().unwrap_or("."));
        for (job, argv) in check_jobs(&config) {
            let what = if job == c.name {
                format!("connector {job}")
            } else {
                format!("connector {} job {job}", c.name)
            };
            match run_check(&root, &argv) {
                Ok(()) => println!("ok      {what}: prerequisites found"),
                Err(why) => {
                    println!("MISSING {what}: prerequisites");
                    for line in why.lines() {
                        println!("          {line}");
                    }
                    if !failed.contains(&c.name) {
                        failed.push(c.name.clone());
                    }
                }
            }
        }
    }
    failed
}

/// Why an in-image connector cannot start, when its program is missing: the program, how to get
/// it, and how to leave the connector out (#435). `None` when the program is there.
#[cfg(feature = "local")]
pub(crate) fn missing_connector(
    root: &Path,
    c: &seikika_model::manifest::Connector,
    program: &str,
) -> Option<String> {
    if Path::new(program).is_file() || which(program) {
        return None;
    }
    let hint = connector_install_hint(root, c);
    Some(format!(
        "{program} ({}) not found; {hint}, or leave the connector out with --skip {}",
        c.package, c.name
    ))
}

#[cfg(feature = "local")]
fn connector_install_hint(root: &Path, c: &seikika_model::manifest::Connector) -> String {
    if c.resolved_package.is_some() {
        "check the path relative to the file that declares the connector".into()
    } else if artifacts::parse(&c.package).is_some() {
        "run seikika install".into()
    } else {
        build_hint(root, &c.package)
    }
}

/// The Seikika checkout above the portal that builds `program`, if it is in one.
fn checkout_of(root: &Path, program: &str) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let builds = |dir: &&Path| {
        dir.join("crates")
            .join(program)
            .join("Cargo.toml")
            .is_file()
    };
    root.ancestors().find(builds).map(Path::to_path_buf)
}

/// How to get a missing `builtin:` connector binary: the cargo build in a Seikika checkout (found
/// from the portal upward), otherwise `seikika install` or `SEIKIKA_CONNECTORS_DIR`.
#[cfg(feature = "local")]
fn build_hint(root: &Path, package: &str) -> String {
    let built = package.strip_prefix("builtin:").and_then(|name| {
        let name = format!("seikika-connector-{name}");
        Some((checkout_of(root, &name)?, name))
    });
    match built {
        Some((dir, name)) => format!(
            "build it with `cargo build -p {name}` in {}, or point SEIKIKA_CONNECTORS_DIR at a directory that has it",
            dir.display()
        ),
        _ => "run seikika install, or point SEIKIKA_CONNECTORS_DIR at a directory that has it"
            .to_owned(),
    }
}

/// Whether this host has the OpenFGA server. Only serving needs it, so it is not a problem here.
#[cfg(feature = "local")]
fn openfga_line() -> String {
    let program = seikika_authz::openfga::binary();
    if Path::new(&program).is_file() {
        return format!("ok      OpenFGA for permissions: {program}");
    }
    "note    OpenFGA for permissions not found; serve needs it: run seikika install, or set SEIKIKA_OPENFGA_BIN".into()
}

/// `seikika doctor`: report connectors and tools (exit 1 on problems), or print the mise config.
#[cfg(feature = "local")]
pub fn doctor(portal: &Path, mise: bool) -> ExitCode {
    let (root, m) = match manifest(portal) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    if mise {
        println!("[tools]");
        for (name, t) in &m.tools {
            let id = crate::tools::id_for(t, "mise").unwrap_or_else(|| name.clone());
            println!("\"{id}\" = \"{}\"", t.version);
        }
        return ExitCode::SUCCESS;
    }
    let mut problems = 0;
    let mut missing: Vec<String> = Vec::new();
    for c in m.connectors.iter().filter(|c| c.runtime == "in-image") {
        let bin = seikika_api::connectors::connector_program(c);
        let found = Path::new(&bin).is_file() || which(&bin);
        if !found {
            problems += 1;
            missing.push(c.name.clone());
        }
        let hint = connector_install_hint(&root, c);
        println!(
            "{} connector {} ({}){}",
            if found { "ok     " } else { "MISSING" },
            c.name,
            c.package,
            if found {
                String::new()
            } else {
                format!(": {bin} not found; {hint}")
            }
        );
    }
    for name in doctor_checks(&m) {
        problems += 1;
        if !missing.contains(&name) {
            missing.push(name);
        }
    }
    if !missing.is_empty() {
        println!(
            "        until then, run commands that start connectors with --skip {}",
            missing.join(",")
        );
    }
    problems += doctor_surfaces(&m);
    problems += doctor_confinement(&m);
    if m.authz.is_some() {
        println!("{}", openfga_line());
    }
    for line in old_pins(&root) {
        println!("{line}");
    }
    for (_, status) in tool_pins(&m) {
        match status {
            Ok(line) => println!("{line}"),
            Err(line) => {
                problems += 1;
                println!("{line}");
            }
        }
    }
    if problems == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Print whether the program of each surface is there; how many are not.
#[cfg(feature = "local")]
fn doctor_surfaces(m: &seikika_model::Manifest) -> usize {
    let mut missing = 0;
    for surface in &m.surfaces {
        let bin = seikika_api::surfaces::program_of(surface);
        let found = Path::new(&bin).is_file() || which(&bin);
        let (name, package) = (&surface.name, &surface.package);
        if found {
            println!("ok      surface {name} ({package})");
        } else {
            missing += 1;
            let hint = if surface.resolved_package.is_some() {
                "; check the path relative to the file that declares the surface"
            } else {
                ""
            };
            println!("MISSING surface {name} ({package}): {bin} not found{hint}");
        }
    }
    missing
}

#[cfg(feature = "local")]
fn which(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
        .unwrap_or(false)
}

/// Copy a directory tree, leaving out `skip` names (such as `.git`) at any depth.
#[cfg(feature = "packages")]
fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let name = e.file_name();
        if skip.iter().any(|s| name == *s) {
            continue;
        }
        let (src, dst) = (e.path(), to.join(&name));
        if src.is_dir() {
            copy_tree(&src, &dst, skip)?;
        } else {
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
        }
    }
    Ok(())
}

/// Where a vendored package came from, without the machine's layout: a `github:` spec as given,
/// a local path relative to the portal (`../seikika/packages/sarif`), else the package directory's
/// name. `VENDORED.json` is committed, and an absolute `/home/<user>/...` doesn't belong there.
#[cfg(feature = "packages")]
fn portable_source(spec: &str, dir: &Path, portal: &Path) -> String {
    if spec.contains(':') && !Path::new(spec).exists() {
        return spec.to_owned();
    }
    let (Ok(to), Ok(from)) = (dir.canonicalize(), portal.canonicalize()) else {
        return spec.to_owned();
    };
    let common = to
        .components()
        .zip(from.components())
        .take_while(|(a, b)| a == b)
        .count();
    if common <= 1 {
        // Nothing shared but the root: a relative path would only restate the absolute one.
        return to
            .file_name()
            .map_or_else(|| spec.to_owned(), |n| n.to_string_lossy().into());
    }
    let ups = from.components().count() - common;
    let rest: PathBuf = to.components().skip(common).collect();
    let rel: PathBuf = std::iter::repeat_n(Path::new(".."), ups)
        .collect::<PathBuf>()
        .join(rest);
    rel.to_string_lossy().replace('\\', "/")
}

/// `seikika vendor`: copy a package (a directory, or a `github:` spec already in the cache from
/// `seikika install`) into `<portal>/packages/<name>`, with its test portal, so the portal needs no
/// network and its definitions keep the evidence the package ships
/// (D01M99N8QYMHMHDV1N7H97AV9EZ). Writes `VENDORED.json` (where it came from, its version and
/// content hash) and prints the `include` entry to use.
#[cfg(feature = "packages")]
pub fn vendor(spec: &str, portal: &Path) -> ExitCode {
    let run = || -> Result<String, String> {
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        let dir = seikika_model::package::locate(&here, spec);
        let meta: Value = std::fs::read_to_string(dir.join("seikika-package.yaml"))
            .map_err(|e| {
                format!(
                    "{}: {e} (for a github: or oci:// package, run `seikika install` first)",
                    dir.join("seikika-package.yaml").display()
                )
            })
            .and_then(|t| serde_norway::from_str(&t).map_err(|e| e.to_string()))?;
        let name = meta["name"]
            .as_str()
            .ok_or("seikika-package.yaml has no name")?;
        let root = if portal.is_dir() {
            portal.to_path_buf()
        } else {
            portal.parent().unwrap_or(Path::new(".")).to_path_buf()
        };
        let to = root.join("packages").join(name);
        if to.exists() {
            std::fs::remove_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        copy_tree(&dir, &to, &[".git"])?;
        let record = serde_json::json!({
            "source": portable_source(spec, &dir, &root),
            "version": meta["version"],
            "contentHash": pin::pin(&to)?,
        });
        std::fs::write(
            to.join("VENDORED.json"),
            seikika_derive::pyjson::pretty(&record),
        )
        .map_err(|e| e.to_string())?;
        Ok(format!(
            "vendored {name} {} into {}\ninclude:\n  - package: packages/{name}\n    with: {{}}   # the package's parameters (see its README)",
            meta["version"].as_str().unwrap_or("?"),
            to.display()
        ))
    };
    match run() {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

#[cfg(feature = "portal")]
#[cfg(test)]
mod tests {
    #[test]
    fn a_missing_connector_says_how_to_get_it_or_skip_it() {
        let c: seikika_model::manifest::Connector = serde_json::from_value(serde_json::json!({
            "name": "seikika", "package": "builtin:runner", "runtime": "in-image", "records": []
        }))
        .unwrap();
        let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let why = super::missing_connector(checkout, &c, "seikika-connector-no-such").unwrap();
        assert!(
            why.contains("`cargo build -p seikika-connector-runner`"),
            "{why}"
        );
        assert!(why.ends_with("--skip seikika"), "{why}");
        let elsewhere = std::env::temp_dir();
        let why = super::missing_connector(&elsewhere, &c, "seikika-connector-no-such").unwrap();
        assert!(why.contains("run seikika install"), "{why}");
        let present = std::env::current_exe().unwrap();
        assert_eq!(
            super::missing_connector(checkout, &c, present.to_str().unwrap()),
            None
        );
    }

    #[test]
    fn version_line_skips_a_banner() {
        let scorecard = "  __  ____\n / / / ___|\n./scorecard: OpenSSF Scorecard\n\nGitVersion:    v5.7.0\nGitCommit: d7552fb";
        assert_eq!(super::version_line(scorecard), "GitVersion:    v5.7.0");
        assert_eq!(super::version_line("ruff 0.14.0\n"), "ruff 0.14.0");
        assert_eq!(super::version_line("no version here\n"), "no version here");
        assert_eq!(super::version_line(""), "");
    }

    use super::*;

    #[test]
    fn doctor_says_when_connectors_would_run_unconfined() {
        use seikika_api::confine::Confinement;
        let (p, l) = confinement_line(true, Ok(Confinement::Required));
        assert!(!p && l.starts_with("ok "), "{l}");
        let (p, l) = confinement_line(false, Ok(Confinement::BestEffort));
        assert!(!p && l.starts_with("UNCONFINED"), "{l}");
        let (p, l) = confinement_line(false, Ok(Confinement::Required));
        assert!(p && l.starts_with("REFUSED"), "{l}");
        let (p, _) = confinement_line(true, Confinement::parse("strict"));
        assert!(p);
    }

    #[test]
    fn doctor_runs_each_jobs_check_and_reports_what_it_prints() {
        let config = json!({"jobs": [
            {"name": "tasks", "command": ["true"], "check": ["sh", "-c", "echo mise is not on PATH; exit 1"]},
            {"name": "quiet", "command": ["true"], "check": ["sh", "-c", "echo gone >&2; exit 3"]},
            {"name": "fine", "command": ["true"], "check": ["true"]},
            {"name": "none", "command": ["true"]},
        ]});
        let jobs = check_jobs(&config);
        let names: Vec<_> = jobs.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["tasks", "quiet", "fine"]);
        let here = Path::new(".");
        assert_eq!(
            run_check(here, &jobs[0].1).unwrap_err(),
            "mise is not on PATH"
        );
        assert_eq!(run_check(here, &jobs[1].1).unwrap_err(), "gone");
        assert_eq!(run_check(here, &jobs[2].1), Ok(()));
        let absent = ["seikika-no-such-program".to_owned()];
        assert!(
            run_check(here, &absent)
                .unwrap_err()
                .starts_with("seikika-no-such-program: ")
        );
    }

    #[test]
    fn vendored_sources_carry_no_machine_layout() {
        let base = std::env::temp_dir().join(format!("seikika-vendor-src-{}", std::process::id()));
        let (kit, portal) = (
            base.join("seikika/packages/sarif"),
            base.join("repo/.seikika"),
        );
        std::fs::create_dir_all(&kit).unwrap();
        std::fs::create_dir_all(&portal).unwrap();
        let abs = kit.to_string_lossy().into_owned();
        assert_eq!(
            portable_source(&abs, &kit, &portal),
            "../../seikika/packages/sarif"
        );
        let gh = "github:acme/kits/packages/sarif@v1";
        assert_eq!(portable_source(gh, &kit, &portal), gh);
        let _ = std::fs::remove_dir_all(&base);
    }
}
