//! Scoped assessment work from the same snapshot as the validation check.

use super::{
    AssessmentFile, Check, LocalAssessments, assess, entity_body, status, version_changes,
};
use seikika_derive::{CampaignEntity, CampaignProgress, Derived, Entity};
use seikika_model::{Manifest, manifest::Rubric};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub(super) struct Scope<'a> {
    options: &'a Check,
    manifest: &'a Manifest,
    campaign: Option<&'a CampaignProgress>,
    pub(super) matched: BTreeSet<&'a str>,
}

impl<'a> Scope<'a> {
    pub(super) fn new(options: &'a Check, m: &'a Manifest, d: &'a Derived) -> Result<Self, String> {
        if let Some(name) = &options.rubric
            && !m.rubrics.iter().any(|r| &r.name == name)
        {
            return Err(format!("no rubric {name}"));
        }
        let campaign = options
            .campaign
            .as_ref()
            .map(|name| {
                d.campaigns
                    .get(name)
                    .ok_or_else(|| format!("no campaign {name}"))
            })
            .transpose()?;
        Ok(Self {
            options,
            manifest: m,
            campaign,
            matched: BTreeSet::new(),
        })
    }

    pub(super) fn rubric(&self, rubric: &Rubric) -> bool {
        self.options
            .rubric
            .as_ref()
            .is_none_or(|r| r == &rubric.name)
    }

    pub(super) fn includes(&self, id: &str) -> bool {
        (self.options.entities.is_empty() || self.options.entities.iter().any(|e| e == id))
            && self.campaign.is_none_or(|c| c.entities.contains_key(id))
    }

    fn campaign_row(&self, id: &str) -> Option<&CampaignEntity> {
        self.campaign.and_then(|c| c.entities.get(id))
    }

    pub(super) fn check_matches(&self) -> Result<(), String> {
        for id in &self.options.entities {
            if !self.matched.contains(id.as_str()) {
                return Err(format!("no assessment subject {id} in the selected scope"));
            }
        }
        Ok(())
    }

    fn progress(&self, unmatched: usize) -> Option<(Value, bool)> {
        let campaign = self.campaign?;
        let meeting = self
            .matched
            .iter()
            .copied()
            .filter(|id| campaign.entities.get(*id).is_some_and(|row| row.meeting));
        let meeting_count = meeting.clone().count();
        let below_meets = self.matched.len() - meeting_count;
        let empty_scope = self.matched.is_empty() && unmatched == 0;
        let scope_meets = !empty_scope && below_meets == 0 && unmatched == 0;
        let mut progress = json!({
            "selected": {
                "inScope": self.matched.len(),
                "meeting": meeting_count,
            },
            "overall": {
                "inScope": campaign.in_scope,
                "meeting": campaign.meeting,
            },
        });
        if !self.options.entities.is_empty() {
            progress["selected"]["meetingEntities"] = json!(meeting.collect::<Vec<_>>());
        }
        if self.options.require_meets {
            progress["meetsGate"] = json!({
                "passed": scope_meets,
                "emptyScope": empty_scope,
                "belowMeets": below_meets,
                "unmatched": unmatched,
            });
        }
        Some((progress, scope_meets))
    }
}

struct ReviewRouting<'a> {
    is_review: bool,
    author: Option<&'a str>,
    needed: bool,
    self_review: bool,
    wrong_reviewer: bool,
    replacement_reviewer: bool,
    missing_citations: bool,
    citation_only: bool,
}

