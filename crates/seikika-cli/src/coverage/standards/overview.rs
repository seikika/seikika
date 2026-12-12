//! A bounded, read-only inventory for a first look at one or more checkouts.

use super::{PlanFormat, input};
use crate::coverage::{RunSummary, run_summaries};
use seikika_languages::{Resolver, detectable_share, programming_languages};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const FORMAT: &str = "seikika-checkout-overview/v4";
const SAMPLE: usize = 12;
const RECEIPT_SAMPLE: usize = 8;

#[derive(clap::Args)]
pub(crate) struct Options {
    /// Git checkout roots. Defaults to the current checkout root.
    #[arg(value_name = "CHECKOUT", num_args = 1..)]
    roots: Vec<PathBuf>,
    /// A Markdown report or one compact JSON document.
    #[arg(long, value_enum, default_value_t = PlanFormat::Md)]
    format: PlanFormat,
    /// Attach a trusted check-run bundle. Relative bundle paths resolve under the checkout.
    #[arg(long, num_args = 2, value_names = ["CHECKOUT", "BUNDLE"])]
    evidence: Vec<PathBuf>,
}

#[derive(Serialize)]
struct Language {
    name: String,
    files: u64,
    share: Option<f64>,
    #[serde(skip)]
    detectable_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Unit {
    name: Option<String>,
    ecosystem: String,
    manifest: String,
    workspace_root: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Inventory {
    root: PathBuf,
    revision: Option<String>,
    working_tree_changed: bool,
    files: usize,
    detectable_bytes: u64,
    programming_language_count: usize,
    programming_languages: Vec<Language>,
    package_unit_count: usize,
    package_units: Vec<Unit>,
    run_count: usize,
    observed_runs: Vec<RunSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview<'a> {
    format: &'static str,
    inventory_scope: &'static str,
    language_share_basis: &'static str,
    run_count_basis: &'static str,
    sample_limit: usize,
    evidence_sample_limit: usize,
    totals: Totals,
    checkouts: &'a [Inventory],
}

fn inspect(root: &Path, bundles: &[PathBuf]) -> Result<Inventory, String> {
    let checkout = input::inventory(root, None, None)?;
    let status = input::git(
        root,
        &[
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain",
            "--untracked-files=normal",
        ],
    )?;
    let resolver = Resolver::with_files(root, Default::default(), &checkout.paths)?;
    let (programming, detectable_bytes) = programming_languages(&resolver, &checkout.paths);
    let mut languages: Vec<_> = programming
        .into_iter()
        .map(|lang| Language {
            name: lang.name,
            files: lang.files,
            share: detectable_share(lang.detectable_bytes, detectable_bytes),
            detectable_bytes: lang.detectable_bytes,
        })
        .collect();
    let units: Vec<_> = resolver
        .units()
        .unwrap_or_default()
        .iter()
        .filter(|unit| unit.ecosystem != "repository")
        .collect();
    sort_languages(&mut languages);
    let programming_language_count = languages.len();
    let package_unit_count = units.len();
    let mut observed_runs = if bundles.is_empty() {
        Vec::new()
    } else {
        let revision = checkout
            .head
            .as_deref()
            .ok_or("run evidence requires a committed revision")?;
        run_summaries(root, bundles, revision)?
    };
    let run_count = observed_runs.len();
    observed_runs.truncate(RECEIPT_SAMPLE);
    Ok(Inventory {
        root: root.to_owned(),
        revision: checkout.head,
        working_tree_changed: !status.is_empty(),
        files: checkout.paths.len(),
        detectable_bytes,
        programming_language_count,
        programming_languages: languages,
        package_unit_count,
        package_units: units
            .into_iter()
            .take(SAMPLE)
            .map(|unit| Unit {
                name: unit.name.clone(),
                ecosystem: unit.ecosystem.clone(),
                manifest: unit.manifest.clone(),
                workspace_root: unit.workspace_root,
            })
            .collect(),
        run_count,
        observed_runs,
    })
}

fn sort_languages(languages: &mut [Language]) {
    languages.sort_by(|a, b| {
        b.detectable_bytes
            .cmp(&a.detectable_bytes)
            .then_with(|| b.files.cmp(&a.files))
            .then_with(|| a.name.cmp(&b.name))
    });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    files: usize,
    package_units: usize,
    detectable_bytes: u64,
    programming_language_count: usize,
    programming_languages: Vec<Language>,
}

fn totals(repositories: &[Inventory]) -> Totals {
    let detectable_bytes = repositories.iter().map(|r| r.detectable_bytes).sum();
    let mut counts = BTreeMap::<_, (u64, u64)>::new();
    for language in repositories.iter().flat_map(|r| &r.programming_languages) {
        let (bytes, files) = counts.entry(&language.name).or_default();
        *bytes += language.detectable_bytes;
        *files += language.files;
    }
    let mut languages: Vec<_> = counts
        .into_iter()
        .map(|(name, (bytes, files))| Language {
            name: name.clone(),
            files,
            detectable_bytes: bytes,
            share: detectable_share(bytes, detectable_bytes),
        })
        .collect();
    sort_languages(&mut languages);
    let programming_language_count = languages.len();
    languages.truncate(SAMPLE);
    Totals {
        files: repositories.iter().map(|r| r.files).sum(),
        package_units: repositories.iter().map(|r| r.package_unit_count).sum(),
        detectable_bytes,
        programming_language_count,
        programming_languages: languages,
    }
}

fn code(s: &str) -> String {
    crate::report::inline_code(&s.replace(['\n', '\r'], " "))
}

fn write_evidence(out: &mut String, repo: &Inventory) {
    let _ = writeln!(out, "\nAttached check-run receipts ({})\n", repo.run_count);
    if repo.observed_runs.is_empty() {
        out.push_str(
            "Check outcomes are unobserved. Attach a check-run bundle to review results.\n",
        );
    }
    for run in &repo.observed_runs {
        let _ = writeln!(
            out,
            "- {} · {} / {} · {:?} · {:?} scope · receipt reports {} evaluated, {} with findings, {} without evaluation · {}",
            code(&run.id),
            code(&run.provider),
            code(&run.engine),
            run.status,
            run.scope,
            run.evaluated_files,
            run.files_with_findings,
            run.files_without_evaluation,
            code(&run.bundle_path.to_string_lossy())
        );
    }
}

fn write_languages(out: &mut String, count: usize, detectable_bytes: u64, languages: &[Language]) {
    let _ = writeln!(
        out,
        "\nProgramming languages ({count}) · Share of {detectable_bytes} Linguist-detectable bytes\n",
    );
    for language in languages {
        let share = language
            .share
            .map_or("—".into(), |share| format!("{share}%"));
        let _ = writeln!(
            out,
            "- {} · {} files · {share}",
            code(&language.name),
            language.files
        );
    }
}

fn markdown(repositories: &[Inventory], totals: &Totals) -> String {
    let mut out = format!(
        "# Checkout overview\n\n{} checkouts · {} files · {} package or workspace units\n\nInventory describes the working tree. Run counts describe the attached receipts.\n",
        repositories.len(),
        totals.files,
        totals.package_units,
    );
    if repositories.len() > 1 {
        out.push_str("\n## Across all checkouts\n");
        write_languages(
            &mut out,
            totals.programming_language_count,
            totals.detectable_bytes,
            &totals.programming_languages,
        );
    }
    for repo in repositories {
        let _ = writeln!(
            out,
            "\n## {}\n\nGit HEAD {} · {} files{}",
            code(&repo.root.to_string_lossy()),
            code(repo.revision.as_deref().unwrap_or("unborn")),
            repo.files,
            if repo.working_tree_changed {
                " · working tree has changes"
            } else {
                ""
            },
        );
        write_languages(
            &mut out,
            repo.programming_language_count,
            repo.detectable_bytes,
            &repo.programming_languages,
        );
        let _ = writeln!(
            out,
            "\nPackage or workspace units ({})\n",
            repo.package_unit_count
        );
        for unit in &repo.package_units {
            let _ = writeln!(
                out,
                "- {} · {} · {}{}",
                code(unit.name.as_deref().unwrap_or(&unit.manifest)),
                unit.ecosystem,
                code(&unit.manifest),
                if unit.workspace_root {
                    " (workspace root)"
                } else {
                    ""
                }
            );
        }
        write_evidence(&mut out, repo);
    }
    let _ = writeln!(
        out,
        "\nSamples show up to {SAMPLE} languages and package or workspace units, and {RECEIPT_SAMPLE} check-run receipts.",
    );
    out
}

pub(crate) fn run(mut opts: Options) -> Result<ExitCode, String> {
    if opts.roots.is_empty() {
        let up = input::git(Path::new("."), &["rev-parse", "--show-cdup"])?;
        opts.roots.push(Path::new(".").join(up.trim_end()));
    }
    let canonical = |path: &Path| {
        path.canonicalize()
            .map_err(|err| format!("{}: {err}", path.display()))
    };
    let mut evidence = BTreeMap::<PathBuf, Vec<PathBuf>>::new();
    for pair in opts.evidence.chunks_exact(2) {
        evidence
            .entry(canonical(&pair[0])?)
            .or_default()
            .push(pair[1].clone());
    }
    let mut seen = BTreeSet::new();
    let mut repositories = Vec::new();
    for root in opts.roots {
        let root = canonical(&root)?;
        if !seen.insert(root.clone()) {
            return Err(format!("{}: checkout supplied twice", root.display()));
        }
        let bundles = evidence.remove(&root).unwrap_or_default();
        repositories
            .push(inspect(&root, &bundles).map_err(|err| format!("{}: {err}", root.display()))?);
    }
    if let Some(root) = evidence.keys().next() {
        return Err(format!(
            "{}: evidence checkout must also be listed as a checkout root",
            root.display()
        ));
    }
    let totals = totals(&repositories);
    for repo in &mut repositories {
        repo.programming_languages.truncate(SAMPLE);
    }
    match opts.format {
        PlanFormat::Md => print!("{}", markdown(&repositories, &totals)),
        PlanFormat::Json => {
            let json = serde_json::to_string(&Overview {
                format: FORMAT,
                inventory_scope: "working-tree",
                language_share_basis: "linguist-detectable-bytes",
                run_count_basis: "receipt-reported",
                sample_limit: SAMPLE,
                evidence_sample_limit: RECEIPT_SAMPLE,
                totals,
                checkouts: &repositories,
            })
            .map_err(|err| format!("render overview JSON: {err}"))?;
            println!("{json}");
        }
    }
    Ok(ExitCode::SUCCESS)
}
