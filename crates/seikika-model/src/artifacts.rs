//! Executable connectors from releases (D90): a connector's `package:` of the form
//! `github:owner/repo[/app]@version` names the release asset `<app>-<target>.tar.xz` (`.zip` on
//! Windows) at tag `v<version>`, the layout `dist` produces.
//! `seikika install` downloads it, checks it against the portal's `seikika.lock`, and unpacks it
//! into the cache, where [`Spec::installed`] finds it.
//!
//! The same cache holds what a portal needs beside the CLI when the machine has no copy of its
//! own: the first-party programs of the CLI's release ([`first_party`]) and the OpenFGA server
//! ([`openfga_installed`]).

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// A released executable: repository, app (binary) name and version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub owner: String,
    pub repo: String,
    pub app: String,
    pub version: String,
}

/// Parse `github:owner/repo[/app]@version`; `None` for any other package.
pub fn parse(package: &str) -> Option<Spec> {
    let rest = package.strip_prefix("github:")?;
    let (path, version) = rest.rsplit_once('@')?;
    let mut parts = path.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let app = parts.next().unwrap_or(repo);
    if owner.is_empty() || repo.is_empty() || version.is_empty() || parts.next().is_some() {
        return None;
    }
    Some(Spec {
        owner: owner.into(),
        repo: repo.into(),
        app: app.into(),
        version: version.trim_start_matches('v').into(),
    })
}

/// This platform's Rust target triple, as release assets are named.
pub fn target() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        _ => "unsupported",
    }
}

