//! Executors (docs/design/action-runs.md §5, docs/design/federated-actions.md §5): what does the
//! work once a run is confirmed. Every type answers the same questions — what would you change
//! (preview), do it (run), and, for a run that waits on the world, has it happened yet (recheck)
//! — so the lifecycle around them is one piece of code. Each type is one [`Executor`] in its own
//! module, and [`parse_in`] is the one table of them, held equal to the manifest schema's
//! `executor.type` (`seikika_model::executors`).
//!
//! | `type` | Preview | Run |
//! |---|---|---|
//! | `command` | the same command with `SEIKIKA_PHASE=preview`, when `preview: true` | the command; its last JSON line is the outputs |
//! | `connector` | the connector's own `preview` command, when it declares one ([`connector`]) | a `run` command on the connector protocol, through the host's [`crate::line`]; a run that names a tracked record is `dispatched` until that record ends |
//! | `webhook` | the Seikika layer only | the connector protocol's `run` command, POSTed; delivered is not done, so the postcondition decides |
//! | `change` | the command in a throwaway git worktree; the effects are the files it changed, with their diffs | the same, committed and pushed to a new branch: the run is `proposed` until its commit is on the base. With `land: push`, pushed to the base once approved (never forced) and done when the base is seen to have it |
//! | `github-workflow` | the Seikika layer only | `workflow_dispatch`, then the run is tracked by its `run-name` ([`crate::ci`]) |
//! | `gitlab-pipeline` | the Seikika layer only | a pipeline with the inputs, tracked by its id ([`crate::ci`]) |
//! | `seikika` | the child portal's own preview | the child portal's own run (federated dispatch) |
//!
//! A command gets the run's context as JSON on stdin and in the environment: `SEIKIKA_PHASE`,
//! `SEIKIKA_ACTION`, `SEIKIKA_RUN_ID`, `SEIKIKA_ENTITY`, `SEIKIKA_ACTOR`, `SEIKIKA_INPUTS` (JSON)
//! and one `SEIKIKA_INPUT_<NAME>` per input (strings as themselves, other values as JSON).
//!
//! Every process an executor starts gets a cleared environment: the [`BASE_ENV`] set plus the
//! names the action lists in `secrets` (a child portal: the parent's `runners.local.env`). A
//! server's own credentials reach an action only when its manifest names them.

pub mod change;
pub mod command;
pub mod connector;
pub mod federated;
pub mod webhook;

pub use change::{landed, merged, unchanged};
pub use federated::{portal_repo_dir, verify_child};

use crate::run::Run;
use seikika_model::ci::Hosts;
use serde_json::{Map, Value, json};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

/// What an executor is told about a run.
#[derive(Debug, Clone)]
pub struct Context {
    pub run_id: Option<String>,
    /// The portal the run was requested through; a child portal sees `--parent-run <portal>/<id>`.
    pub portal: String,
    pub action: String,
    pub action_version: String,
    pub entity: Value,
    pub inputs: Map<String, Value>,
    /// `user:<id>` or the portal's service identity.
    pub actor: String,
    /// Who approved the run, once it is approved.
    pub approved_by: Vec<String>,
    pub related: Map<String, Value>,
    /// The parent's signed approval grant (`crate::grant`), passed to a child portal on dispatch.
    pub grant: Option<String>,
    /// Where commands run: the portal's repository root, where its connectors' `root: .` points.
    pub cwd: PathBuf,
    /// For `run`: the `plan` the executor's preview returned, bound to the confirmation.
    pub plan: Option<Value>,
    /// The action is annotated idempotent, so a lost session may deliver its run again.
    pub idempotent: bool,
}

/// The executor layer of a preview.
#[derive(Debug, Clone, Default)]
pub struct Preview {
    pub effects: Vec<Value>,
    pub warnings: Vec<String>,
    pub blockers: Vec<String>,
    /// Whether the executor itself previewed (false: the Seikika layer only).
    pub executed: bool,
    /// For a federated action: the child portal's preview, as it returned it.
    pub child: Option<Value>,
    /// What the executor wants back with the run (a connector's `plan`). The confirm token
    /// covers it.
    pub plan: Option<Value>,
    /// The connector that lists the effects could not be asked, so `effects` leaves them out.
    pub unreached: bool,
}

pub use crate::machine::Outcome;

