//! Which files an in-image connector may use. It runs as the server's user, so the file system
//! alone keeps nothing from it: not the runs and reports in the state directory, not another
//! connector's temporary files, and not the settings that the server's own `git` obeys.

use serde_json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Whether a shared server keeps its files from connectors (`SEIKIKA_CONNECTOR_FILES`). In `dev`
/// mode, where a caller says who they are and connectors work in the operator's own checkouts,
/// they keep every file unless `protected` is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileAccess {
    /// `protected` for a shared server, `open` in `dev` mode.
    #[default]
    ByMode,
    Protected,
    Open,
}

impl FileAccess {
    pub const VAR: &str = "SEIKIKA_CONNECTOR_FILES";

    /// A value of the variable; empty is by mode.
    pub fn parse(v: &str) -> Result<Self, String> {
        match v.trim() {
            "" => Ok(Self::ByMode),
            "protected" => Ok(Self::Protected),
            "open" => Ok(Self::Open),
            other => Err(format!(
                "{}={other}: expected `protected` or `open`",
                Self::VAR
            )),
        }
    }

    /// The setting from the environment, or why its value is not one.
    pub fn from_env() -> Result<Self, String> {
        std::env::var(Self::VAR).map_or(Ok(Self::default()), |v| Self::parse(&v))
    }

    pub(crate) fn protects(self, auth_mode: &str) -> bool {
        match self {
            Self::ByMode => auth_mode != "dev",
            Self::Protected => true,
            Self::Open => false,
        }
    }
}

/// Looks up a variable of the server's environment.
type Env<'a> = dyn Fn(&str) -> Option<OsString> + 'a;

/// What one connector may do, and its own directory. Dropping it removes the directory.
/// Making it looks through directories, which a slow disk can hold up.
pub(crate) struct Files {
    /// What it may read: everything that is not hidden from it.
    readable: Vec<PathBuf>,
    /// What it may write: also not what decides what the server runs or serves.
    writable: Vec<PathBuf>,
    /// Its own, although a hidden directory holds them.
    own: Vec<PathBuf>,
    home: Option<tempfile::TempDir>,
}

impl Files {
    /// The rules for the connector `name` with `config`, for a server of the portal in `root`.
    /// `None` when it keeps every file.
    pub(crate) fn of(
        setting: FileAccess,
        auth_mode: &str,
        root: Option<&Path>,
        name: &str,
        config: &Value,
    ) -> Result<Option<Files>, String> {
        if !setting.protects(auth_mode) {
            return Ok(None);
        }
        let state = seikika_model::federation::state_dir();
        Files::keeping(&state, root, name, config, &|var| std::env::var_os(var)).map(Some)
    }

    fn keeping(
        state: &Path,
        root: Option<&Path>,
        name: &str,
        config: &Value,
        env: &Env<'_>,
    ) -> Result<Files, String> {
        let homes = state.join("connectors");
        let made = crate::actions::private_directory(&homes);
        let state = resolved(state);
        // A server that cannot write its state directory may still have one for temporary files.
        let homes = made.map_or_else(|_| std::env::temp_dir(), |()| state.join("connectors"));
        let home = tempfile::Builder::new()
            .prefix(&format!("{}-", file_name(name)))
            .tempdir_in(homes)
            .ok();
        let mut own: Vec<PathBuf> = home.iter().map(|d| resolved(d.path())).collect();
        // What the operator's manifest places there for it: the clones of child portals, say.
        let mut named = Vec::new();
        named_in(config, &state, &mut named);
        // The server keeps its children's clones under these, and runs its own git there; a
        // connector that took a path in them could place a file the server's own git would read.
        // Only the federation connector keeps its clones directory, a direct child of
        // `state/federation`; the server's run-clones are its own. Refuse before any directory is
        // made, so a refused connector leaves nothing behind.
        let federation = resolved(&state.join("federation"));
        let run_clones = resolved(&state.join("run-clones"));
        for path in &named {
            let in_federation = path.starts_with(&federation);
            if (in_federation || path.starts_with(&run_clones))
                && !(in_federation
                    && name == seikika_model::federation::CONNECTOR
                    && path.parent() == Some(federation.as_path()))
            {
                return Err(format!(
                    "connector {name} cannot use {}: only the federation connector keeps its clones directory there",
                    path.display()
                ));
            }
        }
        for path in named {
            // It could not make the directory itself, and a rule needs one that exists.
            if !path.exists() {
                let _ = crate::actions::private_directory(&path);
            }
            own.push(path);
        }
        let root = root.map(resolved);
        if let Some(root) = &root {
            // Or a directory in the portal, such as the journal of the actions it sent.
            let mut named = Vec::new();
            named_in(config, root, &mut named);
            own.extend(named.into_iter().filter(|p| p.is_dir()));
        }
        let mut hidden = vec![state];
        hidden.extend(credentials_of_the_server(env));
        let mut fixed = settings_of_programs(env);
        fixed.extend(root);
        // On the connector's `PATH` too.
        fixed.extend(seikika_model::artifacts::own_directory());
        fixed.push(seikika_model::package::cache_dir());
        let (mut readable, mut writable) = (Vec::new(), Vec::new());
        if crate::confine::files_available() {
            let root = Path::new("/");
            all_but(root, &hidden, &mut readable);
            hidden.extend(fixed.iter().map(|p| resolved(p)));
            all_but(root, &hidden, &mut writable);
        }
        Ok(Files {
            readable,
            writable,
            own,
            home,
        })
    }

