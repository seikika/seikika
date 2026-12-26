//! Inputs read directly by the assessment commands, in addition to the connector
//! records used for derivation. The issuing checkout is the only place to resolve
//! citations, package ownership and calibration files. The trusted bundle pins
//! those checks together with the subjects that a reader evaluates.
use super::documents;
use seikika_connect::assessment::checkout_root;
use seikika_model::Manifest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrozenDocuments {
    files: Vec<(String, Value)>,
    quotes: BTreeMap<String, Vec<String>>,
    pub(super) qualified: BTreeMap<String, BTreeSet<String>>,
}

pub(super) fn qualified(
    root: &Path,
    rubric: &seikika_model::manifest::Rubric,
) -> Option<BTreeSet<String>> {
    let parse = |t: &str| serde_norway::from_str::<Value>(t).map_err(|e| e.to_string());
    seikika_connect::calibration::qualified(root, rubric, &parse)
}

/// Capture the same local precedence and package checks used by a live assessment.
pub(crate) fn freeze_documents(root: &Path, m: &Manifest) -> Result<Value, String> {
    let checkout = checkout_root(root);
    let mut files = Vec::new();
    let mut quotes = BTreeMap::new();
    for (path, doc) in documents(root, m, false) {
        let doc = doc.map_err(|why| format!("{path}: {why}"))?;
        if !path.starts_with("package:") {
            // The reserved connector checks quotes after resolving renamed
            // criteria. Use those names in the diagnostics on both sides.
            let rubric = m
                .rubrics
                .iter()
                .find(|r| doc["rubric"] == r.name)
                .ok_or_else(|| format!("{path}: invalid frozen rubric"))?;
            let named = seikika_connect::assessment::canonical(rubric, &doc);
            quotes.insert(
                path.clone(),
                seikika_connect::assessment::quote_problems(&named, &checkout),
            );
        }
        files.push((path, doc));
    }
    let qualified = m
        .rubrics
        .iter()
        .filter_map(|r| qualified(root, r).map(|q| (r.name.clone(), q)))
        .collect();
    let frozen = FrozenDocuments {
        files,
        quotes,
        qualified,
    };
    frozen.validate(m)?;
    serde_json::to_value(frozen).map_err(|e| e.to_string())
}

/// Check every portal's assessment inputs even when the consumer only scores reports.
pub(crate) fn validate_frozen_documents(m: &Manifest, value: &Value) -> Result<(), String> {
    FrozenDocuments::decode(value)?.validate(m)
}

impl FrozenDocuments {
    pub(crate) fn decode(value: &Value) -> Result<Self, String> {
        Self::deserialize(value).map_err(|e| format!("invalid frozen assessment inputs: {e}"))
    }

    fn validate(&self, m: &Manifest) -> Result<(), String> {
        let expected: BTreeSet<_> = m
            .rubrics
            .iter()
            .filter(|r| r.calibration.is_some())
            .map(|r| &r.name)
            .collect();
        if !expected.into_iter().eq(self.qualified.keys()) {
            return Err("frozen assessment calibration roster changed".into());
        }
        let mut keys = BTreeSet::new();
        let mut local = BTreeSet::new();
        for (path, doc) in &self.files {
            let errors = seikika_api::assess::problems(m, doc);
            if !errors.is_empty() {
                return Err(format!("{path}: {}", errors.join("; ")));
            }
            if !keys.insert((doc["rubric"].as_str(), doc["entity"].as_str())) {
                return Err(format!("{path}: duplicate frozen assessment"));
            }
            if path.starts_with("package:") {
                validate_package(m, path, doc)?;
            } else if path.is_empty() || !local.insert(path) {
                return Err("invalid frozen assessment path".into());
            }
        }
        if !local.into_iter().eq(self.quotes.keys()) {
            return Err("incomplete frozen assessment quote checks".into());
        }
        Ok(())
    }

