//! `seikika assess findings`: the open findings of a portal's assessments, who owns each, and,
//! against a git base, how each finding closed (D01M92BWVJ8GY2QDM4CWQ0H5RMR,
//! docs/design/assessment-trust.md §5).
//!
//! | State | Meaning | Next action |
//! |---|---|---|
//! | `open` | The latest assessment fails or is unsure of the criterion, and still holds | Fix the subject, or waive the finding |
//! | `stale` | The subject changed since: perhaps fixed | Re-assess; only a fresh pass closes it |
//! | `due` | The rubric revised or added the criterion since | Answer it again |
//! | `orphaned` | The subject is gone from the portal | Remove the assessment |
//!
//! A finding closes by a fresh pass, or when its subject or criterion goes away. One that vanished
//! because its verdict was edited in place or its assessment deleted is refused.

use super::impact::{at_merge_base, empty, manifest};
use super::{assessment_files, fail};
use seikika_connect::assessment::{canonical, due_criteria, external_id, schema_problems};
use seikika_connect::finding::{self, Closure};
use seikika_model::Manifest;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// CLI options for `seikika assess findings`.
#[derive(clap::Args)]
pub struct Findings {
    /// A portal directory (containing seikika.yaml) or a manifest file.
    #[arg(default_value = ".")]
    portal: PathBuf,
    /// Also list the findings closed since the merge base of this git ref and HEAD, and how; exit
    /// 1 when one closed without a fresh pass.
    #[arg(long)]
    changed_since: Option<String>,
    /// Use the portal's fixtures instead of running its connectors.
    #[arg(long)]
    fixtures: bool,
    /// Connectors not to run (comma-separated), e.g. a slow runner.
    #[arg(long, value_delimiter = ',')]
    skip: Vec<String>,
    /// Output: md (default) or json.
    #[arg(short = 'o', long, default_value = "md", value_parser = ["md", "json"])]
    output: String,
}

/// Findings by id, and the assessments by id with verdicts named as their rubrics name criteria.
type Raised = (BTreeMap<String, Value>, BTreeMap<String, Value>);

/// The findings a portal's assessment files raise. A file that isn't an assessment raises none;
/// `assess check` reports it.
fn raised(m: &Manifest, root: &Path) -> Raised {
    let mut findings = BTreeMap::new();
    let mut docs = BTreeMap::new();
    for (path, doc) in assessment_files(root, m) {
        let Ok(doc) = doc else { continue };
        if !schema_problems(&doc).is_empty() {
            continue;
        }
        let r = m.rubrics.iter().find(|r| doc["rubric"] == r.name.as_str());
        let doc = r.map_or_else(|| doc.clone(), |r| canonical(r, &doc));
        let due = r.map(|r| due_criteria(r, &doc)).unwrap_or_default();
        findings.extend(finding::findings(r, &doc, &due, Some(&path)));
        docs.insert(external_id(&doc), doc);
    }
    (findings, docs)
}

fn portal_dir(portal: &Path) -> PathBuf {
    if portal.is_dir() {
        portal.to_path_buf()
    } else {
        portal.parent().unwrap_or(Path::new(".")).to_path_buf()
    }
}