    /// Where its temporary files go.
    pub(crate) fn temporary(&self) -> Option<&Path> {
        self.home.as_ref().map(tempfile::TempDir::path)
    }
}

fn file_name(name: &str) -> String {
    let safe = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    name.chars().map(safe).collect()
}

/// What the server itself uses to get secrets. No connector is told about these files.
fn credentials_of_the_server(env: &Env<'_>) -> impl Iterator<Item = PathBuf> {
    const NAMED: [&str; 4] = [
        "SEIKIKA_SECRETS_CONFIG",
        "GOOGLE_APPLICATION_CREDENTIALS",
        "AWS_WEB_IDENTITY_TOKEN_FILE",
        "AZURE_FEDERATED_TOKEN_FILE",
    ];
    let named = NAMED.iter().filter_map(|name| env(name));
    let mounted = "/run/secrets/kubernetes.io".into();
    named
        .chain([mounted])
        .filter(|p| !p.is_empty())
        .map(|p| resolved(Path::new(&p)))
}

/// The settings and programs of the server's user that its own `git` and `ssh` use.
fn settings_of_programs(env: &Env<'_>) -> Vec<PathBuf> {
    let var = |name: &str| env(name).filter(|v| !v.is_empty());
    let mut paths: Vec<PathBuf> = var("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .filter(|p| p.is_absolute())
        .collect();
    paths.extend(var("SEIKIKA_CONNECTORS_DIR").map(PathBuf::from));
    if let Some(home) = var("HOME").map(PathBuf::from) {
        paths.extend([".gitconfig", ".config/git", ".ssh"].map(|p| home.join(p)));
    }
    paths.extend(var("XDG_CONFIG_HOME").map(|p| PathBuf::from(p).join("git")));
    paths
}

/// Every absolute path in `config` that is in `dir`.
fn named_in(config: &Value, dir: &Path, out: &mut Vec<PathBuf>) {
    match config {
        Value::String(s) if Path::new(s).is_absolute() => {
            let path = resolved(Path::new(s));
            if path != dir && path.starts_with(dir) {
                out.push(path);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| named_in(v, dir, out)),
        Value::Object(fields) => fields.values().for_each(|v| named_in(v, dir, out)),
        _ => {}
    }
}

/// `path` without links, as far as it exists.
fn resolved(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => resolved(parent).join(name),
        _ => path.to_owned(),
    }
}

/// The highest paths that together hold everything except what is in `avoid`.
fn all_but(top: &Path, avoid: &[PathBuf], out: &mut Vec<PathBuf>) {
    if avoid.iter().any(|a| top.starts_with(a)) {
        return;
    }
    if !avoid.iter().any(|a| a.starts_with(top)) {
        out.push(top.to_owned());
        return;
    }
    for entry in std::fs::read_dir(top).into_iter().flatten().flatten() {
        // A link leads to a place that has its own rule, which may be a hidden one.
        if entry.file_type().is_ok_and(|t| !t.is_symlink()) {
            all_but(&entry.path(), avoid, out);
        }
    }
}

#[cfg(target_os = "linux")]
mod rules {
    use super::Files;
    use landlock::{
        ABI, AccessFs, BitFlags, CompatLevel, Compatible as _, Ruleset, RulesetAttr as _,
        RulesetCreated, RulesetCreatedAttr as _, RulesetError, path_beneath_rules,
    };

    /// The rights that a rule can give back in full. Before Linux 6.2 no file could move between
    /// directories, or be cut, under any rule.
    const NEEDED: ABI = ABI::V3;

    fn read() -> BitFlags<AccessFs> {
        AccessFs::ReadFile | AccessFs::ReadDir
    }

    fn write() -> BitFlags<AccessFs> {
        AccessFs::from_write(NEEDED)
    }

    /// Whether this kernel has every right in [`NEEDED`].
    pub(in crate::confine) fn available() -> bool {
        Ruleset::default()
            .set_compatibility(CompatLevel::HardRequirement)
            .handle_access(read() | write())
            .and_then(|r| r.create())
            .is_ok()
    }

    pub(in crate::confine) fn handle(ruleset: Ruleset) -> Result<Ruleset, RulesetError> {
        ruleset.handle_access(read() | write())
    }

    pub(in crate::confine) fn give(
        ruleset: RulesetCreated,
        files: &Files,
    ) -> Result<RulesetCreated, RulesetError> {
        ruleset
            // Names say little, and without this nobody could list a directory above a hidden one.
            .add_rules(path_beneath_rules(["/"], AccessFs::ReadDir))?
            .add_rules(path_beneath_rules(&files.readable, read()))?
            .add_rules(path_beneath_rules(&files.writable, write()))?
            .add_rules(path_beneath_rules(&files.own, read() | write()))
    }
}

#[cfg(target_os = "linux")]
pub(super) use rules::{available, give, handle};

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Whether this kernel applies the rules. A run that requires them fails without them.
    #[cfg(target_os = "linux")]
    fn available_here() -> bool {
        let available = crate::confine::files_available();
        assert!(
            available || std::env::var_os("SEIKIKA_REQUIRE_LANDLOCK").is_none(),
            "SEIKIKA_REQUIRE_LANDLOCK is set, but this kernel cannot keep files from a connector"
        );
        if !available {
            eprintln!("skipped: this kernel cannot keep files from a connector");
        }
        available
    }

    /// A program that tries to read what a server keeps in its state directory, for the server
    /// to start as it starts any other.
    #[cfg(target_os = "linux")]
    pub(crate) struct Probe {
        pub program: PathBuf,
        _files: (Files, tempfile::NamedTempFile, tempfile::TempDir),
    }

    #[cfg(target_os = "linux")]
    impl Probe {
        pub fn new() -> Probe {
            let state = seikika_model::federation::state_dir();
            let other = Files::keeping(&state, None, "other", &Value::Null, &|_| None)
                .expect("a connector that names no directory keeps its files");
            let token = other.temporary().unwrap().join("token");
            std::fs::write(&token, "secret").unwrap();
            let run = tempfile::NamedTempFile::new_in(&state).unwrap();
            let dir = tempfile::tempdir().unwrap();
            let program = dir.path().join("probe");
            let script = format!(
                "#!/bin/sh
                 {{ cat '{}' && echo run; cat '{}' && echo ' of another'
                    f=$(mktemp) && rm \"$f\" && echo own; }} >\"$0.out\" 2>/dev/null\n",
                run.path().display(),
                token.display()
            );
            // Another process writes it: one that this process has open for writing while a
            // second test starts a program cannot be started itself.
            let written = std::process::Command::new("sh")
                .args(["-c", r#"printf %s "$1" >"$0" && chmod 700 "$0""#])
                .args([program.as_os_str(), script.as_ref()])
                .status();
            assert!(written.unwrap().success());
            Probe {
                program,
                _files: (other, run, dir),
            }
        }

        /// The settings of a shared server and of one that keeps nothing from its connectors, each
        /// with what the program can do there.
        pub fn servers() -> Vec<(crate::Config, &'static str)> {
            let server = |connector_files| crate::Config {
                auth_mode: "token".into(),
                connector_files,
                ..Default::default()
            };
            let mut servers = vec![(server(FileAccess::Open), "run\nsecret of another\nown\n")];
            if available_here() {
                servers.push((server(FileAccess::ByMode), "own\n"));
            }
            servers
        }

        pub fn could(&self) -> String {
            std::fs::read_to_string(self.program.with_extension("out")).unwrap()
        }
    }

    #[test]
    fn a_shared_server_protects_its_files_and_dev_mode_does_not() {
        let by_mode = FileAccess::parse("").unwrap();
        assert!(by_mode.protects("token") && !by_mode.protects("dev"));
        assert!(FileAccess::parse("protected").unwrap().protects("dev"));
        assert!(!FileAccess::parse(" open ").unwrap().protects("token"));
        assert!(FileAccess::parse("yes").unwrap_err().contains("`open`"));
    }

    #[test]
    fn everything_but_the_avoided_paths_is_named_once() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap();
        for path in ["a/x", "a/secret/deep", "b"] {
            std::fs::create_dir_all(top.join(path)).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(top.join("a/secret"), top.join("link")).unwrap();
        let mut out = Vec::new();
        all_but(&top, &[top.join("a/secret"), top.join("gone")], &mut out);
        out.sort();
        assert_eq!(out, [top.join("a/x"), top.join("b")]);
    }

    #[test]
    fn a_directory_that_the_manifest_places_in_the_state_is_the_connectors_own() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().canonicalize().unwrap();
        let clones = state.join("federation/org");
        let config = serde_json::json!({"root": clones, "dirs": [state, "/etc", "federation"]});
        let mut own = Vec::new();
        named_in(&config, &state, &mut own);
        assert_eq!(own, [clones]);
    }

    #[test]
    fn only_the_federation_connector_keeps_a_clones_directory_in_the_territory() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().canonicalize().unwrap();
        let env = |_: &str| None::<OsString>;
        let fed = seikika_model::federation::CONNECTOR;
        let keeping = |name: &str, root: PathBuf| {
            Files::keeping(
                &state,
                None,
                name,
                &serde_json::json!({ "root": root }),
                &env,
            )
        };
        // The federation connector keeps its own clones directory (a direct child of federation).
        let clones = state.join("federation/org-abc");
        assert!(keeping(fed, clones.clone()).is_ok());
        // Any other connector that names a path in the territory is refused, before it is created.
        let taken = state.join("federation/org-xyz");
        let Err(err) = keeping("github", taken.clone()) else {
            panic!("a non-federation connector must not keep a clones directory");
        };
        assert!(err.contains("federation") && !taken.exists(), "{err}");
        // Not even the federation connector may reach deeper than its own clones directory,
        // another portal's clones, or the server's run-clones.
        assert!(keeping(fed, clones.join("deep/child")).is_err());
        assert!(keeping(fed, state.join("run-clones/x")).is_err());
    }

    /// What `script` could do, confined or not, one word for each thing.
    #[cfg(target_os = "linux")]
    async fn attempt(files: Option<&Files>, dir: &Path, script: &str) -> String {
        let out = dir.join("open/out");
        let mut cmd = tokio::process::Command::new("sh");
        cmd.args(["-c", script])
            .current_dir(dir)
            .stdout(std::fs::File::create(&out).unwrap())
            .stderr(std::process::Stdio::null());
        let (mut child, _) =
            crate::confine::spawn(&mut cmd, crate::confine::Confinement::BestEffort, files)
                .unwrap();
        child.wait().await.unwrap();
        std::fs::read_to_string(out).unwrap()
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_connector_keeps_its_own_files_and_not_the_servers() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().canonicalize().unwrap();
        for path in [
            "state/runs",
            "portal/journal",
            "open",
            "keys",
            "bin",
            "home",
        ] {
            std::fs::create_dir_all(dir.join(path)).unwrap();
        }
        std::fs::write(dir.join("state/runs/r1"), "run").unwrap();
        std::fs::write(dir.join("portal/seikika.yaml"), "name: x").unwrap();
        std::fs::write(dir.join("keys/google.json"), "key").unwrap();
        std::fs::write(dir.join("bin/git"), "program").unwrap();
        std::fs::write(dir.join("home/.gitconfig"), "[user]").unwrap();
        let env = |name: &str| {
            let path = match name {
                "GOOGLE_APPLICATION_CREDENTIALS" => "keys/google.json",
                "PATH" => "bin",
                "HOME" => "home",
                _ => return None,
            };
            Some(dir.join(path).into_os_string())
        };
        let config = serde_json::json!({
            "root": dir.join("state/clones/org"),
            "journalDir": dir.join("portal/journal"),
            "file": dir.join("portal/seikika.yaml"),
        });
        let (state, portal) = (dir.join("state"), dir.join("portal"));
        let mine =
            Files::keeping(&state, Some(&portal), "a/b", &config, &env).expect("keeps files");
        let other =
            Files::keeping(&state, Some(&portal), "other", &config, &env).expect("keeps files");
        std::fs::write(other.temporary().unwrap().join("token"), "secret").unwrap();
        let script = format!(
            "try() {{ if sh -c \"$2\" >/dev/null; then echo \"$1\"; fi; }}
             try read-run 'cat state/runs/r1'
             try write-run 'echo x > state/runs/r2'
             try remove-run 'rm state/runs/r1'
             try read-other 'cat {}/token'
             try read-key 'cat keys/google.json'
             try change-program 'echo x >> bin/git'
             try add-program 'echo x > bin/ssh'
             try change-settings 'echo x >> home/.gitconfig'
             try add-settings 'mkdir home/.ssh'
             try read-settings 'cat home/.gitconfig bin/git'
             try write-portal 'echo x >> portal/seikika.yaml'
             try add-beside 'echo x > settings'
             try read-portal 'cat portal/seikika.yaml'
             try own-temporary 'echo x > $TMPDIR/a && mv $TMPDIR/a $TMPDIR/b && cat $TMPDIR/b'
             try own-clone 'mkdir -p state/clones/org/c && echo x > state/clones/org/c/f'
             try own-journal 'echo x > portal/journal/j'
             try elsewhere 'echo x > open/f && cat open/f'
             try move-state 'mv state open/state'",
            other.temporary().unwrap().display()
        );
        let allowed =
            "read-settings\nread-portal\nown-temporary\nown-clone\nown-journal\nelsewhere\n";
        if available_here() {
            assert_eq!(attempt(Some(&mine), &dir, &script).await, allowed);
        }
        // Without the rules every one of them works, so the script tests what it says.
        let script = script.replace("$TMPDIR", mine.temporary().unwrap().to_str().unwrap());
        let free = attempt(None, &dir, &script).await;
        assert_eq!(free.lines().count(), 18, "{free}");
    }

    /// Part 1 keeps the federation connector's clones directory for it: while confined it can still
    /// clone a child and bring it to its branch there. (Run under enforced Landlock with
    /// `setpriv --reuid 65534 --regid 65534 --clear-groups` and `SEIKIKA_REQUIRE_LANDLOCK=1`.)
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_federation_connector_clones_and_refreshes_a_child_while_confined() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().canonicalize().unwrap();
        let child = dir.join("child");
        std::fs::create_dir_all(&child).unwrap();
        // `attempt` writes the confined command's output here.
        std::fs::create_dir_all(dir.join("open")).unwrap();
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git")
                    .arg("-C")
                    .arg(&child)
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-q", "-b", "main"]);
        git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.test",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "one",
        ]);
        std::fs::create_dir_all(dir.join("home")).unwrap();
        std::fs::write(
            dir.join("home/.gitconfig"),
            "[user]\n\tname = s\n\temail = s@e\n",
        )
        .unwrap();
        let env = |name: &str| match name {
            "HOME" => Some(dir.join("home").into_os_string()),
            "PATH" => std::env::var_os("PATH"),
            _ => None,
        };
        // The federation connector's clones directory, which Part 1 keeps for it.
        let clones = dir.join("state/federation/org-1");
        let config = serde_json::json!({ "root": clones });
        let state = dir.join("state");
        let files = Files::keeping(
            &state,
            None,
            seikika_model::federation::CONNECTOR,
            &config,
            &env,
        )
        .expect("the federation connector keeps its clones directory");
        let script = format!(
            "try() {{ if sh -c \"$2\" >/dev/null 2>&1; then echo \"$1\"; fi; }}
             try clone 'git clone -q --no-checkout {child} {clones}/c'
             try fetch 'git -C {clones}/c fetch -q origin main'",
            child = child.display(),
            clones = clones.display(),
        );
        if available_here() {
            assert_eq!(attempt(Some(&files), &dir, &script).await, "clone\nfetch\n");
        }
    }
}