    // The connector's store may predate the files being captured. Even the
    // same document hash can have a different rubric, qualification or quote.
    fn matches_record(&self, path: &str, doc: &Value, due: &[String], actual: &Value) -> bool {
        let mut expected = seikika_connect::assessment::record(doc, None);
        let package = path.starts_with("package:");
        let quotes = if package {
            Vec::new() // Package binding already checked every quote in its own root.
        } else {
            self.quote_problems(path)
        };
        let qualified = if package {
            None
        } else {
            doc["rubric"]
                .as_str()
                .and_then(|r| self.qualified.get(r))
                .map(|ids| ids.contains(expected["assessorId"].as_str().unwrap_or_default()))
        };
        expected["unverifiedQuotes"] = json!(quotes);
        expected["assessorQualified"] = json!(qualified);
        expected["rubricValid"] = json!(true);
        expected["rubricCurrent"] = json!(due.is_empty());
        expected["dueCriteria"] = json!(due);
        // Free-text references in reasons depend on the connector's checkout.
        // Unlike explicit quotes, they have no independent offline check.
        expected.as_object().is_some_and(|fields| {
            fields
                .iter()
                .all(|(key, value)| key == "uncited" || actual[key] == *value)
        }) && actual["rubricHash"] == doc["rubricHash"]
            && actual["contributors"] == doc["contributors"]
    }

    pub(super) fn files(&self) -> Vec<(String, Result<Value, String>)> {
        self.files
            .iter()
            .map(|(path, doc)| (path.clone(), Ok(doc.clone())))
            .collect()
    }

    pub(super) fn quote_problems(&self, path: &str) -> Vec<String> {
        self.quotes
            .get(path)
            .cloned()
            .unwrap_or_else(|| vec!["missing frozen quote check".into()])
    }
}

fn validate_package(m: &Manifest, path: &str, doc: &Value) -> Result<(), String> {
    let invalid = "frozen assessment is outside the opted-in package";
    let (kind, name) = path
        .split_once("/reviews.json#")
        .and_then(|(_, tail)| tail.split_once(':'))
        .ok_or(invalid)?;
    let rubric = doc["rubric"].as_str().ok_or(invalid)?;
    let dir = m
        .review_sources
        .get(&(kind.to_owned(), name.to_owned()))
        .ok_or(invalid)?;
    let pin = seikika_connect::assessment::package::pins(m, kind, name, rubric).ok_or(invalid)?;
    if m.review_sources.get(&("Rubric".into(), rubric.to_owned())) != Some(dir)
        || doc["entity"] != format!("{}:{}/{name}", kind.to_ascii_lowercase(), m.portal.name)
        || doc["subjectHash"] != pin["subjectHash"]
    {
        return Err(invalid.into());
    }
    Ok(())
}

// External assessment directories need not be in the connector's checkout.
// It reads local JSON files only when package reviews have been enabled.
fn separate_inventory(m: &Manifest, path: &str) -> bool {
    Path::new(path).components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::RootDir
        )
    }) || (path.ends_with(".json") && m.review_sources.is_empty())
}