impl Outcome {
    pub(crate) fn failed(error: impl Into<String>) -> Self {
        Self {
            status: "failed".into(),
            outputs: json!({}),
            error: Some(error.into()),
            progress: vec![],
            child: None,
        }
    }
}

/// What every executor type does. A run that waits on the world (a `proposed` change, a
/// `dispatched` pipeline, a child's run) is looked at again by [`Executor::recheck`], from a
/// fresh process if need be: everything it needs is in the run record.
pub trait Executor: std::fmt::Debug + Send + Sync + Any {
    /// The `type` a run records.
    fn kind(&self) -> &'static str;

    /// What the run would change. A command or change executor is the action author's
    /// code and runs here, in a cleared environment; it is asked not to change anything
    /// (`SEIKIKA_PHASE=preview`, a throwaway worktree), which only the author's code can honour.
    fn preview(&self, ctx: &Context) -> Result<Preview, String>;

    /// Run. `confirmed` are the effects the requester confirmed.
    fn run(&self, ctx: &Context, confirmed: &[Value]) -> Outcome;

    /// One look at a run this executor left waiting, before its postcondition. `expects`: the
    /// action declares one.
    fn recheck(&self, _run: &mut Run, _expects: bool, _cwd: &Path) -> Rechecked {
        Rechecked::Verify
    }

    /// Whether review of what the run proposes is its approval.
    fn reviewed(&self) -> bool {
        false
    }

    /// Ask the executor to stop a run it carries, best effort. `None`: it carries none, so
    /// cancelling only stops Seikika; otherwise what it said, or why it could not be asked.
    fn cancel(&self, _run: &Run, _cwd: &Path) -> Option<Result<String, String>> {
        None
    }
}

/// Note something on a run's timeline without changing its state.
pub(crate) fn note(run: &mut Run, text: impl Into<String>) {
    run.progress.push(
        json!({"at": seikika_connect::hub::rfc3339(crate::run::now_secs()),
        "note": text.into()}),
    );
}

/// A run still waiting on its executor past the deadline is `timed_out`; `seen` is what the last
/// look found. Returns whether it was.
pub(crate) fn timed_out(run: &mut Run, seen: String, error: String) -> bool {
    let now = crate::run::now_secs();
    run.external_expired(&seikika_connect::hub::rfc3339(now), now, seen, error)
}

impl dyn Executor {
    /// This executor as its own type, if it is one.
    pub fn downcast<T: Executor>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref()
    }
}

/// Where [`Executor::recheck`] left a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rechecked {
    /// The look is over: the run changed state, or there is nothing more to see yet.
    Done,
    /// The executor's part is done: check the postcondition.
    Verify,
}

type Parse = fn(&Value, &Hosts) -> Result<Arc<dyn Executor>, String>;

/// Every `type` a manifest may name, with its parser.
const PARSERS: &[(&str, Parse)] = &[
    ("command", command::parse),
    ("connector", connector::parse),
    ("change", change::parse),
    ("github-workflow", crate::ci::github::parse),
    ("gitlab-pipeline", crate::ci::gitlab::parse),
    ("webhook", webhook::parse),
];

/// Parse an action's `executor:` value, with no forges but the known hosts and no CI hosts.
pub fn parse(v: &Value) -> Result<Arc<dyn Executor>, String> {
    parse_in(v, &Hosts::default())
}

/// Parse an action's `executor:` value in a portal that declares `forges:` and `ci:`.
pub fn parse_in(v: &Value, hosts: &Hosts) -> Result<Arc<dyn Executor>, String> {
    let ty = v.get("type").and_then(Value::as_str).unwrap_or("command");
    let Some((_, parse)) = PARSERS.iter().find(|(name, _)| *name == ty) else {
        return Err(format!(
            "unknown executor type {ty} ({})",
            seikika_model::executors::names()
        ));
    };
    parse(v, hosts)
}

/// Variables every executor process keeps: where it runs, who it runs as, locale, proxies, git's
/// identity and SSH agent, and Seikika's own directories. Nothing here is a credential.
pub const BASE_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LANGUAGE",
    "TERM",
    "TZ",
    "TMPDIR",
    "SSH_AUTH_SOCK",
    "GIT_SSH_COMMAND",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "all_proxy",
    "SEIKIKA_STATE_DIR",
    "SEIKIKA_CACHE_DIR",
    "SEIKIKA_CONNECTORS_DIR",
];
const BASE_PREFIXES: &[&str] = &[
    "LC_",
    "XDG_",
    "GIT_CONFIG_",
    "GIT_AUTHOR_",
    "GIT_COMMITTER_",
];

