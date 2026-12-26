//! The `assessments` connector (in-image, stdio): assessment files — agents' judgements of
//! entities against a portal's rubrics (D79; `crates/seikika-model/schema/assessment.schema.json`)
//! — and the findings they raise. The core declares it for every portal as the reserved
//! `seikika-assessments` connector, from the portal's assessment directories
//! (docs/design/reserved-kinds.md). It was part of the workspace connector until
//! docs/design/workspace-debundling.md moved it here.
//!
//! - `assessment`: one per entity and rubric, from the files matching `assessments` globs. With
//!   `assessmentManifest`, each file is validated against the portal's rubrics and says whether
//!   it covers the current rubric (`rubricValid`, `rubricCurrent`, `dueCriteria`) and whether its
//!   assessor is qualified by the rubric's calibration (`assessorQualified`);
//! - `finding`: one per finding an assessment raises.
//!
//! A file that isn't an assessment is logged and skipped. Two files for the same entity and
//! rubric make one record that fails and is not current.
//!
//! `SEIKIKA_CONNECTOR_CONFIG`: `{"root"?: ".", "exclude"?: [glob], "assessments"?: [glob],
//! "assessmentManifest"?: path}`.

use regex::Regex;
use seikika_connect::facts::config;
use seikika_connect::files;
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Records as `(external id, record)`.
type Records = Vec<(String, Value)>;
/// Assessment records and the finding records they raise.
type AssessmentRecords = (Records, Records);

struct Assessments {
    root: PathBuf,
    /// Paths never read, whatever globs match them.
    exclude: Vec<Regex>,
    /// Assessment files.
    assessments: Vec<Regex>,
    /// The portal whose rubrics the files are checked against, relative to `root`.
    assessment_manifest: Option<PathBuf>,
    /// Where the paths an assessment quotes and cites start: the portal's checkout, as for
    /// `seikika assess check`, whichever directory the connector runs in.
    checkout: PathBuf,
}

