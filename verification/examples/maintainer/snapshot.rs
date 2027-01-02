//! Preserve every native outcome. Presentation never changes the ratchet or grants approval.
use super::{Result, Value, json, text};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

type Key = (String, String, String);
type Rows = BTreeMap<Key, (String, Value)>;

fn read(file: &Path) -> Result<Value> {
    let mut data: Value = serde_json::from_slice(&fs::read(file)?)?;
    if data.get("format").is_none()
        && data["portalName"] == "seikika"
        && data["publication"]["portal"] == "seikika"
    {
        // A web publication has scores but lacks native coverage and revision metadata.
        // Never fill in a source revision from the machine reading it.
        data["coverage"] = json!({});
        data["skippedConnectors"] = Value::Null;
        data["sourceRevision"] = Value::Null;
        return Ok(data);
    }
    if data["format"] != "seikika-report/v1" || data["portal"] != "seikika" {
        return Err("expected the maintainer portal report".into());
    }
    // Native v1 omits the field when there are no inventory measurements.
    // An empty inventory is limited coverage, while a malformed field is an error.
    if data.get("coverage").is_none() {
        data["coverage"] = json!({});
    }
    Ok(data)
}

fn rows(report: &Value) -> Result<Rows> {
    let mut rows = Rows::new();
    for (card, subjects) in report["scores"].as_object().ok_or("no native scores")? {
        for (subject, score) in subjects.as_object().ok_or("invalid subjects")? {
            if score["level"] == "skipped" && score.get("rules").is_none() {
                rows.insert(
                    (card.clone(), subject.clone(), String::new()),
                    ("skipped".into(), Value::Null),
                );
                continue;
            }
            let rules = score["rules"].as_object().ok_or("missing rule outcomes")?;
            if rules.is_empty() {
                return Err("empty rule outcomes".into());
            }
            for (rule, state) in rules {
                if !matches!(
                    state.as_str(),
                    Some("pass" | "fail" | "unknown" | "waived" | "skipped")
                ) {
                    return Err(format!("unrecognized outcome {state}").into());
                }
                rows.insert(
                    (card.clone(), subject.clone(), rule.clone()),
                    (
                        state.as_str().unwrap().into(),
                        score["evidence"][rule].clone(),
                    ),
                );
            }
        }
    }
    if rows.is_empty() {
        return Err("empty report".into());
    }
    Ok(rows)
}

fn classify(card: &str, rule: &str, proof: &Value) -> &'static str {
    if card == "maintainer-repo" && rule.starts_with("constituents-at-least-") {
        return "rollups";
    }
    // Explicit review dependencies only. A stale review can still have an open finding.
    if (card.starts_with("review-") || card.ends_with("-review") || card == "release-security")
        && matches!(
            rule,
            "current-review"
                | "risks-addressed"
                | "assessed"
                | "no-doubts"
                | "passes-review"
                | "release-review"
                | "no-gaps"
        )
        && proof.as_array().is_some_and(|v| {
            !v.is_empty()
                && v.iter().all(|x| {
                    x.as_str().is_some_and(|s| {
                        matches!(
                            s,
                            "review stale"
                                | "no current review"
                                | "cannot establish gaps from a stale review"
                                | "no current assessment"
                                | "the crate sources or rubric changed since assessment"
                                | "the page or the rubric changed since the review"
                        ) || s.ends_with(" assessment: stale")
                            || s.ends_with(" assessment: missing")
                            || s.starts_with("not assessed against ")
                            || s.ends_with(": stale")
                            || s.ends_with(": missing")
                    })
                })
        })
    {
        return "reviewDue";
    }
    "findings"
}

