//! `seikika assess impact`: what a rubric edit does to the assessments made with it
//! (D01M92BWVFY8EDK7BBMXPY80K1G, docs/design/assessment-trust.md §4).
//!
//! Each criterion is matched with its earlier self by name or by a name it `replaces`, and its
//! change is classed. Only some classes make verdicts due; `reworded` keeps them, which is the one
//! a reviewer must check: a rewording that changes what the criterion asks needs a new revision.
//!
//! | Class | Verdicts | Meaning |
//! |---|---|---|
//! | `added` | due | No earlier criterion answers to this one |
//! | `removed` | retired | No current criterion answers to an earlier one |
//! | `renamed` | kept | Matched through `replaces` |
//! | `revised` | due | The revision went up |
//! | `reworded` | kept | Question or guidance changed at the same revision |
//! | `rewritten` | due, all | A rubric without revisions changed its hash |

use super::{AssessmentFile, assessment_files, fail};
use seikika_model::Manifest;
use seikika_model::manifest::{Criterion, Rubric};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// CLI options for `seikika assess impact`.
#[derive(clap::Args)]
pub struct Impact {
    /// A portal directory (containing seikika.yaml) or a manifest file.
    #[arg(default_value = ".")]
    portal: PathBuf,
    /// The base portal to compare with: a directory or manifest file.
    #[arg(
        long,
        conflicts_with = "changed_since",
        required_unless_present = "changed_since"
    )]
    base: Option<PathBuf>,
    /// Compare with the portal at the merge base of this git ref and HEAD.
    #[arg(long)]
    changed_since: Option<String>,
    /// Output: md (default) or json.
    #[arg(short = 'o', long, default_value = "md", value_parser = ["md", "json"])]
    output: String,
}

/// How one criterion changed, as `(classes, earlier name, revisions before and after)`.
fn criterion_change(before: Option<&Criterion>, after: &Criterion) -> Value {
    let Some(b) = before else {
        return json!({"name": after.name, "classes": ["added"], "due": true});
    };
    let (was, is) = (b.revision.unwrap_or(1), after.revision.unwrap_or(1));
    let mut classes = Vec::new();
    if b.name != after.name {
        classes.push("renamed");
    }
    if is > was {
        classes.push("revised");
    } else if is < was {
        classes.push("invalid");
    }
    if is == was && (b.question != after.question || b.guidance != after.guidance) {
        classes.push("reworded");
    }
    let mut row = json!({"name": after.name, "classes": classes, "due": is > was});
    if b.name != after.name {
        row["from"] = json!(b.name);
    }
    if is != was {
        row["revision"] = json!([was, is]);
    }
    row
}

/// The earlier criterion a current one answers to: same name, else a name it replaces.
fn earlier<'a>(before: &'a Rubric, c: &Criterion) -> Option<&'a Criterion> {
    std::iter::once(&c.name)
        .chain(&c.replaces)
        .find_map(|name| before.criteria.iter().find(|b| &b.name == name))
}

/// One rubric's change and the assessments it makes due.
pub fn rubric_change(before: Option<&Rubric>, after: &Rubric, assessments: usize) -> Value {
    let revisioned = seikika_connect::assessment::revisioned(after);
    let Some(before) = before else {
        return json!({"name": after.name, "revisioned": revisioned, "assessments": assessments,
                      "classes": ["added"], "criteria": [], "due": 0});
    };
    let hash = seikika_connect::assessment::rubric_hash;
    if !revisioned {
        let rewritten = hash(before) != hash(after);
        return json!({"name": after.name, "revisioned": false, "assessments": assessments,
                      "classes": if rewritten { vec!["rewritten"] } else { vec![] },
                      "criteria": [], "due": if rewritten { assessments } else { 0 }});
    }
    let mut criteria: Vec<Value> = after
        .criteria
        .iter()
        .map(|c| criterion_change(earlier(before, c), c))
        .collect();
    for b in &before.criteria {
        if !after
            .criteria
            .iter()
            .any(|c| earlier(before, c).is_some_and(|e| e.name == b.name))
        {
            criteria.push(json!({"name": b.name, "classes": ["removed"], "due": false}));
        }
    }
    let due = criteria.iter().any(|c| c["due"] == true);
    criteria.retain(|c| c["classes"].as_array().is_some_and(|a| !a.is_empty()));
    json!({"name": after.name, "revisioned": true, "assessments": assessments, "classes": [],
           "criteria": criteria, "due": if due { assessments } else { 0 }})
}