impl Assessments {
    fn from_env() -> Result<Self, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        Self::from_config(&cfg)
    }

    fn from_config(cfg: &Value) -> Result<Self, String> {
        let root = PathBuf::from(cfg["root"].as_str().unwrap_or("."));
        let base = root.canonicalize().ok();
        let globs = |key: &str| config::globs(cfg, key, base.as_deref());
        let assessment_manifest = cfg["assessmentManifest"].as_str().map(PathBuf::from);
        let checkout = match &assessment_manifest {
            Some(portal) => seikika_connect::assessment::checkout_root(&root.join(portal)),
            None => base.clone().unwrap_or_else(|| root.clone()),
        };
        Ok(Assessments {
            checkout,
            root,
            exclude: globs("exclude")?,
            assessments: globs("assessments")?,
            assessment_manifest,
        })
    }

    /// A path under `root` as a path from the checkout, where citations start.
    fn checkout_path(&self, path: &str) -> String {
        self.root
            .canonicalize()
            .ok()
            .and_then(|root| {
                let path = root.join(path);
                Some(
                    path.strip_prefix(&self.checkout)
                        .ok()?
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .unwrap_or_else(|| path.to_owned())
    }

    /// Relative paths of every file under the root, less `exclude`.
    fn walk(&self) -> Vec<String> {
        let mut paths = files::walk(&self.root);
        paths.retain(|p| !Self::matches(&self.exclude, p));
        paths
    }

    fn matches(set: &[Regex], path: &str) -> bool {
        config::matches(set, path)
    }

    fn resync(&self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        let kinds: Vec<&str> = cmd["kinds"]
            .as_array()
            .map(|k| k.iter().filter_map(Value::as_str).collect())
            .unwrap_or_else(|| vec!["assessment", "finding"]);
        self.emit_assessments(&self.walk(), &kinds, out)
    }

    fn refresh(&self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        let requested_kind = cmd["kind"].as_str();
        let mut wanted = BTreeSet::new();
        for id in cmd["external_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let kind = id.split(':').next().unwrap_or("record");
            match requested_kind {
                Some(k) if k != kind => out.not_found(k, id),
                _ if kind == "assessment" || kind == "finding" => {
                    wanted.insert(id);
                }
                _ => out.not_found(kind, id),
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let (records, findings) = self.assessment_records(&self.walk(), out)?;
        let found = records.into_iter().map(|r| ("assessment", r));
        for (kind, (id, data)) in found.chain(findings.into_iter().map(|f| ("finding", f))) {
            if wanted.remove(id.as_str()) {
                out.record(kind, &id, data);
            }
        }
        for id in wanted {
            let kind = id.split(':').next().unwrap_or("assessment");
            out.not_found(kind, id);
        }
        Ok(())
    }

    /// `assessment` records; files that aren't assessments are logged and skipped.
    fn emit_assessments(
        &self,
        paths: &[String],
        kinds: &[&str],
        out: &mut Out,
    ) -> Result<(), String> {
        let wanted = |k: &str| kinds.contains(&k);
        if !(wanted("assessment") || wanted("finding")) || self.assessments.is_empty() {
            return Ok(());
        }
        let (records, findings) = self.assessment_records(paths, out)?;
        if wanted("assessment") {
            for (id, data) in records {
                out.record("assessment", &id, data);
            }
            out.snapshot_complete("assessment");
        }
        if wanted("finding") {
            for (id, data) in findings {
                out.record("finding", &id, data);
            }
            out.snapshot_complete("finding");
        }
        Ok(())
    }

    fn assessment_records(
        &self,
        paths: &[String],
        out: &mut Out,
    ) -> Result<AssessmentRecords, String> {
        let manifest = self.manifest()?;
        let trusted = manifest
            .as_ref()
            .is_some_and(|m| !m.review_sources.is_empty());
        // Which assessors each calibrated rubric qualifies, from its cases and runs.
        let portal_dir = self.assessment_manifest.as_ref().map(|p| {
            let p = self.root.join(p);
            if p.is_dir() {
                p
            } else {
                p.parent().map(Path::to_path_buf).unwrap_or(p)
            }
        });
        let parse = |t: &str| serde_norway::from_str::<Value>(t).map_err(|e| e.to_string());
        let qualified: BTreeMap<String, BTreeSet<String>> = manifest
            .iter()
            .zip(&portal_dir)
            .flat_map(|(m, dir)| {
                m.rubrics.iter().filter_map(|r| {
                    let ids = seikika_connect::calibration::qualified(dir, r, &parse)?;
                    Some((r.name.clone(), ids))
                })
            })
            .collect();
        let mut records = std::collections::BTreeMap::<String, Value>::new();
        let mut findings = std::collections::BTreeMap::<String, Value>::new();
        for rel in paths.iter().filter(|p| {
            Self::matches(&self.assessments, p)
                || (trusted
                    && p.strip_suffix(".json").is_some_and(|base| {
                        Self::matches(&self.assessments, &format!("{base}.yaml"))
                    }))
        }) {
            match self.assessment(rel, manifest.as_ref(), out) {
                Ok((id, mut data, raised)) => {
                    findings.extend(raised);
                    if let Some(ids) = data["rubric"].as_str().and_then(|r| qualified.get(r)) {
                        let who = data["assessorId"].as_str().unwrap_or_default();
                        data["assessorQualified"] = json!(ids.contains(who));
                    }
                    if let Some(previous) = records.get_mut(&id) {
                        out.log("warn", &format!("{rel}: duplicate {id}"));
                        previous["rubricCurrent"] = json!(false);
                        previous["rubricValid"] = json!(false);
                        let findings = previous["failing"]
                            .as_array_mut()
                            .expect("assessment findings");
                        for finding in data["failing"].as_array().into_iter().flatten() {
                            if !findings.contains(finding) {
                                findings.push(finding.clone());
                            }
                        }
                        if !findings.is_empty() {
                            previous["verdict"] = json!("fail");
                        }
                    } else {
                        records.insert(id, data);
                    }
                }
                Err(e) if trusted => {
                    return Err(format!("{rel}: {e}"));
                }
                Err(e) => out.log("warn", &format!("{rel}: {e}")),
            }
        }
        Self::include_reviews(manifest.as_ref(), &mut records, &mut findings)?;
        let mut records: Vec<_> = records.into_iter().collect();
        seikika_connect::assessment::link_reviews_at(&mut records, &|path| {
            self.checkout_path(path)
        });
        Ok((records, findings.into_iter().collect()))
    }

    fn manifest(&self) -> Result<Option<seikika_model::Manifest>, String> {
        self.assessment_manifest
            .as_ref()
            .map(|path| {
                let src =
                    seikika_model::load::load(&self.root.join(path)).map_err(|e| e.to_string())?;
                let (manifest, diagnostics) = seikika_model::validate_source(&src);
                match manifest {
                    Some(manifest) if diagnostics.is_empty() => Ok(manifest),
                    _ => Err(format!(
                        "invalid assessment manifest {}: {diagnostics:?}",
                        path.display()
                    )),
                }
            })
            .transpose()
    }

    fn include_reviews(
        manifest: Option<&seikika_model::Manifest>,
        records: &mut BTreeMap<String, Value>,
        findings: &mut BTreeMap<String, Value>,
    ) -> Result<(), String> {
        if let Some(m) = manifest {
            use seikika_connect::assessment::{external_id, package, record_in};
            for review in package::reviews(m)? {
                let id = external_id(&review.document);
                if records.contains_key(&id) {
                    continue;
                }
                let doc = &review.document;
                let rubric = m.rubrics.iter().find(|r| doc["rubric"] == r.name);
                let mut record = record_in(doc, Some(&review.source), Some(&review.root));
                record["rubricValid"] = json!(true);
                record["rubricCurrent"] = json!(true);
                record["dueCriteria"] = json!([]);
                findings.extend(seikika_connect::finding::findings(
                    rubric,
                    doc,
                    &[],
                    Some(&review.source),
                ));
                records.insert(id, record);
            }
        }
        Ok(())
    }

    /// One assessment file as `(external id, record, findings)`.
    fn assessment(
        &self,
        rel: &str,
        manifest: Option<&seikika_model::Manifest>,
        out: &mut Out,
    ) -> Result<(String, Value, Records), String> {
        use seikika_connect::assessment::{
            canonical, due_criteria, external_id, record_in, rubric_problems, schema_problems,
        };

        let text = std::fs::read_to_string(self.root.join(rel)).map_err(|e| e.to_string())?;
        let mut doc: Value = serde_norway::from_str(&text).map_err(|e| e.to_string())?;
        let mut metadata = None;
        let mut rubric = None;
        if let Some(manifest) = manifest {
            let errors = schema_problems(&doc);
            if !errors.is_empty() {
                return Err(errors.join("; "));
            }
            let mut mismatches = rubric_problems(manifest, &doc);
            mismatches.extend(seikika_connect::finding::problems(&doc));
            let valid = mismatches.is_empty();
            if !valid {
                out.log("warn", &format!("{rel}: {}", mismatches.join("; ")));
            }
            // A rubric is current for an assessment when no criterion is due; a revisioned
            // rubric's verdicts are named as the rubric names its criteria now.
            rubric = manifest
                .rubrics
                .iter()
                .find(|r| doc["rubric"] == r.name.as_str());
            let due = match rubric {
                Some(r) => {
                    doc = canonical(r, &doc);
                    due_criteria(r, &doc)
                }
                None => Vec::new(),
            };
            metadata = Some((valid, valid && due.is_empty(), due));
        } else if !doc["entity"].is_string() || !doc["rubric"].is_string() {
            return Err("not an assessment (needs entity and rubric)".into());
        }
        let mut record = record_in(&doc, Some(rel), Some(&self.checkout));
        let due = metadata.as_ref().map(|m| m.2.clone()).unwrap_or_default();
        let raised = seikika_connect::finding::findings(rubric, &doc, &due, Some(rel));
        if let Some((valid, current, due)) = metadata {
            record["rubricValid"] = json!(valid);
            record["rubricCurrent"] = json!(current);
            record["dueCriteria"] = json!(due);
        }
        Ok((external_id(&doc), record, raised))
    }
}

impl Source for Assessments {
    fn name(&self) -> &str {
        "assessments"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        let kinds: &[&str] = if self.assessments.is_empty() {
            &[]
        } else {
            &["assessment", "finding"]
        };
        let refresh: serde_json::Map<String, Value> = kinds
            .iter()
            .map(|k| (k.to_string(), json!(["external_ids"])))
            .collect();
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        match cmd["command"].as_str() {
            Some("resync") => self.resync(cmd, out),
            Some("refresh") => self.refresh(cmd, out),
            other => Err(format!("unsupported command {other:?}")),
        }
    }
}

#[tokio::main]
async fn main() {
    match Assessments::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-assessments: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Assessments;
    use seikika_connect::sdk::Source;
    use serde_json::json;

    #[test]
    fn capabilities_need_assessment_globs() {
        let none = Assessments::from_config(&json!({})).unwrap();
        assert_eq!(none.capabilities()["resync"], json!([]));
        let some = Assessments::from_config(&json!({"assessments": ["a/**/*.yaml"]})).unwrap();
        assert_eq!(
            some.capabilities()["resync"],
            json!(["assessment", "finding"])
        );
    }

    #[test]
    fn only_the_files_the_globs_name_are_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/skip")).unwrap();
        std::fs::write(dir.path().join("a/one.yaml"), "entity: crate:x\n").unwrap();
        std::fs::write(dir.path().join("a/skip/two.yaml"), "entity: crate:y\n").unwrap();
        let src = Assessments::from_config(&json!({
            "root": dir.path(), "assessments": ["a/**/*.yaml"], "exclude": ["a/skip/**"]}))
        .unwrap();
        let paths: Vec<String> = src
            .walk()
            .into_iter()
            .filter(|p| Assessments::matches(&src.assessments, p))
            .collect();
        assert_eq!(paths, ["a/one.yaml"]);
    }
}