fn changes(now: &Rows, was: &Rows, comparing: bool) -> Value {
    let mut groups: BTreeMap<(&str, &str), Vec<Value>> = BTreeMap::new();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (key @ (card, subject, rule), (state, evidence)) in now {
        *counts.entry(state).or_default() += 1;
        let prior = was.get(key);
        if prior == now.get(key) {
            continue;
        }
        let old = prior.map(|x| x.0.as_str());
        let bucket = match state.as_str() {
            "fail" => match (classify(card, rule, evidence), old) {
                ("findings", Some("fail")) => "changedEvidence",
                ("findings", Some("pass")) => "regressions",
                ("findings", _) if comparing => "firstObserved",
                (group, _) => group,
            },
            "pass" if old == Some("fail") => "nowPassing",
            "pass" => continue,
            "unknown" => "unknown",
            "waived" => "waived",
            _ => "skipped",
        };
        groups.entry((bucket, subject)).or_default().push(json!({
            "card":card,"rule":rule,"before":old,"state":state,"evidence":evidence,
            "previousEvidence":prior.map(|x|&x.1)
        }));
    }
    for ((card, subject, rule), (state, evidence)) in
        was.iter().filter(|(k, _)| !now.contains_key(*k))
    {
        groups.entry(("absent", subject)).or_default().push(json!({
            "card":card,"rule":rule,"before":state,"previousEvidence":evidence
        }));
    }
    let mut by_class: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for ((bucket, subject), signals) in groups {
        by_class
            .entry(bucket)
            .or_default()
            .push(json!({"subject":subject,"signals":signals}));
    }
    let signals: BTreeMap<_, usize> = by_class
        .iter()
        .map(|(k, v)| {
            (
                *k,
                v.iter()
                    .map(|entry| entry["signals"].as_array().unwrap().len())
                    .sum(),
            )
        })
        .collect();
    json!({"outcomes":counts,"groups":by_class,"signals":signals})
}

// Compare population and levels only. Missing data cannot close an existing issue.
fn reconcile(report: &Value, baseline: &Value) -> Result<Vec<Value>> {
    fn levels(r: &Value) -> Result<BTreeMap<(&str, &str), &str>> {
        let mut out = BTreeMap::new();
        for (card, subjects) in r.as_object().ok_or("missing baseline results")? {
            for (key, v) in subjects.as_object().ok_or("missing baseline subjects")? {
                out.insert(
                    (card.as_str(), key.as_str()),
                    v["level"].as_str().ok_or("missing level")?,
                );
            }
        }
        if out.is_empty() {
            return Err("empty results".into());
        }
        Ok(out)
    }
    let before = levels(&baseline["results"])?;
    let after = levels(&report["scores"])?;
    Ok(before.keys()
       .filter(|key|before.get(key)!=after.get(key))
       .map(|key|json!({"card":key.0,"subject":key.1,"recorded":before.get(key),"observed":after.get(key)})).collect())
}