/// Every changed rubric between two manifests, with how many of the portal's assessments use it.
pub fn changes(before: &Manifest, after: &Manifest, files: &[AssessmentFile]) -> Value {
    let used = |name: &str| files.iter().filter(|f| f.doc["rubric"] == name).count();
    let mut rubrics: Vec<Value> = after
        .rubrics
        .iter()
        .map(|r| {
            let base = before.rubrics.iter().find(|b| b.name == r.name);
            rubric_change(base, r, used(&r.name))
        })
        .filter(|row| {
            row["classes"].as_array().is_some_and(|a| !a.is_empty())
                || row["criteria"].as_array().is_some_and(|a| !a.is_empty())
        })
        .collect();
    for b in &before.rubrics {
        if !after.rubrics.iter().any(|r| r.name == b.name) {
            rubrics.push(
                json!({"name": b.name, "classes": ["removed"], "criteria": [],
                                "assessments": used(&b.name), "due": 0}),
            );
        }
    }
    let count = |class: &str| {
        rubrics
            .iter()
            .flat_map(|r| r["criteria"].as_array().into_iter().flatten())
            .filter(|c| {
                c["classes"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x == class))
            })
            .count()
    };
    let due: u64 = rubrics.iter().filter_map(|r| r["due"].as_u64()).sum();
    json!({"rubrics": rubrics, "due": due, "reworded": count("reworded"), "invalid": count("invalid")})
}

fn markdown(report: &Value) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let rubrics = report["rubrics"].as_array().cloned().unwrap_or_default();
    if rubrics.is_empty() {
        return "No rubric changed.\n".into();
    }
    for r in &rubrics {
        let classes: Vec<_> = r["classes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let _ = writeln!(
            s,
            "## {}{}: {} assessment(s), {} due\n",
            r["name"].as_str().unwrap_or_default(),
            if classes.is_empty() {
                String::new()
            } else {
                format!(" ({})", classes.join(", "))
            },
            r["assessments"],
            r["due"]
        );
        for c in r["criteria"].as_array().into_iter().flatten() {
            let classes: Vec<_> = c["classes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let from = c["from"]
                .as_str()
                .map(|f| format!(" (was {f})"))
                .unwrap_or_default();
            let note = if classes.contains(&"invalid") {
                "a revision can't go down"
            } else if classes.contains(&"reworded") {
                "verdicts kept: check it still asks what its revision's verdicts answered, or raise the revision"
            } else if c["due"] == true {
                "verdicts due"
            } else {
                "verdicts kept"
            };
            let _ = writeln!(
                s,
                "- `{}`{from}: {}: {note}",
                c["name"].as_str().unwrap_or_default(),
                classes.join(", ")
            );
        }
        let _ = writeln!(s);
    }
    let _ = writeln!(
        s,
        "{} assessment(s) due, {} reworded criteria to review.",
        report["due"], report["reworded"]
    );
    s
}