impl<'a> ReviewRouting<'a> {
    fn new(
        entity: &'a Entity,
        rubric: &Rubric,
        doc: Option<&Value>,
        reviewer: Option<&str>,
        verdict: Option<&str>,
    ) -> Self {
        let is_review = entity.kind == "Assessment" && rubric.name == "assessment-quality";
        let author = entity
            .fields
            .get("assessorName")
            .and_then(Value::as_str)
            .filter(|name| !name.trim().is_empty());
        let assessed_by = doc.and_then(|doc| doc["assessor"]["name"].as_str());
        let participants = seikika_connect::assessment::participants;
        let authors = participants(author, entity.fields.get("contributors"));
        let review_authors = participants(assessed_by, doc.and_then(|d| d.get("contributors")));
        let self_review = is_review && !authors.is_disjoint(&review_authors);
        let reviewer = reviewer.map(str::trim).filter(|name| !name.is_empty());
        let wrong_reviewer =
            is_review && reviewer.is_some_and(|name| authors.contains(&name.to_lowercase()));
        let missing_citations = is_review
            && verdict.is_some()
            && entity
                .fields
                .get("reviewUncited")
                .and_then(Value::as_array)
                .is_some_and(|criteria| !criteria.is_empty());
        let citation_only = missing_citations
            && verdict == Some("pass")
            && !self_review
            && author.is_some()
            && assessed_by.is_some_and(|name| !name.trim().is_empty())
            && doc.is_some_and(|doc| doc["rubricHash"].is_string())
            && entity.fields.get("reviewGrounded") == Some(&Value::Bool(true));
        Self {
            is_review,
            author,
            needed: is_review
                && entity
                    .fields
                    .get("reviewVerified")
                    .is_some_and(|v| v != true),
            self_review,
            wrong_reviewer,
            replacement_reviewer: is_review && reviewer.is_some() && !wrong_reviewer,
            missing_citations,
            citation_only,
        }
    }

    fn missing_author(&self) -> bool {
        self.is_review && self.author.is_none()
    }
}

fn reasons(
    subject: Option<&Value>,
    doc: Option<&Value>,
    rubric: &Rubric,
    review: &ReviewRouting<'_>,
    fresh_verdict: Option<&str>,
) -> Vec<&'static str> {
    let (subject_changed, rubric_changed) = doc
        .map(|doc| version_changes(subject, rubric, doc))
        .unwrap_or_default();
    [
        (
            subject.and_then(Value::as_str).is_none(),
            "missing-subject-hash",
        ),
        (doc.is_none(), "missing-assessment"),
        (subject_changed, "subject-changed"),
        (rubric_changed, "rubric-changed"),
        (
            review.is_review && doc.is_some_and(|d| d["rubricHash"].is_null()),
            "unbound-review-rubric",
        ),
        (review.missing_author(), "missing-original-assessor"),
        (review.self_review, "self-review"),
        (review.wrong_reviewer, "reviewer-is-original-assessor"),
        (
            review.needed && !review.citation_only,
            "independent-review-required",
        ),
        (review.missing_citations, "missing-citations"),
        (fresh_verdict == Some("fail"), "failing-criteria"),
        (fresh_verdict == Some("unsure"), "unsure-criteria"),
    ]
    .into_iter()
    .filter_map(|(present, reason)| present.then_some(reason))
    .collect()
}

fn next_action(
    subject: Option<&Value>,
    review: &ReviewRouting<'_>,
    verdict: Option<&str>,
    passed: bool,
) -> &'static str {
    if subject.and_then(Value::as_str).is_none() || review.missing_author() {
        "collect-evidence"
    } else if review.wrong_reviewer && !passed || review.self_review && !review.replacement_reviewer
    {
        "hand-off-review"
    } else if review.self_review {
        "independent-review"
    } else if review.citation_only {
        "collect-evidence"
    } else if verdict == Some("fail") || passed {
        "repair"
    } else if verdict == Some("unsure") {
        "collect-evidence"
    } else if review.is_review {
        "independent-review"
    } else {
        "assess"
    }
}

fn current_findings(doc: &Value, uncited: Option<&Value>) -> Vec<Value> {
    let uncited = uncited
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    doc["verdicts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|criterion| {
            let citation_missing = uncited.contains(&criterion["criterion"]);
            let unresolved = matches!(criterion["verdict"].as_str(), Some("fail" | "unsure"));
            (unresolved || citation_missing).then(|| {
                let mut finding = criterion.clone();
                finding["citationMissing"] = json!(citation_missing);
                finding
            })
        })
        .collect()
}