/// Clear `cmd`'s environment down to [`BASE_ENV`] and `extra`.
pub fn clean_env(cmd: &mut Command, extra: &[String]) {
    cmd.env_clear();
    for (k, v) in std::env::vars_os() {
        let Some(name) = k.to_str() else { continue };
        if BASE_ENV.contains(&name)
            || BASE_PREFIXES.iter().any(|p| name.starts_with(p))
            || extra.iter().any(|e| e == name)
        {
            cmd.env(&k, v);
        }
    }
}

pub(crate) fn names(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// `run: [argv…]` or `run: "shell line"` (run by `sh -c`).
pub(crate) fn argv(v: Option<&Value>, what: &str) -> Result<Vec<String>, String> {
    match v {
        Some(Value::String(s)) => Ok(vec!["sh".into(), "-c".into(), s.clone()]),
        Some(Value::Array(a)) if !a.is_empty() => a
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("{what} must be strings"))
            })
            .collect(),
        _ => Err(format!(
            "{what} is required: a command line or a list of arguments"
        )),
    }
}

pub(crate) struct Spawned {
    pub(crate) ok: bool,
    pub(crate) code: Option<i32>,
    pub(crate) stdout: String,
    stderr: String,
}

impl Spawned {
    pub(crate) fn failure(&self) -> String {
        match self.code {
            Some(code) => format!("command exited with status {code}"),
            None => "command terminated by signal".into(),
        }
    }
}

fn context_json(ctx: &Context, phase: &str) -> Value {
    json!({"phase": phase, "run_id": ctx.run_id, "action": ctx.action, "action_version": ctx.action_version,
        "entity": ctx.entity, "inputs": ctx.inputs, "identity": {"principal": ctx.actor},
        "related": ctx.related})
}