/// Loads a portal's manifest without collecting or deriving anything.
pub(super) fn manifest(path: &Path) -> Result<Manifest, String> {
    let src = seikika_model::load::load(path).map_err(|e| e.to_string())?;
    crate::portal::manifest_from(&src)
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("git")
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

/// Runs `read` on the portal as it was at the merge base of `since` and HEAD, checked out in a
/// temporary worktree that is removed afterwards. `read` gets the portal's path there, which may
/// not exist.
pub(super) fn at_merge_base<T>(
    portal: &Path,
    since: &str,
    read: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let dir = if portal.is_dir() {
        portal
    } else {
        portal.parent().unwrap_or(Path::new("."))
    };
    let top = PathBuf::from(git(dir, &["rev-parse", "--show-toplevel"])?);
    let base = git(dir, &["merge-base", "--end-of-options", since, "HEAD"])?;
    // Both sides resolved, since git reports the toplevel with symlinks resolved.
    let top = top.canonicalize().map_err(|e| e.to_string())?;
    let rel = portal
        .canonicalize()
        .map_err(|e| format!("{}: {e}", portal.display()))?
        .strip_prefix(&top)
        .map_err(|_| format!("{} is outside the repository", portal.display()))?
        .to_path_buf();
    let tree = std::env::temp_dir().join(format!(
        "seikika-base-{}-{}",
        std::process::id(),
        seikika_exec::run::new_id("wt")
    ));
    git(
        &top,
        &[
            "worktree",
            "add",
            "--detach",
            "--quiet",
            &tree.to_string_lossy(),
            &base,
        ],
    )?;
    let result = read(&tree.join(&rel));
    let _ = git(
        &top,
        &["worktree", "remove", "--force", &tree.to_string_lossy()],
    );
    result
}

/// The portal's manifest at the merge base of `since` and HEAD. A portal that didn't exist there
/// has no rubrics.
fn manifest_since(portal: &Path, since: &str) -> Result<Manifest, String> {
    at_merge_base(portal, since, |path| {
        if path.exists() {
            manifest(path)
        } else {
            empty()
        }
    })
}

/// A manifest with nothing in it, for a portal that doesn't exist yet.
pub(super) fn empty() -> Result<Manifest, String> {
    serde_norway::from_str("{apiVersion: seikika.com/v1alpha1}").map_err(|e| e.to_string())
}

/// Run `seikika assess impact`: exits 1 when a revision went down.
pub fn impact(o: &Impact) -> ExitCode {
    let after = match manifest(&o.portal) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let before = match (&o.base, &o.changed_since) {
        (Some(base), _) => manifest(base),
        (None, Some(since)) => manifest_since(&o.portal, since),
        (None, None) => Err("give --base or --changed-since".into()),
    };
    let before = match before {
        Ok(m) => m,
        Err(e) => return fail(format!("base: {e}")),
    };
    let root = if o.portal.is_dir() {
        o.portal.clone()
    } else {
        o.portal.parent().unwrap_or(Path::new(".")).to_path_buf()
    };
    let files: Vec<AssessmentFile> = assessment_files(&root, &after)
        .into_iter()
        .filter_map(|(path, doc)| {
            Some(AssessmentFile {
                path,
                doc: doc.ok()?,
            })
        })
        .collect();
    let report = changes(&before, &after, &files);
    if o.output == "json" {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        print!("{}", markdown(&report));
    }
    ExitCode::from(u8::from(report["invalid"].as_u64() != Some(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rubric(yaml: &str) -> Rubric {
        serde_norway::from_str(yaml).unwrap()
    }

    const BASE: &str = "name: r\nkind: Thing\ncriteria:\n\
        - {name: clear, question: Is it clear?, revision: 1}\n\
        - {name: sharp, question: Is it sharp?, revision: 1}\n\
        - {name: gone, question: Was it here?, revision: 1}\n";

    fn classes(change: &Value) -> Vec<(String, String)> {
        change["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let classes: Vec<_> = c["classes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_str().unwrap())
                    .collect();
                (c["name"].as_str().unwrap().to_owned(), classes.join("+"))
            })
            .collect()
    }

    #[test]
    fn each_kind_of_edit_is_classed_and_only_meaning_makes_verdicts_due() {
        let after = rubric(
            "name: r\nkind: Thing\ncriteria:\n\
             - {name: clear, question: Is it clear to a new reader?, revision: 1}\n\
             - {name: pointed, replaces: [sharp], question: Is it sharp?, revision: 2}\n\
             - {name: new, question: Is it new?, revision: 1}\n",
        );
        let change = rubric_change(Some(&rubric(BASE)), &after, 3);
        assert_eq!(
            classes(&change),
            [
                ("clear".into(), "reworded".into()),
                ("pointed".into(), "renamed+revised".into()),
                ("new".into(), "added".into()),
                ("gone".into(), "removed".into()),
            ]
        );
        assert_eq!(change["due"], 3);

        let reworded_only = rubric(&BASE.replace("Is it clear?", "Is it plain?"));
        let change = rubric_change(Some(&rubric(BASE)), &reworded_only, 3);
        assert_eq!(change["due"], 0, "rewording keeps verdicts");
        assert_eq!(classes(&change), [("clear".into(), "reworded".into())]);
    }

    #[test]
    fn a_rubric_without_revisions_is_rewritten_by_any_edit() {
        let plain = BASE.replace(", revision: 1", "");
        let change = rubric_change(
            Some(&rubric(&plain)),
            &rubric(&plain.replace("clear?", "plain?")),
            2,
        );
        assert_eq!(change["classes"], json!(["rewritten"]));
        assert_eq!(change["due"], 2);
    }

    #[test]
    fn a_revision_cannot_go_down() {
        let lowered = rubric(BASE);
        let raised =
            rubric(&BASE.replace("Is it sharp?, revision: 1", "Is it sharp?, revision: 3"));
        let change = rubric_change(Some(&raised), &lowered, 1);
        assert_eq!(classes(&change), [("sharp".into(), "invalid".into())]);
    }
}