pub(super) fn pending(
    rubric: &Rubric,
    entity: &Entity,
    file: Option<&AssessmentFile>,
    mut row: Value,
    rubric_hash: &str,
    scope: &Scope<'_>,
) -> Option<Value> {
    let id = row["entity"].as_str()?.to_owned();
    let campaign = scope.campaign_row(&id);
    let fields = &entity.fields;
    let doc = file.map(|file| &file.doc);
    let verdict = row["verdict"].as_str().filter(|_| row["state"] == "fresh");
    let review = ReviewRouting::new(
        entity,
        rubric,
        doc,
        scope.options.reviewer.as_deref(),
        verdict,
    );
    let passed = verdict == Some("pass") && !review.needed;
    if campaign.map_or(passed, |c| c.meeting) {
        return None;
    }

    let subject = fields.get(rubric.subject());
    let mut reasons = reasons(subject, doc, rubric, &review, verdict);
    if !rubric.lifecycle.is_empty() && row["state"] == "stale" {
        reasons.push("criterion-inputs-changed-or-unbound");
    }
    let action = next_action(subject, &review, verdict, passed);
    if verdict.is_some()
        && let Some(doc) = doc
    {
        let findings = current_findings(doc, fields.get("reviewUncited"));
        if !findings.is_empty() {
            row["findings"] = json!(findings);
        }
    }
    if let Some(campaign) = campaign {
        row["gaps"] = json!(campaign.gaps);
        if reasons.is_empty() {
            reasons.push("campaign-evidence-gap");
        }
    }

    let path = file
        .filter(|f| !f.path.starts_with("package:"))
        .map_or_else(
            || assess::assessment_path(scope.manifest, &rubric.name, &id),
            |file| file.path.clone(),
        );
    row["rubric"] = json!(rubric.name);
    row["action"] = json!(action);
    row["reasons"] = json!(reasons);
    row["assessmentPath"] = json!(path);
    if let Some(doc) = doc {
        row["recordedAssessor"] = doc["assessor"]["name"].clone();
        if let Some(contributors) = doc["contributors"]
            .as_array()
            .filter(|names| !names.is_empty())
        {
            row["recordedContributors"] = json!(contributors);
        }
    }
    row["versions"] = json!({
        "subject": { "field": rubric.subject(), "current": subject, "recorded": doc.map(|d| &d["subjectHash"]) },
        "rubric": { "current": rubric_hash, "recorded": doc.map(|d| &d["rubricHash"]) },
    });
    add_subject_context(&mut row, entity, &review);
    Some(row)
}

fn add_subject_context(row: &mut Value, entity: &Entity, review: &ReviewRouting<'_>) {
    let fields = &entity.fields;
    if entity.kind == "Assessment"
        && let Some(assessed) = fields.get("entity").and_then(Value::as_str)
    {
        row["assessedEntity"] = json!(assessed);
    }
    if review.is_review {
        row["originalAssessor"] = json!(review.author);
        if let Some(contributors) = fields
            .get("contributors")
            .filter(|value| value.as_array().is_some_and(|names| !names.is_empty()))
        {
            row["originalContributors"] = contributors.clone();
        }
    }
    if let Some(path) = fields.get("path") {
        row["subjectPath"] = path.clone();
    }
}