/// One open finding as `assess findings` reports it: its owner (the subject's), its state and the
/// waiver that covers it, if any.
fn describe(m: &Manifest, d: &seikika_derive::Derived, id: &str, f: &Value) -> Value {
    let subject = f["subject"].as_str().and_then(|s| d.entities.get(s));
    let owner = subject.map_or(Value::Null, |s| {
        let kind = m.kinds.iter().find(|k| k.name == s.kind);
        seikika_api::view::owner(m, kind, &s.fields)["owner"].clone()
    });
    let rubric = m.rubrics.iter().find(|r| f["rubric"] == r.name.as_str());
    let state = match (subject, rubric) {
        (None, _) => "orphaned",
        _ if f["due"] == true => "due",
        (Some(s), Some(r)) if s.fields.get(r.subject()) != Some(&f["subjectHash"]) => "stale",
        _ => "open",
    };
    let waiver = m
        .waivers
        .iter()
        .find(|w| w.entity == id && w.lapsed.is_none())
        .map_or(Value::Null, |w| {
            json!({"scorecard": w.scorecard, "rule": w.rule, "decision": w.decision, "expires": w.expires})
        });
    json!({
        "id": id, "subject": f["subject"], "rubric": f["rubric"], "criterion": f["criterion"],
        "part": f["part"], "verdict": f["verdict"], "owner": owner, "state": state,
        "since": f["since"], "suggestion": f["suggestion"], "path": f["path"], "waiver": waiver,
    })
}

fn markdown(report: &Value) -> String {
    let mut s = String::from("# Findings\n\n");
    let open = report["open"].as_array().cloned().unwrap_or_default();
    if open.is_empty() {
        s.push_str("No open findings.\n");
    } else {
        let _ = writeln!(
            s,
            "{} open. Only a fresh assessment that passes the criterion closes one; a `stale` \
             finding's subject changed since, so re-assess it.\n\n\
             | Finding | Owner | State | Since | Waived until |\n|---|---|---|---|---|",
            open.len()
        );
        for f in &open {
            let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
            let _ = writeln!(
                s,
                "| `{}` | {} | {} | {} | {} |",
                text(&f["id"]),
                text(&f["owner"]),
                text(&f["state"]),
                text(&f["since"]),
                text(&f["waiver"]["expires"])
            );
        }
    }
    if let Some(closed) = report["closed"].as_array() {
        let _ = writeln!(
            s,
            "\n## Closed since {}\n",
            report["base"].as_str().unwrap_or("the base")
        );
        if closed.is_empty() {
            s.push_str("None.\n");
        } else {
            s.push_str("| Finding | How | Allowed |\n|---|---|---|\n");
            for c in closed {
                let _ = writeln!(
                    s,
                    "| `{}` | {} | {} |",
                    c["id"].as_str().unwrap_or(""),
                    c["how"].as_str().unwrap_or(""),
                    if c["allowed"] == true { "yes" } else { "no" }
                );
            }
        }
    }
    s
}

/// Run `seikika assess findings`: exits 1 when a finding closed without a fresh pass.
pub fn findings(o: &Findings) -> ExitCode {
    let (root, m, d) = match crate::report::live(&o.portal, o.fixtures, &o.skip) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let (now, docs) = raised(&m, &root);
    let open: Vec<Value> = now.iter().map(|(id, f)| describe(&m, &d, id, f)).collect();
    let mut report = json!({"open": open});
    let mut refused = 0;
    if let Some(since) = &o.changed_since {
        let before = at_merge_base(&o.portal, since, |path| {
            let m = if path.exists() {
                manifest(path)?
            } else {
                empty()?
            };
            Ok(raised(&m, &portal_dir(path)).0)
        });
        let before = match before {
            Ok(b) => b,
            Err(e) => return fail(format!("base: {e}")),
        };
        let rubric = |name: &str| m.rubrics.iter().find(|r| r.name == name).cloned();
        let exists = |id: &str| d.entities.contains_key(id);
        let closed: Vec<Value> = finding::closures(&before, &now, &docs, &rubric, &exists)
            .into_iter()
            .map(|(id, how): (String, Closure)| {
                refused += usize::from(!how.allowed());
                json!({"id": id, "how": how.name(), "allowed": how.allowed()})
            })
            .collect();
        report["base"] = json!(since);
        report["closed"] = json!(closed);
    }
    if o.output == "json" {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        print!("{}", markdown(&report));
    }
    if refused > 0 {
        eprintln!(
            "error: {refused} finding(s) closed without a fresh pass: re-assess the subject \
             (`seikika assess brief`), or restore the assessment and waive the finding"
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