pub fn render(
    current: &Path,
    previous: Option<&Path>,
    baseline: Option<&Path>,
) -> Result<(Value, String)> {
    let now = read(current)?;
    let prior = previous.map(read).transpose()?;
    if prior
        .as_ref()
        .is_some_and(|r| r["format"] != now["format"] || r["fixtures"] != now["fixtures"])
    {
        return Err("compare like report formats and fixture modes".into());
    }
    let mut summary = changes(
        &rows(&now)?,
        &prior.as_ref().map(rows).transpose()?.unwrap_or_default(),
        previous.is_some(),
    );
    let mut md = String::from(
        "# Maintainer evidence\n\nAdvisory only. The CI ratchet decides whether to merge.\n\n",
    );
    let mut incomplete = false;
    for (label, data) in [("Current", Some(&now)), ("Previous", prior.as_ref())] {
        if let Some(r) = data {
            if r["skippedConnectors"].is_null() && r["portalName"] == "seikika" {
                incomplete = true;
                writeln!(
                    md,
                    "{label} web publication · revision and connector coverage unavailable.\n"
                )?;
                summary[label.to_lowercase()] =
                    json!({"revision":null,"coverage":null,"skippedConnectors":null});
                continue;
            }
            let revision = r["sourceRevision"].as_str().unwrap_or("unknown");
            let skipped = r["skippedConnectors"]
                .as_array()
                .ok_or("missing connector coverage")?;
            let coverage = r["coverage"].as_object().ok_or("missing coverage")?;
            let partial = coverage
                .values()
                .filter(|v| v["status"] != "complete")
                .count();
            incomplete |=
                partial > 0 || !skipped.is_empty() || coverage.is_empty() || revision == "unknown";
            writeln!(
                md,
                "{label} revision {} · {} skipped connectors · {partial} incomplete inventories\n",
                text(revision),
                skipped.len()
            )?;
            summary[label.to_lowercase()] =
                json!({"revision":revision,"coverage":coverage,"skippedConnectors":skipped});
        }
    }
    if incomplete || summary["outcomes"]["unknown"].as_u64().unwrap_or(0) > 0 {
        md.push_str("**Limited coverage.** Missing observations do not establish a repair.\n\n");
    }
    if let Some(file) = baseline {
        let drift = reconcile(&now, &read(file)?)?;
        let missing = drift.iter().filter(|x| x["observed"].is_null()).count();
        let skipped = drift.iter().filter(|x| x["observed"] == "skipped").count();
        let changed = drift.len() - missing - skipped;
        summary["reconciliationCounts"] =
            json!({"missing":missing,"skipped":skipped,"changed":changed});
        writeln!(
            md,
            "## Recorded subjects\n\n{changed} changed levels · {missing} missing · {skipped} newly skipped\n"
        )?;
        for row in drift
            .iter()
            .filter(|x| !x["observed"].is_null() && x["observed"] != "skipped")
            .take(12)
        {
            let card = row["card"].as_str().unwrap();
            let subject = row["subject"].as_str().unwrap();
            let score = &now["scores"][card][subject];
            let failed = score["rules"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, state)| **state == "fail")
                .map(|(rule, _)| format!("{} {}", rule, score["evidence"][rule]))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(
                md,
                "- **{}** · {} · {} → {} · {}",
                text(subject),
                text(card),
                text(row["recorded"].as_str().unwrap()),
                text(row["observed"].as_str().unwrap()),
                text(&failed.chars().take(240).collect::<String>())
            )?;
        }
        md.push_str("\nUp to 12 changed levels shown. The native CI verdict handles new subjects and compact baselines. Remaining sections describe the entire current snapshot.\n\n");
        summary["inventoryDrift"] = json!(drift);
        summary["reconciliationScope"] = json!("explicitly recorded subjects only");
    }
    summary["type"] = json!(if previous.is_some() {
        "delta"
    } else {
        "snapshot"
    });
    if previous.is_some() {
        writeln!(md, "Changed signals by category · {}\n", summary["signals"])?;
    }
    writeln!(
        md,
        "Entire current snapshot · rule outcomes plus skipped subjects · {}\n",
        summary["outcomes"]
    )?;
    md.push_str(if previous.is_some() {
        "Changed evidence grouped by subject.\n"
    } else {
        "Current evidence grouped by subject.\n"
    });
    for (key, title) in [
        ("regressions", "Previously passing, now failing"),
        ("firstObserved", "Failing without a prior pass or failure"),
        ("findings", "Findings"),
        ("changedEvidence", "Still failing with changed evidence"),
        ("reviewDue", "Evidence to revisit"),
        ("rollups", "Repository effects"),
        ("absent", "Removed from observation"),
        ("unknown", "Unknown"),
        ("skipped", "Skipped"),
        ("waived", "Waived"),
        ("nowPassing", "Now passing"),
    ] {
        let Some(entries) = summary["groups"][key].as_array() else {
            continue;
        };
        writeln!(md, "\n## {title} · {} subjects\n", entries.len())?;
        for entry in entries.iter().take(6) {
            let signals = entry["signals"].as_array().unwrap();
            let first = &signals[0];
            let evidence = first.get("evidence").unwrap_or(&first["previousEvidence"]);
            let sample: String = evidence.to_string().chars().take(200).collect();
            writeln!(
                md,
                "- **{}** · {} / {} · {} ({} signals)",
                text(entry["subject"].as_str().unwrap()),
                text(first["card"].as_str().unwrap()),
                text(first["rule"].as_str().unwrap()),
                text(&sample),
                signals.len()
            )?;
        }
    }
    md.push_str("\nUp to six subjects per section. See report.json for all outcomes that require attention.\n");
    Ok((summary, md))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(rules: Value, proof: Value) -> Rows {
        rows(&json!({"scores":{"review-crate":{"model":{"rules":rules,"evidence":proof}}}}))
            .unwrap()
    }

    #[test]
    fn stale_approval_does_not_hide_an_open_finding() {
        assert_eq!(
            classify(
                "review-page",
                "passes-review",
                &json!(["no current review"])
            ),
            "reviewDue"
        );
        assert_eq!(
            classify(
                "review-skill",
                "no-gaps",
                &json!(["cannot establish gaps from a stale review"])
            ),
            "reviewDue"
        );
        assert_eq!(
            classify(
                "release-security",
                "release-review",
                &json!(["review stale", "risk-coverage"])
            ),
            "findings"
        );
        let current = sample(
            json!({"current-review":"fail","no-open-findings":"fail","risks-addressed":"fail"}),
            json!({"current-review":["review stale"],"no-open-findings":["review stale"],"risks-addressed":["review stale","unresolved risk"]}),
        );
        assert_eq!(
            changes(&current, &Rows::new(), false)["signals"],
            json!({"reviewDue":1,"findings":2})
        );
    }

    #[test]
    fn distinguish_failure_from_a_change_of_evidence() {
        let old = sample(
            json!({"a":"pass","b":"fail","c":"fail","d":"fail","e":"fail","f":"fail","g":"fail"}),
            json!({}),
        );
        let current = sample(
            json!({"a":"fail","b":"fail","c":"unknown","d":"waived","e":"skipped","g":"pass","h":"fail"}),
            json!({"b":["changed"]}),
        );
        assert_eq!(
            changes(&current, &old, true)["signals"],
            json!({"regressions":1,"changedEvidence":1,"absent":1,"unknown":1,"waived":1,"skipped":1,"nowPassing":1,"firstObserved":1})
        );
    }

    #[test]
    fn compact_baseline_makes_no_assertion_about_omitted_subjects() {
        let before = json!({"results":{"review":{"a":{"level":"bronze"},"b":{"level":"none"}}}});
        let now = json!({"scores":{"review":{"a":{"level":"bronze"},"c":{"level":"skipped"},"d":{"level":"gold"}}}});
        let drift = reconcile(&now, &before).unwrap();
        assert_eq!(drift.len(), 1);
        assert_eq!(drift[0]["subject"], "b");
        assert!(drift[0]["observed"].is_null());
    }

    #[test]
    fn omitted_native_coverage_is_limited_and_malformed_coverage_is_rejected() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut report = json!({
            "format":"seikika-report/v1", "portal":"seikika",
            "sourceRevision":"abc", "skippedConnectors":[],
            "scores":{"model":{"lock":{"rules":{"has-id":"pass"}}}}
        });
        fs::write(tmp.path(), report.to_string()).unwrap();
        let (summary, md) = render(tmp.path(), None, None).unwrap();
        assert_eq!(summary["current"]["coverage"], json!({}));
        assert!(md.contains("Limited coverage"));

        report["coverage"] = json!([]);
        fs::write(tmp.path(), report.to_string()).unwrap();
        assert!(render(tmp.path(), None, None).is_err());
    }

    #[test]
    fn empty_or_unrecognized_observations_are_errors() {
        for rules in [json!({}), json!({"one":"unrecognized"})] {
            assert!(rows(&json!({"scores":{"a":{"b":{"rules":rules}}}})).is_err());
        }
        assert!(rows(&json!({"scores":{}})).is_err());
    }
}