fn add_briefs(
    manifest: &Manifest,
    derived: &Derived,
    files: &LocalAssessments,
    queue: &mut [Value],
    options: &Check,
) -> BTreeMap<String, Value> {
    let mut rubrics = BTreeMap::new();
    for row in queue {
        if row["action"] == "hand-off-review" {
            continue;
        }
        let id = row["entity"].as_str().unwrap_or_default().to_owned();
        let Some(body) = entity_body(derived, &id) else {
            continue;
        };
        match assess::brief(manifest, &body, row["rubric"].as_str()) {
            Ok(mut brief) => {
                if let Some(trace) = row.get("observationTrace") {
                    brief["observationTrace"] = trace.clone();
                }
                if let Some((_, name)) = id.split_once('/')
                    && let Some(pin) = seikika_connect::assessment::package::pins(
                        manifest,
                        body["kind"].as_str().unwrap_or_default(),
                        name,
                        row["rubric"].as_str().unwrap_or_default(),
                    )
                {
                    brief["definitionReview"] = pin;
                }
                brief["file"] = row["assessmentPath"].clone();
                share_rubric(&mut brief, options, &mut rubrics);
                row["brief"] = brief;
            }
            Err(error) => row["briefUnavailable"] = json!(error),
        }
        if options.with_primary_briefs
            && matches!(row["action"].as_str(), Some("repair" | "collect-evidence"))
            && let Some(assessed) = row["assessedEntity"].as_str()
        {
            match primary_brief(manifest, derived, files, &id, assessed) {
                Ok(mut brief) => {
                    row["primaryRubric"] = brief["rubric"]["name"].clone();
                    share_rubric(&mut brief, options, &mut rubrics);
                    row["primaryBrief"] = brief;
                }
                Err(error) => row["primaryBriefUnavailable"] = json!(error),
            }
        }
    }
    rubrics
}

fn share_rubric(brief: &mut Value, options: &Check, rubrics: &mut BTreeMap<String, Value>) {
    if options.share_rubrics
        && let Some(rubric) = brief.as_object_mut().and_then(|b| b.remove("rubric"))
        && let Some(name) = rubric["name"].as_str()
    {
        rubrics.entry(name.to_owned()).or_insert(rubric);
    }
}