/// A report and its assessment queue cannot disagree about the same review.
/// Check the reserved connector after collection and on replay. User connectors
/// and explicitly skipped or fixture inventories have separate semantics.
pub(crate) fn validate_assessment_records(
    m: &Manifest,
    value: &Value,
    existing: &seikika_store::InputSnapshot,
) -> Result<(), String> {
    use seikika_connect::assessment::{canonical, due_criteria, external_id};
    let frozen = FrozenDocuments::decode(value)?;
    let by_kind = |kind: &str| {
        existing
            .records
            .iter()
            .filter(|r| r.connector == seikika_model::reserved::ASSESSMENTS && r.kind == kind)
            .map(|r| (r.external_id.as_str(), &r.data))
            .collect::<BTreeMap<_, _>>()
    };
    let mut records = by_kind("assessment");
    let mut findings = by_kind("finding");
    for (path, doc) in &frozen.files {
        let id = external_id(doc);
        let Some(actual) = records.remove(id.as_str()) else {
            if separate_inventory(m, path) {
                continue;
            }
            return Err(format!("{path}: missing reserved assessment record"));
        };
        let rubric = m
            .rubrics
            .iter()
            .find(|r| doc["rubric"] == r.name)
            .ok_or("invalid frozen rubric")?;
        let package = path.starts_with("package:");
        let doc = if package {
            doc.clone()
        } else {
            canonical(rubric, doc)
        };
        let due = due_criteria(rubric, &doc);
        let source = actual["path"].as_str();
        for (key, data) in seikika_connect::finding::findings(Some(rubric), &doc, &due, source) {
            if findings.remove(key.as_str()) != Some(&data) {
                return Err(format!("{path}: missing or inconsistent reserved finding"));
            }
        }
        let imported = source.is_some_and(|s| s.starts_with("package:"));
        if !frozen.matches_record(path, &doc, &due, actual)
            || imported != package
            || (package && actual["path"] != *path)
        {
            return Err(format!(
                "{path}: reserved assessment and captured judgment disagree"
            ));
        }
    }
    if let Some((id, _)) = findings.first_key_value() {
        return Err(format!("{id}: unexpected reserved finding"));
    }
    if let Some((id, _)) = records.first_key_value() {
        return Err(format!("{id}: missing captured assessment document"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_connect::assessment::{external_id, record};
    use seikika_store::{InputSnapshot, Record};
    use serde_json::json;

    fn setup() -> (Manifest, Value, InputSnapshot) {
        let m=serde_json::from_value(json!({
            "apiVersion":"seikika.com/v1alpha1",
            "portal":{"name":"demo","owner":"group:team","seikika":"0.1"},
            "rubrics":[{"name":"quality","kind":"Guide","criteria":[{"name":"accurate","question":"Is this accurate?"}]}]
        })).unwrap();
        let doc = json!({
            "apiVersion":"seikika.com/assessment/v1","entity":"guide:a","rubric":"quality",
            "subjectHash":"0123456789ab","assessor":{"kind":"agent","name":"test"},"at":"2026-11-28",
            "verdicts":[{"criterion":"accurate","verdict":"pass","reason":"Example ran."}]
        });
        let mut data = record(&doc, Some("assessments/review.yaml"));
        data["unverifiedQuotes"] = json!([]);
        data["rubricCurrent"] = json!(true);
        data["rubricValid"] = json!(true);
        data["dueCriteria"] = json!([]);
        let inputs = InputSnapshot {
            records: vec![Record {
                connector: seikika_model::reserved::ASSESSMENTS.into(),
                kind: "assessment".into(),
                external_id: external_id(&doc),
                data,
                observed_at: None,
            }],
            ..Default::default()
        };
        let frozen = json!({"files":[["assessments/review.yaml",doc]],"quotes":{"assessments/review.yaml":[]},"qualified":{}});
        (m, frozen, inputs)
    }

    #[test]
    fn reject_drift_between_reserved_records_and_assessment_files() {
        let (m, frozen, mut inputs) = setup();
        validate_assessment_records(&m, &frozen, &inputs).unwrap();
        inputs.records[0].data["subjectHash"] = json!("abcdef012345");
        assert!(validate_assessment_records(&m, &frozen, &inputs).is_err());
        inputs.records.clear();
        assert!(validate_assessment_records(&m, &frozen, &inputs).is_err());
    }

    #[test]
    fn unchanged_judgment_does_not_cover_drift_in_its_supporting_inputs() {
        let (m, mut frozen, mut inputs) = setup();
        let problem = "accurate: notes.md does not contain the quoted text";
        frozen["quotes"]["assessments/review.yaml"] = json!([problem]);
        assert!(validate_assessment_records(&m, &frozen, &inputs).is_err());
        inputs.records[0].data["unverifiedQuotes"] = json!([problem]);
        validate_assessment_records(&m, &frozen, &inputs).unwrap();
        frozen["qualified"]["quality"] = json!([]);
        inputs.records[0].data["assessorQualified"] = json!(true);
        assert!(validate_assessment_records(&m, &frozen, &inputs).is_err());
        inputs.records[0].data["assessorQualified"] = json!(false);
        validate_assessment_records(&m, &frozen, &inputs).unwrap();
        inputs.records[0].data["rubricCurrent"] = json!(false);
        assert!(validate_assessment_records(&m, &frozen, &inputs).is_err());
    }

    #[test]
    fn a_stale_finding_cannot_outlive_a_passing_assessment() {
        let (m, frozen, mut inputs) = setup();
        inputs.records.push(Record {
            connector: seikika_model::reserved::ASSESSMENTS.into(),
            kind: "finding".into(),
            external_id: "finding:quality/guide:a#accurate".into(),
            data: json!({"verdict":"fail"}),
            observed_at: None,
        });
        assert!(validate_assessment_records(&m, &frozen, &inputs).is_err());
    }

    #[test]
    fn document_capture_requires_quote_checks_and_explicit_package_authority() {
        let (m, mut frozen, _) = setup();
        validate_frozen_documents(&m, &frozen).unwrap();
        frozen["quotes"] = json!({});
        assert!(validate_frozen_documents(&m, &frozen).is_err());
        frozen["files"][0][0] = json!("package:invalid/reviews.json#Rubric:quality");
        assert!(validate_frozen_documents(&m, &frozen).is_err());
    }
}
