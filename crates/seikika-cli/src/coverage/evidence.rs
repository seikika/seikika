use super::{name, providers};
use crate::install::hex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(super) enum State {
    Evaluated,
    Findings,
    Targeted,
    Skipped,
    Error,
}

#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub(super) struct Observation {
    pub state: State,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub rules: BTreeSet<String>,
}
impl Observation {
    /// A per-file outcome without active rule IDs.
    pub(super) fn new(state: State) -> Self {
        Self {
            state,
            rules: BTreeSet::new(),
        }
    }
    /// Whether this observation demonstrates a completed check.
    pub(super) fn evaluated(&self) -> bool {
        matches!(self.state, State::Evaluated | State::Findings)
    }
}

pub(super) fn repo_path(path: &str) -> Result<String, String> {
    if path.is_empty()
        || path.contains('\\')
        || path.chars().any(char::is_control)
        || path.as_bytes().get(1) == Some(&b':')
        || path.split('/').any(|p| matches!(p, "" | "." | ".."))
    {
        return Err(format!(
            "invalid repository-relative evidence path {path:?}"
        ));
    }
    Ok(path.to_owned())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Artifact {
    path: String,
    sha256: String,
}

impl Artifact {
    /// Read a local artifact after verifying its path and byte digest.
    pub(super) fn read(&self, base: &Path) -> Result<Vec<u8>, String> {
        let path = base
            .join(repo_path(&self.path)?)
            .canonicalize()
            .map_err(|e| format!("{}: {e}", self.path))?;
        if !path.starts_with(base) || !path.is_file() {
            return Err(format!(
                "{}: artifact must be a file inside the bundle",
                self.path
            ));
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        if hex(&bytes) != self.sha256 {
            return Err(format!("{}: artifact digest mismatch", self.path));
        }
        Ok(bytes)
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Source {
    Outcomes {
        subjects: Vec<Subject>,
    },
    Qlty {
        sarif: Artifact,
        traces: Vec<Artifact>,
        #[serde(default, rename = "verifiedFiles")]
        verified_files: Vec<String>,
    },
    Megalinter {
        report: Artifact,
        descriptor: String,
        #[serde(default)]
        workspace: Option<String>,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Subject {
    path: String,
    state: State,
    #[serde(default)]
    rules: BTreeSet<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Completed,
    Skipped,
    Error,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Full,
    Patch,
    Explicit,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Run {
    pub id: String,
    pub team: String,
    pub capability: String,
    pub provider: String,
    pub engine: String,
    pub engine_version: String,
    pub provider_version: String,
    #[serde(skip_serializing)]
    source: Option<Source>,
    #[serde(skip_deserializing)]
    source_kind: String,
    scope: Scope,
    status: Status,
    #[serde(skip_deserializing)]
    pub subjects: BTreeMap<String, Observation>,
    #[serde(skip_deserializing)]
    bundle_sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    format: String,
    revision: String,
    runs: Vec<Run>,
}

fn outcomes(id: &str, subjects: Vec<Subject>) -> Result<BTreeMap<String, Observation>, String> {
    let mut out = BTreeMap::new();
    for s in subjects {
        if !s.rules.is_empty() && s.state != State::Findings {
            return Err("rule IDs require a findings outcome".into());
        }
        if out
            .insert(
                repo_path(&s.path)?,
                Observation {
                    state: s.state,
                    rules: s.rules,
                },
            )
            .is_some()
        {
            return Err(format!("{}: duplicate subject {}", id, s.path));
        }
    }
    Ok(out)
}

fn normalize(root: &Path, base: &Path, run: &mut Run) -> Result<(), String> {
    if [
        &run.id,
        &run.team,
        &run.capability,
        &run.provider,
        &run.engine,
    ]
    .iter()
    .any(|s| !name(s))
        || run.engine_version.trim().is_empty()
        || run.provider_version.trim().is_empty()
    {
        return Err("every run needs valid identifiers and nonblank versions".into());
    }
    let source = run
        .source
        .take()
        .ok_or_else(|| format!("{}: missing source", run.id))?;
    run.source_kind = match &source {
        Source::Outcomes { .. } => "outcomes",
        Source::Qlty { .. } => "qlty",
        Source::Megalinter { .. } => "megalinter",
    }
    .into();
    run.subjects = match source {
        Source::Outcomes { subjects } => outcomes(&run.id, subjects)?,
        Source::Qlty {
            sarif,
            traces,
            verified_files,
        } => providers::qlty(root, base, run, sarif, traces, verified_files)
            .map_err(|e| format!("{}: {e}", run.id))?,
        Source::Megalinter {
            report,
            descriptor,
            workspace,
        } => providers::megalinter(base, run, report, &descriptor, workspace.as_deref())
            .map_err(|e| format!("{}: {e}", run.id))?,
    };
    if !matches!(run.status, Status::Completed) && run.subjects.values().any(Observation::evaluated)
    {
        return Err(format!(
            "{}: an incomplete run cannot attest completed evaluations",
            run.id
        ));
    }
    Ok(())
}

pub(super) fn load(
    root: &Path,
    files: &[PathBuf],
    revision: &str,
) -> Result<BTreeMap<String, Run>, String> {
    let mut runs = BTreeMap::new();
    for file in files {
        let path = root
            .join(file)
            .canonicalize()
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let bundle: Bundle =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        if bundle.format != "seikika-check-runs/v1" || bundle.revision != revision {
            return Err(format!(
                "{}: expected seikika-check-runs/v1 for {revision}",
                path.display()
            ));
        }
        let base = path.parent().ok_or("missing bundle directory")?;
        let digest = hex(&bytes);
        for mut run in bundle.runs {
            normalize(root, base, &mut run)?;
            run.bundle_sha256 = digest.clone();
            let id = run.id.clone();
            if runs.insert(id.clone(), run).is_some() {
                return Err(format!("duplicate run id {id}"));
            }
        }
    }
    Ok(runs)
}