fn primary_brief(
    manifest: &Manifest,
    derived: &Derived,
    files: &LocalAssessments,
    assessment: &str,
    assessed: &str,
) -> Result<Value, String> {
    let rubric = derived
        .entities
        .get(assessment)
        .and_then(|entity| entity.fields.get("rubric"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{assessment} has no recorded rubric"))?;
    let body = entity_body(derived, assessed)
        .ok_or_else(|| format!("no original assessment subject {assessed}"))?;
    let mut brief = assess::brief(manifest, &body, Some(rubric))?;
    let file = files.by_key.get(&(rubric.to_owned(), assessed.to_owned()));
    if let Some(file) = file.filter(|f| !f.path.starts_with("package:")) {
        brief["file"] = json!(file.path);
    }
    let recorded = file.map(|file| &file.doc);
    let state = status(
        body["fields"].as_object().ok_or("missing subject fields")?,
        assess::rubric(
            manifest,
            body["kind"].as_str().unwrap_or_default(),
            Some(rubric),
        )?,
        recorded,
        assessed,
    );
    brief["recordedAssessment"] = json!({
        "state": state["state"],
        "subjectHash": recorded.and_then(|doc| doc.get("subjectHash")),
        "rubricHash": recorded.and_then(|doc| doc.get("rubricHash")),
    });
    Ok(brief)
}

pub(super) fn report(
    options: &Check,
    manifest: &Manifest,
    derived: &Derived,
    scope: &Scope<'_>,
    mut queue: Vec<Value>,
    files: &LocalAssessments,
) -> (Value, bool) {
    let mut counts = BTreeMap::new();
    for item in &queue {
        *counts
            .entry(item["action"].as_str().unwrap_or_default().to_owned())
            .or_insert(0usize) += 1;
    }
    if let Some(action) = &options.action {
        queue.retain(|row| row["action"] == action.as_str());
    }
    queue.sort_by(|a, b| {
        let key = |row: &Value| match row["action"].as_str() {
            Some("repair") => 0,
            Some("collect-evidence") => 1,
            Some("hand-off-review") => 2,
            Some("independent-review") => 3,
            _ => 4,
        };
        // Work an adopter can do must survive the default queue limit.
        let priority = |item: &Value| (item.get("packageReview").is_some(), key(item));
        priority(a)
            .cmp(&priority(b))
            .then_with(|| a["rubric"].as_str().cmp(&b["rubric"].as_str()))
            .then_with(|| a["entity"].as_str().cmp(&b["entity"].as_str()))
    });
    let total_pending = queue.len();
    queue.truncate(options.limit.unwrap_or(20) as usize);
    let rubrics = options
        .with_briefs
        .then(|| add_briefs(manifest, derived, files, &mut queue, options));
    let unmatched = scope.campaign.map(|campaign| {
        campaign
            .entities
            .keys()
            .filter(|id| scope.includes(id) && !scope.matched.contains(id.as_str()))
            .collect::<Vec<_>>()
    });
    let progress = scope.progress(unmatched.as_ref().map_or(0, Vec::len));
    let mut report = json!({
        "scope": {"campaign": options.campaign, "rubric": options.rubric, "entities": options.entities, "action": options.action},
        "pendingByAction": counts,
        "totalPending": total_pending,
        "returned": queue.len(),
        "unmatchedCampaignEntities": unmatched,
        "queue": queue,
        "invalid": files.invalid,
    });
    if options.share_rubrics {
        report["rubrics"] = json!(rubrics);
    }
    if let Some((progress, scope_meets)) = progress {
        report["campaignProgress"] = progress;
        (report, scope_meets)
    } else {
        (report, false)
    }
}

fn write_findings(out: &mut String, row: &Value) {
    for finding in row["findings"].as_array().into_iter().flatten() {
        let criterion = finding["criterion"].as_str().unwrap_or_default();
        let verdict = finding["verdict"].as_str().unwrap_or_default();
        let reason = finding["reason"].as_str().unwrap_or_default();
        let _ = writeln!(out, "  - {criterion} ({verdict}) {reason}");
        if finding["citationMissing"] == true {
            let _ = writeln!(out, "    Add a resolving citation.");
        }
        if let Some(suggestion) = finding["suggestion"].as_str() {
            let _ = writeln!(out, "    Suggested change: {suggestion}");
        }
    }
}

fn write_campaign_progress(out: &mut String, progress: &Value) {
    let _ = writeln!(
        out,
        "\nCampaign meeting {}/{} in the selected scope and {}/{} overall.",
        progress["selected"]["meeting"],
        progress["selected"]["inScope"],
        progress["overall"]["meeting"],
        progress["overall"]["inScope"],
    );
    let Some(gate) = progress.get("meetsGate") else {
        return;
    };
    if gate["passed"] == true {
        let _ = writeln!(out, "Meets gate passed.");
    } else if gate["emptyScope"] == true {
        let _ = writeln!(out, "Meets gate failed. The campaign scope is empty.");
    } else {
        let _ = writeln!(
            out,
            "Meets gate failed. {} below Meets, {} without an applicable rubric.",
            gate["belowMeets"], gate["unmatched"],
        );
    }
}

pub(super) fn markdown(report: &Value) -> String {
    let mut out = format!(
        "## Assessment queue\n\n{} pending, {} shown\n",
        report["totalPending"], report["returned"]
    );
    if let Some(progress) = report.get("campaignProgress") {
        write_campaign_progress(&mut out, progress);
    }
    for row in report["queue"].as_array().into_iter().flatten() {
        let reasons = row["reasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            out,
            "- {} `{}` against `{}` ({reasons}). Assessment file `{}`.",
            row["action"].as_str().unwrap_or_default(),
            row["entity"].as_str().unwrap_or_default(),
            row["rubric"].as_str().unwrap_or_default(),
            row["assessmentPath"].as_str().unwrap_or_default()
        );
        write_recorded_assessor(&mut out, row);
        if let Some(author) = row["originalAssessor"].as_str()
            && row["action"] == "hand-off-review"
        {
            let authors = std::iter::once(author)
                .chain(
                    row["originalContributors"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str),
                )
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "  Assign a reviewer independent of {authors}.");
        }
        for key in ["failing", "unsure", "gaps"] {
            let values = row[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>();
            if !values.is_empty() {
                let _ = writeln!(out, "  {key}: {}", values.join(", "));
            }
        }
        write_findings(&mut out, row);
        write_briefs(&mut out, row);
    }
    if let Some(unmatched) = report["unmatchedCampaignEntities"].as_array()
        && !unmatched.is_empty()
    {
        let _ = writeln!(
            out,
            "\n{} selected campaign entities have no applicable rubric.",
            unmatched.len()
        );
    }
    out.push_str(&super::check_markdown(report));
    out
}

fn write_briefs(out: &mut String, row: &Value) {
    if let Some(brief) = row.get("brief") {
        out.push('\n');
        out.push_str(&assess::markdown(brief));
    }
    if let Some(brief) = row.get("primaryBrief") {
        out.push_str("\n### Original assessment subject\n\n");
        if let Some(state) = brief["recordedAssessment"]["state"].as_str() {
            let _ = writeln!(out, "Stored assessment is {state}.\n");
        }
        out.push_str(&assess::markdown(brief));
    } else if let Some(error) = row["primaryBriefUnavailable"].as_str() {
        let _ = writeln!(out, "  Original subject brief unavailable. {error}");
    }
}

fn write_recorded_assessor(out: &mut String, row: &Value) {
    if let Some(source) = row["packageReview"].as_str() {
        let _ = writeln!(
            out,
            "  Package author review `{source}`. Keep the installed package intact. Record any independent judgment locally."
        );
    }
    if let Some(trace) = row.get("observationTrace") {
        let _ = writeln!(out, "  Verified inputs: {trace}");
    }
    if let Some(author) = row["recordedAssessor"].as_str() {
        let contributors = row["recordedContributors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        if contributors.is_empty() {
            let _ = writeln!(out, "  Recorded assessor {author}.");
        } else {
            let names = contributors.join(", ");
            let _ = writeln!(
                out,
                "  Recorded assessor {author} with contributors {names}."
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_independent_review_with_citation_gap_routes_to_evidence() {
        let rubric: Rubric = serde_json::from_value(json!({
            "name": "assessment-quality", "kind": "Assessment", "criteria": []
        }))
        .unwrap();
        let entity = Entity {
            kind: "Assessment".into(),
            fields: json!({
                "assessorName": "original",
                "contributors": ["another author"],
                "reviewVerified": false,
                "reviewGrounded": true,
                "reviewUncited": ["complete"]
            })
            .as_object()
            .unwrap()
            .clone(),
            provenance: BTreeMap::new(),
            inbound: BTreeMap::new(),
            records: Vec::new(),
        };
        let doc = json!({
            "subjectHash": "current",
            "rubricHash": seikika_connect::assessment::rubric_hash(&rubric),
            "assessor": {"name": "independent"}
        });
        let subject = json!("current");
        let fresh = ReviewRouting::new(&entity, &rubric, Some(&doc), None, Some("pass"));
        assert_eq!(
            next_action(Some(&subject), &fresh, Some("pass"), false),
            "collect-evidence"
        );
        assert_eq!(
            reasons(Some(&subject), Some(&doc), &rubric, &fresh, Some("pass")),
            ["missing-citations"]
        );

        let stale = ReviewRouting::new(&entity, &rubric, Some(&doc), None, None);
        assert_eq!(
            next_action(Some(&subject), &stale, None, false),
            "independent-review"
        );
        assert!(!stale.missing_citations);

        for assigned in ["original", " Another Author "] {
            let conflicted =
                ReviewRouting::new(&entity, &rubric, Some(&doc), Some(assigned), Some("pass"));
            assert_eq!(
                next_action(Some(&subject), &conflicted, Some("pass"), false),
                "hand-off-review"
            );
        }

        let mut conflicting_doc = doc.clone();
        conflicting_doc["contributors"] = json!([" Another Author "]);
        for (assigned, action) in [
            (None, "hand-off-review"),
            (Some("  "), "hand-off-review"),
            (Some("another author"), "hand-off-review"),
            (Some("new reviewer"), "independent-review"),
        ] {
            let replacement = ReviewRouting::new(
                &entity,
                &rubric,
                Some(&conflicting_doc),
                assigned,
                Some("fail"),
            );
            assert!(replacement.self_review);
            assert_eq!(
                next_action(Some(&subject), &replacement, Some("fail"), false),
                action
            );
        }
    }
}
