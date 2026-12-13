//! A team owns a capability and a Git scope. CI supplies evidence from any implementation.
mod evidence;
pub(crate) mod standards;

use clap::ValueEnum;
use evidence::{Observation, Run};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, ValueEnum)]
enum Output {
    Text,
    Json,
    Ndjson,
}

#[derive(clap::Args)]
pub(crate) struct Options {
    /// Git checkout root. The inventory is the committed tree at HEAD.
    #[arg(default_value = ".")]
    root: PathBuf,
    /// Coverage policy, relative to the checkout root unless absolute.
    #[arg(long, default_value = ".seikika/capabilities.json")]
    policy: PathBuf,
    /// Trusted CI evidence bundle for this revision. Repeat for independent producers.
    #[arg(long)]
    evidence: Vec<PathBuf>,
    /// Reviewer table, versioned JSON, or builtin:runner NDJSON records.
    #[arg(long, value_enum, default_value = "text")]
    format: Output,
    /// Exit 1 for an empty scope or a required file without a completed check.
    #[arg(long)]
    fail_on_gap: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    format: String,
    requirements: Vec<Requirement>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirement {
    team: String,
    capability: String,
    files: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    team: String,
    capability: String,
    expected: usize,
    evaluated: usize,
    implementations: BTreeMap<String, usize>,
    missing: Vec<String>,
    subjects: BTreeMap<String, BTreeMap<String, Observation>>,
    runs: Vec<String>,
}

impl Row {
    fn labels(&self) -> Vec<String> {
        self.implementations
            .iter()
            .map(|(name, n)| format!("{name} ({n})"))
            .collect()
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Coverage {
    format: &'static str,
    revision: String,
    policy_sha256: String,
    requirements: Vec<Row>,
    runs: BTreeMap<String, Run>,
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().into());
    }
    String::from_utf8(out.stdout).map_err(|_| "Git paths must be UTF-8".into())
}

fn name(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

fn contributions(
    matching: &[&Run],
    subjects: &BTreeMap<String, BTreeMap<String, Observation>>,
) -> BTreeMap<String, usize> {
    let mut by_implementation: BTreeMap<String, BTreeSet<&String>> = BTreeMap::new();
    for run in matching {
        let paths = by_implementation
            .entry(format!("{} / {}", run.provider, run.engine))
            .or_default();
        paths.extend(
            run.subjects
                .iter()
                .filter(|(p, o)| subjects.contains_key(*p) && o.evaluated())
                .map(|(p, _)| p),
        );
    }
    by_implementation
        .into_iter()
        .map(|(implementation, paths)| (implementation, paths.len()))
        .collect()
}

fn evaluate(
    requirement: Requirement,
    paths: &[&str],
    runs: &BTreeMap<String, Run>,
) -> Result<Row, String> {
    let Requirement {
        team,
        capability,
        files,
        exclude,
    } = requirement;
    if !name(&team) || !name(&capability) {
        return Err(format!("invalid team/capability {team}/{capability}"));
    }
    if files.is_empty() || files.iter().chain(&exclude).any(String::is_empty) {
        return Err(format!("{team}/{capability}: empty file selector"));
    }
    let compile = |v: Vec<String>| {
        v.iter()
            .map(|s| seikika_connect::files::glob(s))
            .collect::<Result<Vec<_>, _>>()
    };
    let includes = compile(files)?;
    let excludes = compile(exclude)?;
    let matching: Vec<_> = runs
        .values()
        .filter(|r| r.team == team && r.capability == capability)
        .collect();
    let mut subjects = BTreeMap::new();
    let mut missing = Vec::new();
    for &path in paths {
        if !includes.iter().any(|g| g.is_match(path)) || excludes.iter().any(|g| g.is_match(path)) {
            continue;
        }
        let observations: BTreeMap<_, _> = matching
            .iter()
            .filter_map(|r| r.subjects.get(path).map(|o| (r.id.clone(), o.clone())))
            .collect();
        if !observations.values().any(Observation::evaluated) {
            missing.push(path.to_string());
        }
        subjects.insert(path.to_string(), observations);
    }
    missing.sort();
    let implementations = contributions(&matching, &subjects);
    Ok(Row {
        team,
        capability,
        expected: subjects.len(),
        evaluated: subjects.len() - missing.len(),
        missing,
        subjects,
        implementations,
        runs: matching.iter().map(|r| r.id.clone()).collect(),
    })
}

fn build(opts: &Options) -> Result<Coverage, String> {
    let root = &opts.root;
    if !git(root, &["rev-parse", "--show-prefix"])?
        .trim()
        .is_empty()
    {
        return Err("supply the Git checkout root".into());
    }
    let revision = git(root, &["rev-parse", "--verify", "HEAD^{commit}"])?
        .trim()
        .to_owned();
    let tree = git(root, &["ls-tree", "-rz", "--full-tree", &revision])?;
    let paths: Vec<_> = tree
        .split_terminator('\0')
        .filter_map(|entry| {
            let (meta, p) = entry.split_once('\t')?;
            meta.starts_with("100").then_some(p)
        })
        .collect();
    let policy_path = root.join(&opts.policy);
    let bytes =
        std::fs::read(&policy_path).map_err(|e| format!("{}: {e}", policy_path.display()))?;
    let policy_sha256 = crate::install::hex(&bytes);
    let policy: Policy =
        serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", policy_path.display()))?;
    if policy.format != "seikika-capabilities/v1" || policy.requirements.is_empty() {
        return Err("expected seikika-capabilities/v1 with at least one requirement".into());
    }
    let runs = evidence::load(root, &opts.evidence, &revision)?;
    let mut pairs = BTreeSet::new();
    let mut rows = Vec::new();
    for requirement in policy.requirements {
        if !pairs.insert((requirement.team.clone(), requirement.capability.clone())) {
            return Err(format!(
                "duplicate team/capability {}/{}",
                requirement.team, requirement.capability
            ));
        }
        rows.push(evaluate(requirement, &paths, &runs)?);
    }
    for r in runs.values() {
        if !pairs.contains(&(r.team.clone(), r.capability.clone())) {
            return Err(format!(
                "{}: undeclared team/capability {}/{}",
                r.id, r.team, r.capability
            ));
        }
    }
    rows.sort_by(|a, b| (&a.team, &a.capability).cmp(&(&b.team, &b.capability)));
    Ok(Coverage {
        format: "seikika-capability-coverage/v1",
        revision,
        policy_sha256,
        requirements: rows,
        runs,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunSummary {
    pub id: String,
    pub capability: String,
    pub provider: String,
    pub engine: String,
    engine_version: String,
    provider_version: String,
    pub scope: evidence::Scope,
    pub status: evidence::Status,
    pub evaluated_files: usize,
    pub files_with_findings: usize,
    pub files_without_evaluation: usize,
    pub bundle_path: PathBuf,
    bundle_sha256: String,
}

/// Summarize explicitly supplied, revision-matched run receipts without applying portal policy.
pub(crate) fn run_summaries(
    root: &Path,
    bundles: &[PathBuf],
    revision: &str,
) -> Result<Vec<RunSummary>, String> {
    Ok(evidence::load(root, bundles, revision)?
        .into_values()
        .map(|run| {
            let evaluated_files = run.subjects.values().filter(|o| o.evaluated()).count();
            let files_with_findings = run
                .subjects
                .values()
                .filter(|o| o.state == evidence::State::Findings)
                .count();
            RunSummary {
                id: run.id,
                capability: run.capability,
                provider: run.provider,
                engine: run.engine,
                engine_version: run.engine_version,
                provider_version: run.provider_version,
                scope: run.scope,
                status: run.status,
                evaluated_files,
                files_with_findings,
                files_without_evaluation: run.subjects.len() - evaluated_files,
                bundle_path: run.bundle_path,
                bundle_sha256: run.bundle_sha256,
            }
        })
        .collect())
}

pub(crate) fn run(opts: Options) -> ExitCode {
    let doc = match build(&opts) {
        Ok(doc) => doc,
        Err(err) => {
            eprintln!("capability coverage: {err}");
            return ExitCode::from(2);
        }
    };
    let rows = &doc.requirements;
    let gap = rows
        .iter()
        .any(|r| r.expected == 0 || r.evaluated != r.expected);
    match opts.format {
        Output::Json => println!(
            "{}",
            serde_json::to_string(&doc).expect("serializable coverage report")
        ),
        Output::Text => {
            println!("Team | Capability | Evaluated / required | Runner / engine");
            for r in rows {
                let implementations = r.labels().join(", ");
                println!(
                    "{} | {} | {} / {} | {}",
                    r.team,
                    r.capability,
                    r.evaluated,
                    r.expected,
                    if implementations.is_empty() {
                        "no run"
                    } else {
                        &implementations
                    }
                );
                if r.expected == 0 {
                    println!("  No committed files match this requirement.");
                }
                for p in &r.missing {
                    println!("  Missing evaluation: {p:?}");
                }
            }
        }
        Output::Ndjson => {
            for r in rows {
                println!(
                    "{}",
                    json!({"type":"record","kind":"coverage","externalId":format!("coverage:{}/{}",r.team,r.capability),
                "data":{"team":r.team,"capability":r.capability,"revision":doc.revision,"expected":r.expected,"evaluated":r.evaluated,"implementations":r.labels(),"missing":r.missing}})
                );
            }
        }
    }
    ExitCode::from(u8::from(opts.fail_on_gap && gap))
}
