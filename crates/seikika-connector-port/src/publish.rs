//! Publish Seikika's independent assessments as ordinary Port entities.

use crate::client::PortApi;
use reqwest::Method;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

pub const BLUEPRINT: &str = "seikikaAssessment";
const CARDS: &[(&str, &str)] = &[
    ("port-action-implementation", "portaction"),
    ("port-blueprint-implementation", "portblueprint"),
    ("port-entity-implementation", "portentity"),
    ("port-scorecard-implementation", "portscorecard"),
];

pub fn prepare(report: &Value, installation: &str, applying: bool) -> Result<Vec<Value>, String> {
    if report["format"] != "seikika-report/v1" {
        return Err("expected seikika report -o json (seikika-report/v1)".into());
    }
    if applying
        && (report["fixtures"] != false
            || report["skippedConnectors"]
                .as_array()
                .is_none_or(|v| !v.is_empty()))
    {
        return Err("publishing requires a live report with every connector included".into());
    }
    let snapshot = report["snapshot"]
        .as_str()
        .ok_or("report has no snapshot")?;
    let portal = report["portal"]
        .as_str()
        .ok_or("report has no portal name")?;
    let scores = report["scores"].as_object().ok_or("report has no scores")?;
    let mut rows = Vec::new();
    for (card, kind) in CARDS {
        let Some(observations) = scores.get(*card) else {
            continue;
        };
        for (subject, score) in observations.as_object().ok_or("invalid score map")? {
            let Some((account, _)) = subject
                .strip_prefix(&format!("{kind}:"))
                .and_then(|id| id.split_once('/'))
            else {
                return Err("scorecard contains an unexpected subject ID".into());
            };
            let level = score["level"].as_str().ok_or("score has no level")?;
            if account != installation || level == "skipped" {
                continue;
            }
            let identifier: String = Sha256::digest(json!([portal, card, subject]).to_string())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            let rules: Map<String, Value> = score["rules"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, value)| {
                    let result = value.as_str().ok_or("invalid score rule result")?;
                    Ok((key.clone(), json!(result)))
                })
                .collect::<Result<_, &str>>()?;
            let title = format!("{card}: {subject}")
                .chars()
                .take(100)
                .collect::<String>();
            rows.push(json!({
                "identifier": format!("seikika-{identifier}"), "title": title,
                "properties": {"portal": portal, "installation": account, "subject": subject,
                    "scorecard": card, "level": level, "snapshot": snapshot, "rules": rules},
            }));
        }
    }
    if rows.is_empty() {
        return Err("report has no in-scope Port scores for this installation".into());
    }
    Ok(rows)
}

pub async fn apply(api: &mut PortApi, rows: &[Value]) -> Result<(), String> {
    // Require an operator-provisioned destination with the expected schema before any writes.
    let body = api
        .request(
            Method::GET,
            &["blueprints", BLUEPRINT],
            &[],
            None,
            "get assessment blueprint",
            true,
        )
        .await
        .map_err(|e| e.message)?;
    let blueprint = &body["blueprint"];
    let schema = &blueprint["schema"]["properties"];
    if blueprint["identifier"] != BLUEPRINT
        || schema["rules"]["type"] != "object"
        || [
            "portal",
            "installation",
            "subject",
            "scorecard",
            "level",
            "snapshot",
        ]
        .iter()
        .any(|name| schema[*name]["type"] != "string")
    {
        return Err("Port assessment blueprint is missing or its property types differ".into());
    }
    for (index, row) in rows.iter().enumerate() {
        let answer = api
            .request(
                Method::POST,
                &["blueprints", BLUEPRINT, "entities"],
                &[("upsert", "true")],
                Some(row),
                "upsert assessment",
                false,
            )
            .await
            .map_err(|e| {
                format!(
                    "{}; {index} assessment rows confirmed, rerun the same report to resume",
                    e.message
                )
            })?;
        if answer["entity"]["identifier"] != row["identifier"] {
            return Err(format!(
                "Port returned a different assessment identity after {index} confirmed rows"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_filters_installations_and_drops_evidence() {
        let report = json!({"format":"seikika-report/v1","fixtures":false,"skippedConnectors":[],"portal":"federation","snapshot":"12",
            "scores":{"port-scorecard-implementation":{
                "portscorecard:acme/service/ready":{"level":"bronze","rules":{"described":"fail"},"evidence":{"private":"keep in Seikika"}},
                "portscorecard:globex/service/ready":{"level":"gold","rules":{"described":"pass"}},
                "portscorecard:acme/service/ignored":{"level":"skipped"}
            },"another-card":{"some:id":{"level":"gold"}}}});
        let rows = prepare(&report, "acme", true).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["properties"]["rules"], json!({"described":"fail"}));
        assert!(!rows[0].to_string().contains("keep in Seikika"));
        let mut new_report = report;
        new_report["snapshot"] = json!("13");
        assert_eq!(
            rows[0]["identifier"],
            prepare(&new_report, "acme", true).unwrap()[0]["identifier"]
        );
        new_report["fixtures"] = json!(true);
        assert!(prepare(&new_report, "acme", true).is_err());
        assert!(prepare(&new_report, "acme", false).is_ok());
        new_report["fixtures"] = json!(false);
        new_report["skippedConnectors"] = json!(["globex"]);
        assert!(prepare(&new_report, "acme", true).is_err());
    }
}