fn env_name(k: &str) -> String {
    k.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

pub(crate) fn spawn(
    argv: &[String],
    ctx: &Context,
    phase: &str,
    cwd: &Path,
    env: &[String],
) -> Result<Spawned, String> {
    let mut cmd = Command::new(&argv[0]);
    clean_env(&mut cmd, env);
    cmd.args(&argv[1..])
        .current_dir(cwd)
        .env("SEIKIKA_PHASE", phase)
        .env("SEIKIKA_ACTION", &ctx.action)
        .env("SEIKIKA_RUN_ID", ctx.run_id.as_deref().unwrap_or(""))
        .env(
            "SEIKIKA_ENTITY",
            ctx.entity.get("id").and_then(Value::as_str).unwrap_or(""),
        )
        .env("SEIKIKA_ACTOR", &ctx.actor)
        .env(
            "SEIKIKA_INPUTS",
            Value::Object(ctx.inputs.clone()).to_string(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &ctx.inputs {
        let s = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        cmd.env(format!("SEIKIKA_INPUT_{}", env_name(k)), s);
    }
    let timeout = if phase == "preview" {
        connector::PREVIEW_TIMEOUT
    } else {
        connector::RUN_TIMEOUT
    };
    let input = context_json(ctx, phase).to_string();
    let out = crate::http::block(bounded_command(&COMMANDS, cmd, input, timeout, 1 << 20))??;
    if !out.ok {
        // What it said may hold a secret, so whoever runs the portal reads it, not the requester.
        let lines: Vec<&str> = out.stderr.lines().collect();
        for line in &lines[lines.len().saturating_sub(20)..] {
            eprintln!("seikika: action {} ({phase}): {line}", ctx.action);
        }
    }
    Ok(out)
}

/// The process groups of the commands that run now; `None` once they were stopped for good.
struct Commands(std::sync::Mutex<Option<std::collections::BTreeSet<u32>>>);

static COMMANDS: Commands = Commands::new();

/// A command that is running, until it is dropped.
struct Running<'a>(&'a Commands, Option<u32>);

impl Commands {
    const fn new() -> Self {
        Self(std::sync::Mutex::new(Some(
            std::collections::BTreeSet::new(),
        )))
    }

    fn groups(&self) -> std::sync::MutexGuard<'_, Option<std::collections::BTreeSet<u32>>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether something with an effect may still start.
    fn open(&self) -> Result<(), String> {
        self.groups().as_ref().map(|_| ()).ok_or_else(stopping)
    }

    /// Keep the process group of a command that has started. One that started while the commands
    /// were stopped is killed. Nothing holds the lock while a process starts, because a stalled
    /// disk can hold that up, and with it whoever stops the commands.
    fn keep(&self, group: Option<u32>) -> Result<Running<'_>, String> {
        match self.groups().as_mut() {
            Some(groups) => groups.extend(group),
            None => {
                group.into_iter().for_each(kill_group);
                return Err(stopping());
            }
        }
        Ok(Running(self, group))
    }

    fn stop(&self) {
        for group in self.groups().take().into_iter().flatten() {
            kill_group(group);
        }
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if let (Some(groups), Some(group)) = (self.0.groups().as_mut(), self.1) {
            groups.remove(&group);
        }
    }
}

fn stopping() -> String {
    "the server is stopping".into()
}

fn kill_group(group: u32) {
    #[cfg(unix)]
    if let Some(group) = rustix::process::Pid::from_raw(group as i32) {
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    }
    #[cfg(not(unix))]
    let _ = group;
}

/// Kill the action commands that still run, with what they started, and start nothing more that has
/// an effect. For a server about to exit, which leaves their effect recorded as unknown. A push or
/// a child portal's run that is under way goes on, and so does a command whose start the system still
/// holds up when the server exits.
pub fn stop_commands() {
    COMMANDS.stop();
}

/// Read both streams concurrently with stdin delivery and the deadline.
async fn bounded_command(
    commands: &Commands,
    cmd: Command,
    input: String,
    timeout: std::time::Duration,
    budget: usize,
) -> Result<Spawned, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut cmd = tokio::process::Command::from(cmd);
    cmd.kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    commands.open()?;
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start action command: {e}"))?;
    let running = commands.keep(child.id())?;
    let stop_group = || running.1.into_iter().for_each(kill_group);
    let mut stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    async fn read(
        pipe: impl tokio::io::AsyncRead + Unpin,
        budget: usize,
    ) -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        pipe.take(budget as u64 + 1).read_to_end(&mut bytes).await?;
        if bytes.len() > budget {
            return Err(std::io::Error::other(
                "action command exceeded its output limit",
            ));
        }
        Ok(bytes)
    }
    let completed = tokio::time::timeout(timeout, async {
        tokio::try_join!(
            async move {
                match stdin.write_all(input.as_bytes()).await {
                    Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
                    result => result,
                }
            },
            read(stdout, budget),
            read(stderr, budget),
            async {
                let status = child.wait().await?;
                stop_group();
                Ok(status)
            }
        )
    })
    .await;
    match completed {
        Ok(Ok(((), stdout, stderr, status))) => Ok(Spawned {
            ok: status.success(),
            code: status.code(),
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
        }),
        other => {
            stop_group();
            let _ = child.kill().await;
            Err(match other {
                Ok(Err(e)) => e.to_string(),
                _ => "action command exceeded its deadline".into(),
            })
        }
    }
}

/// A preview's stdout: a JSON list of effects, `{"effects": […]}`, one JSON effect per line, or
/// plain lines (each becomes `{"description": line}`).
pub fn effects_from(stdout: &str) -> Vec<Value> {
    match serde_json::from_str::<Value>(stdout.trim()) {
        Ok(Value::Array(a)) => return a,
        Ok(Value::Object(o)) if o.get("effects").is_some_and(Value::is_array) => {
            return o["effects"].as_array().cloned().unwrap_or_default();
        }
        _ => {}
    }
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| match serde_json::from_str::<Value>(l) {
            Ok(v @ Value::Object(_)) => v,
            _ => json!({"description": l}),
        })
        .collect()
}

/// A run's stdout: its last line that is a JSON object is the outputs.
pub fn outputs_from(stdout: &str) -> Value {
    stdout
        .lines()
        .rev()
        .find_map(|l| match serde_json::from_str::<Value>(l.trim()) {
            Ok(v @ Value::Object(_)) => Some(v),
            _ => None,
        })
        .unwrap_or_else(|| json!({}))
}

/// A server that is stopping pushes nothing more.
fn may_run(git: &[&str]) -> Result<(), String> {
    if git.first() == Some(&"push") {
        COMMANDS.open()?;
    }
    Ok(())
}

/// `git` that returns what the remote said (stderr) as well as stdout.
pub(crate) fn git_said(dir: &Path, args: &[&str]) -> Result<String, String> {
    may_run(args)?;
    let mut cmd = Command::new("git");
    clean_env(&mut cmd, &[]);
    seikika_model::git::harden(&mut cmd);
    let out = cmd
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        return Err(format!("git {}: {}", args.join(" "), said.trim()));
    }
    Ok(said)
}

pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    may_run(args)?;
    let mut cmd = Command::new("git");
    clean_env(&mut cmd, &[]);
    seikika_model::git::harden(&mut cmd);
    let out = cmd
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Whether `id` is a run id as `crate::run::new_id` makes them.
pub fn is_run_id(id: &str) -> bool {
    id.strip_prefix("run_").is_some_and(|r| {
        !r.is_empty()
            && r.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_executor_sees_only_the_base_environment_and_its_secrets() {
        let allowed =
            |n: &str| BASE_ENV.contains(&n) || BASE_PREFIXES.iter().any(|p| n.starts_with(p));
        let Some(name) = std::env::vars().map(|(k, _)| k).find(|k| !allowed(k)) else {
            return;
        };
        let seen = |extra: &[String]| {
            let mut cmd = Command::new("env");
            clean_env(&mut cmd, extra);
            let out = String::from_utf8(cmd.output().unwrap().stdout).unwrap();
            out.lines().any(|l| l.starts_with(&format!("{name}=")))
        };
        assert!(
            !seen(&[]),
            "{name} reached an executor that did not ask for it"
        );
        assert!(seen(std::slice::from_ref(&name)));
    }

    #[test]
    fn effects_take_every_shape() {
        assert_eq!(
            effects_from(r#"[{"resource":"a"}]"#),
            vec![json!({"resource": "a"})]
        );
        assert_eq!(
            effects_from(r#"{"effects":[{"resource":"b"}]}"#),
            vec![json!({"resource": "b"})]
        );
        assert_eq!(
            effects_from("tag v1.2.0\n{\"resource\":\"c\"}\n"),
            vec![
                json!({"description": "tag v1.2.0"}),
                json!({"resource": "c"})
            ]
        );
    }

    #[test]
    fn outputs_are_the_last_json_object_line() {
        assert_eq!(
            outputs_from("working\n{\"a\":1}\n{\"version\":\"1.2.0\"}\ndone\n"),
            json!({"version": "1.2.0"})
        );
        assert_eq!(outputs_from("nothing"), json!({}));
    }

    #[test]
    fn executors_parse_or_say_what_is_missing() {
        assert_eq!(
            parse(&json!({"run": "make release"})).unwrap().kind(),
            "command"
        );
        assert!(
            parse(&json!({"type": "change"}))
                .unwrap_err()
                .contains("executor.run is required")
        );
        assert!(
            parse(&json!({"type": "lambda"}))
                .unwrap_err()
                .contains("unknown executor type")
        );
    }

    #[test]
    fn inputs_become_environment_names() {
        assert_eq!(env_name("bump-part"), "BUMP_PART");
    }

    #[test]
    fn run_ids_are_only_what_new_id_makes() {
        assert!(is_run_id(&crate::run::new_id("run")));
        for bad in [
            "run_",
            "../x",
            "run_../../etc",
            "run_A1",
            "x_run_1",
            "/tmp/r.json",
        ] {
            assert!(!is_run_id(bad), "{bad}");
        }
    }

    #[test]
    fn the_parsers_are_the_types_the_schema_names() {
        let ours: Vec<&str> = PARSERS.iter().map(|(n, _)| *n).collect();
        let model: Vec<&str> = seikika_model::executors::TYPES
            .iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(ours, model);
    }
}

#[cfg(all(test, unix))]
mod process_budget_tests {
    use super::*;
    use std::time::Duration;

    fn command(program: &str, args: &[&str]) -> Command {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    #[tokio::test]
    async fn accepts_output_at_the_limit_and_refuses_excess_output() {
        let echo = || command("printf", &["test"]);
        let timeout = Duration::from_secs(3);
        assert_eq!(
            bounded_command(&COMMANDS, echo(), String::new(), timeout, 4)
                .await
                .unwrap()
                .stdout,
            "test"
        );
        assert!(
            bounded_command(&COMMANDS, echo(), String::new(), timeout, 3)
                .await
                .err()
                .unwrap()
                .contains("output limit")
        );
    }

    /// The requester learns the status only, and whoever runs the portal reads the rest in its log.
    #[test]
    fn what_a_failed_command_said_is_in_the_log_alone() {
        const ALONE: &str = "SEIKIKA_TEST_FAILED_COMMAND";
        let name = "executor::process_budget_tests::what_a_failed_command_said_is_in_the_log_alone";
        if std::env::var_os(ALONE).is_none() {
            let test = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(ALONE, "1")
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&test.stderr);
            assert!(test.status.success(), "{log}");
            assert!(log.contains("action restart (run): line 21"), "{log}");
            assert!(log.contains("(run): line 2\n"), "{log}");
            assert!(!log.contains("(run): line 1\n"), "the last 20: {log}");
            return;
        }
        let ctx = Context {
            run_id: None,
            portal: "demo".into(),
            action: "restart".into(),
            action_version: "sha256:1".into(),
            entity: json!({"id": "service:api"}),
            inputs: Map::new(),
            actor: "user:ana".into(),
            approved_by: vec![],
            related: Map::new(),
            grant: None,
            cwd: std::env::temp_dir(),
            plan: None,
            idempotent: false,
        };
        let script = "for n in $(seq 21); do echo line $n >&2; done; exit 3";
        let argv = ["sh", "-c", script].map(str::to_owned);
        let out = spawn(&argv, &ctx, "run", &ctx.cwd, &[]).unwrap();
        assert_eq!(out.failure(), "command exited with status 3");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_stopping_server_ends_its_commands_and_what_they_started() {
        let commands = Commands::new();
        // The pipe stays open, and the command waits, until the `sleep` ends too.
        let run = || {
            let cmd = command("sh", &["-c", "sleep 60 & wait"]);
            bounded_command(&commands, cmd, String::new(), Duration::from_secs(60), 64)
        };
        let since = std::time::Instant::now();
        let stop = async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            commands.stop();
        };
        let (ended, ()) = tokio::join!(run(), stop);
        assert!(!ended.unwrap().ok);
        assert!(since.elapsed() < Duration::from_secs(30));
        assert_eq!(run().await.err().unwrap(), "the server is stopping");
        // One whose start a slow disk held up until after the stop.
        let mut late = tokio::process::Command::new("sleep");
        let mut late = late.arg("60").process_group(0).spawn().unwrap();
        assert!(commands.keep(late.id()).is_err());
        assert!(!late.wait().await.unwrap().success());
    }

    #[tokio::test]
    async fn stops_an_action_that_outlives_its_budget() {
        let cmd = command("sleep", &["2"]);
        let e = bounded_command(&COMMANDS, cmd, String::new(), Duration::from_millis(30), 64)
            .await
            .err()
            .unwrap();
        assert!(e.contains("deadline"));
    }
    #[cfg(unix)]
    #[test]
    fn the_portals_own_git_ignores_a_hook_a_repository_configures() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(crate::run::new_id("githooks"));
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]).unwrap();
        git(&dir, &["config", "user.email", "t@example.com"]).unwrap();
        git(&dir, &["config", "user.name", "t"]).unwrap();
        // A hooks directory whose pre-commit would leave a marker, named by the repository's own
        // config — the place a process with write access to the repository could set it.
        let hooks = dir.join("planted-hooks");
        fs::create_dir_all(&hooks).unwrap();
        let marker = dir.join("the-hook-ran");
        let pre = hooks.join("pre-commit");
        fs::write(&pre, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
        fs::set_permissions(&pre, fs::Permissions::from_mode(0o755)).unwrap();
        git(&dir, &["config", "core.hooksPath", hooks.to_str().unwrap()]).unwrap();

        // The portal's own git must not run it.
        fs::write(dir.join("a"), "x").unwrap();
        git(&dir, &["add", "a"]).unwrap();
        git(&dir, &["commit", "-q", "-m", "one"]).unwrap();
        let hardened_ran = marker.exists();

        // A plain git honours the same configured hook, so the check has teeth.
        let _ = fs::remove_file(&marker);
        fs::write(dir.join("b"), "y").unwrap();
        for step in [["add", "b"], ["commit", "-m"]] {
            let mut c = Command::new("git");
            c.arg("-C").arg(&dir).args(step);
            if step[0] == "commit" {
                c.arg("two");
            }
            c.output().unwrap();
        }
        let plain_ran = marker.exists();

        let _ = fs::remove_dir_all(&dir);
        assert!(
            !hardened_ran,
            "the portal's git ran a hook the repository configured"
        );
        assert!(
            plain_ran,
            "the control did not run the hook, so the check proves nothing"
        );
    }
}