/// A program Seikika ships, such as `seikika-connector-git-files`, from this build's own release.
pub fn first_party(program: &str) -> Spec {
    Spec {
        owner: "seikika".into(),
        repo: "seikika".into(),
        app: program.into(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

/// The OpenFGA release this build is tested with; the server image carries the same one.
pub const OPENFGA_VERSION: &str = "1.23.1";

/// OpenFGA's archive names and their SHA-256, by Rust target.
const OPENFGA_ARCHIVES: [(&str, &str, &str); 5] = [
    (
        "x86_64-unknown-linux-gnu",
        "linux_amd64",
        "57a3d933d4b1545279b5a5503acc72a45de90a68f915745b8a4e27d4f7f97545",
    ),
    (
        "aarch64-unknown-linux-gnu",
        "linux_arm64",
        "ba8f9334950fb37e598f8ef54abae7c2eb273bdccd2110ce54e53f71b0c06474",
    ),
    (
        "x86_64-apple-darwin",
        "darwin_amd64",
        "87e6452207ad8bd0a10f95dc17f139bd9462d7f1929bf443c304670abe0f1f43",
    ),
    (
        "aarch64-apple-darwin",
        "darwin_arm64",
        "12958c494da1cb76002ffdefc5f51bfaa31987200465ae52afbc483636ab0e7e",
    ),
    (
        "x86_64-pc-windows-msvc",
        "windows_amd64",
        "ade654c40bb75d7ba9b23aec1de9735270c77bb623f3d011187aca55a599bd04",
    ),
];

/// The URL of OpenFGA's archive for `target` under `base`, and its SHA-256; `None` where Seikika
/// has no release either.
pub fn openfga_archive(base: &str, target: &str) -> Option<(String, &'static str)> {
    let (_, platform, sha256) = OPENFGA_ARCHIVES.iter().find(|(t, ..)| *t == target)?;
    let url = format!(
        "{}/openfga/openfga/releases/download/v{OPENFGA_VERSION}/openfga_{OPENFGA_VERSION}_{platform}.tar.gz",
        base.trim_end_matches('/'),
    );
    Some((url, sha256))
}

/// Where `seikika install` puts the OpenFGA server.
pub fn openfga_installed() -> PathBuf {
    cache_dir()
        .join("tools/openfga")
        .join(OPENFGA_VERSION)
        .join(target())
        .join(format!("openfga{}", std::env::consts::EXE_SUFFIX))
}

/// The program that runs, to start it again. An upgrade puts a new file at its path, which is then
/// the one to start: Linux names the old one with a mark behind its path, where there is no file.
pub fn own_program() -> std::io::Result<PathBuf> {
    std::env::current_exe().map(present)
}

fn present(program: PathBuf) -> PathBuf {
    let marked = program.to_str().and_then(|p| p.strip_suffix(" (deleted)"));
    match marked {
        Some(path) if !program.exists() => PathBuf::from(path),
        _ => program,
    }
}

/// The directory of the running program.
pub fn own_directory() -> Option<PathBuf> {
    Some(own_program().ok()?.parent()?.to_owned())
}

/// The `PATH` for a connector: this process's, and last the directory of the running program. The
/// runner starts `seikika` by name, and whoever started this one may have named it by its path.
pub fn connector_path() -> Option<OsString> {
    with_directory(std::env::var_os("PATH"), own_directory())
}

fn with_directory(path: Option<OsString>, own: Option<PathBuf>) -> Option<OsString> {
    let Some(own) = own else { return path };
    let mut dirs: Vec<_> = path.iter().flat_map(std::env::split_paths).collect();
    if !dirs.contains(&own) {
        dirs.push(own);
    }
    // A directory whose name holds the separator cannot be in a `PATH`.
    std::env::join_paths(dirs).ok().or(path)
}

/// The absolute path of `file` beside the running program or on `PATH`.
pub fn on_this_machine(file: &str) -> Option<PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    in_dirs(file, beside, std::env::var_os("PATH").as_deref())
}

/// The first `file` in `beside` or the directories of `path`. Without a `path` there are none: an
/// empty one would mean the working directory.
fn in_dirs(file: &str, beside: Option<PathBuf>, path: Option<&OsStr>) -> Option<PathBuf> {
    beside
        .into_iter()
        .chain(path.into_iter().flat_map(std::env::split_paths))
        .map(|dir| dir.join(file))
        .find(|candidate| candidate.is_file())
        .map(|found| std::path::absolute(&found).unwrap_or(found))
}

impl Spec {
    /// The archive's file name for `target`.
    pub fn asset(&self, target: &str) -> String {
        let ext = if target.contains("windows") {
            "zip"
        } else {
            "tar.xz"
        };
        format!("{}-{target}.{ext}", self.app)
    }

    /// The asset's URL under `base` (`https://github.com`, or `SEIKIKA_RELEASES_URL`).
    pub fn url(&self, base: &str, target: &str) -> String {
        format!(
            "{}/{}/{}/releases/download/v{}/{}",
            base.trim_end_matches('/'),
            self.owner,
            self.repo,
            self.version,
            self.asset(target)
        )
    }

    /// Where the unpacked binary lives in the cache.
    pub fn installed(&self) -> PathBuf {
        cache_dir()
            .join("connectors")
            .join(&self.owner)
            .join(&self.repo)
            .join(&self.version)
            .join(target())
            .join(format!("{}{}", self.app, std::env::consts::EXE_SUFFIX))
    }
}

pub use crate::package::cache_dir;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installing_a_new_connector_version_keeps_the_previous_version_addressable() {
        let first = parse("github:team/checks/producer@v1.0.0").unwrap();
        let next = parse("github:team/checks/producer@v2.0.0").unwrap();
        assert_ne!(first.installed(), next.installed());
        let expected = PathBuf::from("connectors/team/checks/1.0.0")
            .join(target())
            .join(format!("producer{}", std::env::consts::EXE_SUFFIX));
        assert!(first.installed().ends_with(expected));
    }

    #[test]
    fn first_party_programs_come_from_the_release_of_this_build() {
        let spec = first_party("seikika-connector-git-files");
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            spec.url("https://github.com", "aarch64-apple-darwin"),
            format!(
                "https://github.com/seikika/seikika/releases/download/v{version}/seikika-connector-git-files-aarch64-apple-darwin.tar.xz"
            )
        );
    }

    #[test]
    fn the_server_image_carries_the_same_openfga() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../image/Dockerfile");
        let image = std::fs::read_to_string(file).unwrap();
        assert!(image.contains(&format!("OPENFGA_VERSION={OPENFGA_VERSION}\n")));
        for target in ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"] {
            let (url, sha256) = openfga_archive("https://github.com/", target).unwrap();
            assert!(url.starts_with("https://github.com/openfga/openfga/releases/download/v"));
            assert!(image.contains(sha256), "{target}: {sha256}");
        }
        assert_eq!(openfga_archive("https://github.com", "unsupported"), None);
        assert!(openfga_installed().starts_with(cache_dir().join("tools/openfga")));
    }

    #[test]
    fn a_replaced_program_is_started_from_its_path() {
        let dir = tempfile::tempdir().unwrap();
        let [program, marked] = ["seikika", "seikika (deleted)"].map(|name| dir.path().join(name));
        assert_eq!(present(program.clone()), program);
        assert_eq!(present(marked.clone()), program);
        // A file may have that name.
        std::fs::write(&marked, "").unwrap();
        assert_eq!(present(marked.clone()), marked);
        // Another build may replace this program while it runs.
        let own = std::env::current_exe().unwrap();
        assert_eq!(own_program().unwrap(), present(own));
    }

    #[test]
    fn a_connector_finds_this_program_after_those_on_the_path() {
        let own = Some(PathBuf::from("/opt/seikika"));
        let path = |dirs: &str| Some(OsString::from(dirs));
        assert_eq!(
            with_directory(path("/bin:/usr/bin"), own.clone()),
            path("/bin:/usr/bin:/opt/seikika")
        );
        assert_eq!(
            with_directory(path("/opt/seikika:/bin"), own.clone()),
            path("/opt/seikika:/bin")
        );
        assert_eq!(with_directory(None, own), path("/opt/seikika"));
        assert_eq!(with_directory(path("/bin"), None), path("/bin"));
        let odd = Some(PathBuf::from("/opt/a:b"));
        assert_eq!(with_directory(path("/bin"), odd), path("/bin"));
        let given = connector_path().unwrap();
        assert!(std::env::split_paths(&given).any(|dir| Some(dir) == own_directory()));
    }

    #[test]
    fn a_program_beside_this_one_is_found_by_its_absolute_path() {
        let own = std::env::current_exe().unwrap();
        let name = own.file_name().unwrap().to_str().unwrap();
        assert_eq!(on_this_machine(name), Some(own.clone()));
        assert_eq!(on_this_machine("no-such-program-of-seikika"), None);
        // Tests run in the package's directory, which holds this file.
        assert_eq!(in_dirs("Cargo.toml", None, None), None);
        let here = std::path::absolute("Cargo.toml").unwrap();
        let path = here.parent().unwrap().as_os_str();
        assert_eq!(in_dirs("Cargo.toml", None, Some(path)), Some(here.clone()));
    }

    #[test]
    fn specs_and_assets() {
        let s = parse("github:acme/seikika-connectors/jira@v1.2.0").unwrap();
        assert_eq!((s.app.as_str(), s.version.as_str()), ("jira", "1.2.0"));
        assert_eq!(
            s.url("https://github.com", "x86_64-unknown-linux-gnu"),
            "https://github.com/acme/seikika-connectors/releases/download/v1.2.0/jira-x86_64-unknown-linux-gnu.tar.xz"
        );
        assert_eq!(
            s.asset("x86_64-pc-windows-msvc"),
            "jira-x86_64-pc-windows-msvc.zip"
        );
        assert_eq!(parse("github:acme/jira@1.0").unwrap().app, "jira");
        for bad in [
            "builtin:github",
            "github:acme@1",
            "github:a/b/c/d@1",
            "github:a/b",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
