//! Bind a replayed SQL standard and synthetic CI and recovery observations to one plan.
//! See examples/github-fleet/README.md. Only the rehearsal may assign today's clock.
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAX_RESPONSE: u64 = 65_536;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    repo: String,
    revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    repo: String,
    revision: String,
    ci: Run,
    incident: String,
    test: Option<String>,
    original: String,
    restored: Option<String>,
    runbook: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    run: u64,
    head: String,
    conclusion: String,
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn alias(name: &str) -> bool {
    !name.is_empty()
        && name != "all"
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn measure(row: Snapshot) -> Value {
    let ci = match row.ci.conclusion.as_str() {
        "success" | "failure" if row.ci.head == row.revision => &row.ci.conclusion,
        _ => "unknown",
    };
    let restore = match &row.restored {
        None => "unknown",
        Some(data) if data == &row.original => "equal",
        Some(_) => "different",
    };
    // Keep raw customer data and the full run history out of the brief.
    let mut facts = json!({
        "repo":row.repo, "revision":row.revision, "ci":ci, "restore":restore,
        "incident":row.incident, "test":row.test.unwrap_or_default(),
        "runbook":row.runbook.unwrap_or_default()
    });
    let inputs = json!([
        facts,
        row.ci.run,
        row.ci.head,
        row.ci.conclusion,
        digest(row.original.as_bytes()),
        row.restored.map(|s| digest(s.as_bytes()))
    ]);
    facts["hash"] = digest(inputs.to_string().as_bytes())[..12].into();
    facts
}

fn reconcile(targets: Vec<Target>, rows: Vec<Snapshot>) -> Result<BTreeMap<String, Value>> {
    let mut expected = BTreeMap::new();
    for t in targets {
        if !alias(&t.repo)
            || t.revision.len() != 40
            || !t.revision.bytes().all(|b| b.is_ascii_hexdigit())
            || expected.insert(t.repo, t.revision).is_some()
        {
            return Err("invalid or duplicate roster entry".into());
        }
    }
    let mut facts = BTreeMap::new();
    for row in rows {
        if expected.remove(&row.repo).as_ref() != Some(&row.revision) {
            return Err(format!("unexpected, duplicate or wrong revision for {}", row.repo).into());
        }
        facts.insert(row.repo.clone(), measure(row));
    }
    if facts.is_empty() || !expected.is_empty() {
        return Err(format!("empty or incomplete fleet, missing {expected:?}").into());
    }
    Ok(facts)
}

// SQL decides governance. The controller confirms that the replay covered the
// same revisions as the other measurements, including unknown observations.
fn attach_governance(facts: &mut BTreeMap<String, Value>, replay: &Value) -> Result<()> {
    let rows = replay["rows"].as_array().ok_or("missing governance rows")?;
    if replay["offline"] != true
        || replay["http_reads"] != 0
        || replay["incomplete"] != false
        || rows.len() != facts.len()
    {
        return Err("expected a complete offline governance replay".into());
    }
    for row in rows {
        let name = row["subject"]
            .as_str()
            .and_then(|s| s.strip_prefix("service:"))
            .ok_or("invalid SQL subject")?;
        let entry = facts.get_mut(name).ok_or("unexpected SQL subject")?;
        if row["standard"] != "governance"
            || row["revision"] != entry["revision"]
            || entry.get("governance").is_some()
            || !matches!(row["outcome"].as_str(), Some("pass" | "fail" | "unknown"))
        {
            return Err("wrong standard, revision, duplicate subject or invalid outcome".into());
        }
        entry["governance"] = row["outcome"].clone();
        entry["controls"] = json!({
            "owner_team":row["owner_team"], "approvals":row["approvals"],
            "requires_ci":row["requires_ci"]
        })
        .to_string()
        .into();
        entry["policy"] = row["policy"].as_str().unwrap_or_default().into();
        // Keep the subject stable across captures of the same measurements.
        entry["hash"] = digest(entry.to_string().as_bytes())[..12].into();
    }
    Ok(())
}

fn prepare(source: &Path, work: &Path) -> Result<()> {
    let dir = work.join("export");
    let roster = fs::read(source.join("roster.json"))?;
    let raw = fs::read(source.join("snapshots.json"))?;
    let mut facts = reconcile(
        serde_json::from_slice(&roster)?,
        serde_json::from_slice(&raw)?,
    )?;
    let replay = fs::read(work.join("replay.json"))?;
    attach_governance(&mut facts, &serde_json::from_slice(&replay)?)?;
    let inputs = serde_json::to_vec(&json!({
        "snapshots":digest(&raw), "capture":digest(&fs::read(work.join("capture.json"))?),
        "replay":digest(&replay)
    }))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    let attempt = format!("demo-{}", now.as_nanos());
    let observed = now.as_secs();
    let state = json!({"scheme":"tree","value":digest(&roster)});
    let ids: Vec<_> = facts.keys().map(|name| format!("service:{name}")).collect();
    let records: Vec<_> = ids
        .iter()
        .zip(facts.values())
        .map(|(id, data)| {
            json!({
                "kind":"snapshot","externalId":id,"observed":observed,"data":data
            })
        })
        .collect();
    let procedure = "fleet.drill.v2";
    let task = digest(include_bytes!("github_fleet.rs"));
    let packet = json!({
        "format":"seikika.observations/1","requires":[],"extensions":{},
        "portal":"fleet","scope":"demo","state":state,"connector":"drills",
        "issuer":"rehearsal","procedure":procedure,"task":task,
        "id":attempt,"attempt":attempt,"observed":observed,"artifact":digest(&inputs),
        "records":records
    });
    let packet_bytes = serde_json::to_vec(&packet)?;
    let pin = digest(&packet_bytes);
    let plan = json!({
        "format":"seikika.plan/1","portal":"fleet","scope":"demo","state":state,
        "sources":[{"connector":"drills","issuer":"rehearsal","procedure":procedure,
            "task":task,"maxAgeSeconds":3600,"timestamped":true,"sha256":pin,
            "expected":{"snapshot":ids},"fields":{"repo":"string","revision":"string",
            "ci":"string","restore":"string","incident":"string","test":"string",
            "runbook":"string","hash":"string","governance":"string",
            "controls":"string","policy":"string"}}]
    });
    let bytes = serde_json::to_vec(&plan)?;
    fs::create_dir(&dir)?;
    fs::write(dir.join("inputs.json"), inputs)?;
    fs::write(dir.join(format!("{pin}.json")), packet_bytes)?;
    fs::write(dir.join("plan.json"), &bytes)?;
    println!("{}", digest(&bytes));
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Response {
    request_id: String,
    answers: Vec<Answer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Answer {
    entity: String,
    subject_hash: String,
    rubric_hash: String,
    verdicts: Vec<Verdict>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verdict {
    criterion: String,
    verdict: String,
    reason: String,
    quote: String,
}

// A policy can name a reviewer without establishing who owns the service.
fn require_owner(facts: &Value) -> Result<()> {
    let controls: Value =
        serde_json::from_str(facts["controls"].as_str().ok_or("missing controls")?)?;
    if controls["owner_team"]
        .as_str()
        .is_none_or(|team| team.trim().is_empty())
    {
        return Err("ownership must be unsure without a named owning team".into());
    }
    Ok(())
}

// The trusted caller supplies the brief, attribution and clock. The responder
// cannot select a file path, change a score or mint a reviewer identity.
fn assessment(brief: &Value, answer: Answer, at: &str) -> Result<Value> {
    if answer.entity != brief["entity"]
        || answer.subject_hash != brief["subjectHash"]
        || answer.rubric_hash != brief["rubricHash"]
    {
        return Err("response is for another brief".into());
    }
    let mut questions = BTreeMap::from([
        ("regression", "test"),
        ("cutover", "runbook"),
        ("ownership", "policy"),
    ]);
    let mut verdicts = Vec::new();
    for v in answer.verdicts {
        let field = questions
            .remove(v.criterion.as_str())
            .ok_or("unexpected or duplicate criterion")?;
        let excerpt = brief["facts"][field].as_str().ok_or("missing excerpt")?;
        if v.criterion == "ownership" && matches!(v.verdict.as_str(), "pass" | "fail") {
            require_owner(&brief["facts"])?;
        }
        if !matches!(v.verdict.as_str(), "pass" | "fail" | "unsure")
            || v.reason.trim().is_empty()
            || (v.verdict != "unsure" && v.quote.trim().is_empty())
            || !excerpt.contains(&v.quote)
        {
            return Err(format!("unsupported response for {} / {}", answer.entity, field).into());
        }
        let reason = if v.quote.is_empty() {
            v.reason
        } else {
            format!("{} ({field}: {})", v.reason, v.quote)
        };
        let revision = brief["rubric"]["criteria"]
            .as_array()
            .and_then(|criteria| criteria.iter().find(|c| c["name"] == v.criterion))
            .and_then(|c| c["revision"].as_u64())
            .ok_or("missing criterion revision")?;
        verdicts.push(json!({
            "criterion":v.criterion,"revision":revision,"verdict":v.verdict,"reason":reason
        }));
    }
    if !questions.is_empty() {
        return Err("incomplete verdicts".into());
    }
    Ok(json!({
        "apiVersion":"seikika.com/assessment/v1","entity":answer.entity,
        "rubric":brief["rubric"]["name"],"subjectHash":answer.subject_hash,"rubricHash":answer.rubric_hash,
        "assessor":{"kind":"agent","name":"Local fixture replay","model":"simulated"},
        "at":at,"verdicts":verdicts,"summary":"Synthetic advisory rehearsal only."
    }))
}

fn replay(work: &Path, responses: &Path, at: &str) -> Result<()> {
    let briefs: Vec<Value> = serde_json::from_slice(&fs::read(work.join("review.json"))?)?;
    let mut bytes = Vec::new();
    fs::File::open(responses)?
        .take(MAX_RESPONSE + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_RESPONSE {
        return Err("oversize response".into());
    }
    let response: Response = serde_json::from_slice(&bytes)?;
    if response.request_id.is_empty()
        || briefs.iter().any(|b| b["requestId"] != response.request_id)
    {
        return Err("response is for another request".into());
    }
    let mut pending = BTreeMap::new();
    for answer in response.answers {
        if pending.insert(answer.entity.clone(), answer).is_some() {
            return Err("duplicate answer".into());
        }
    }
    let mut batch = Vec::new();
    for brief in briefs {
        let entity = brief["entity"].as_str().ok_or("missing entity")?;
        let name = entity.strip_prefix("service:").ok_or("wrong kind")?;
        if !alias(name) {
            return Err("invalid service alias".into());
        }
        let answer = pending.remove(entity).ok_or("missing answer")?;
        batch.push((format!("{name}.yaml"), assessment(&brief, answer, at)?));
    }
    if batch.is_empty() || !pending.is_empty() {
        return Err("empty batch or out-of-scope answer".into());
    }
    let dir = work.join("portal/assessments/response/service");
    fs::create_dir_all(&dir)?;
    for (file, value) in batch {
        fs::write(dir.join(file), serde_norway::to_string(&value)?)?;
    }
    Ok(())
}

// Check the compiled Actions contract, including both sides of artifact staging.
// Only return a known preparation step to the local harness.
fn verify_lock(path: &Path) -> Result<()> {
    let lock: Value = serde_norway::from_str(&fs::read_to_string(path)?)?;
    let portal: Value = serde_norway::from_str(&fs::read_to_string("action/seikika.yaml")?)?;
    let action = &portal["actions"][0];
    let inputs = &lock["on"]["workflow_dispatch"]["inputs"];
    let mut choices = vec![json!("all")];
    choices.extend_from_slice(
        action["inputs"]["properties"]["service"]["enum"]
            .as_array()
            .ok_or("missing self-service choices")?,
    );
    if path.file_name().and_then(|s| s.to_str()) != action["executor"]["workflow"].as_str()
        || lock["run-name"] != "seikika ${{ inputs.seikika_run }}"
        || inputs["service"]["options"] != json!(choices)
        || inputs["service"]["type"] != "choice"
        || inputs["seikika_run"]["type"] != "string"
        || inputs["service"]["required"] != true
        || inputs["seikika_run"]["required"] != true
        || inputs
            .as_object()
            .ok_or("missing dispatch inputs")?
            .iter()
            .any(|(k, v)| v["required"] == true && !matches!(k.as_str(), "service" | "seikika_run"))
    {
        return Err("compiled dispatch does not match the Seikika action".into());
    }
    for (job, key) in [
        ("agent", "GH_AW_SAFE_OUTPUTS_CONFIG"),
        ("safe_outputs", "GH_AW_SAFE_OUTPUTS_HANDLER_CONFIG"),
    ] {
        let config = lock["jobs"][job]["steps"]
            .as_array()
            .ok_or("missing job")?
            .iter()
            .find_map(|s| s["env"][key].as_str())
            .ok_or("missing safe output configuration")?;
        let config: Value = serde_json::from_str(config)?;
        let upload = &config["upload_artifact"];
        if upload["allowed-paths"] != json!(["responses.json"])
            || upload["max-uploads"] != 1
            || upload["max-size-bytes"] != MAX_RESPONSE
        {
            return Err(format!("unexpected artifact contract in {job}").into());
        }
    }
    let step = lock["jobs"]["agent"]["steps"]
        .as_array()
        .ok_or("missing agent steps")?
        .iter()
        .find(|step| {
            step["env"]["SERVICE"] == "${{ inputs.service }}"
                && step["env"]["SEIKIKA_RUN"] == "${{ inputs.seikika_run }}"
        })
        .ok_or("service input not wired to preparation")?;
    let run = step["run"]
        .as_str()
        .ok_or("missing preparation command")?
        .trim();
    if run
        != r#"bash examples/github-fleet/run.sh prepare "$RUNNER_TEMP/fleet" "$SERVICE"
cp "$RUNNER_TEMP/fleet/review.json" /tmp/gh-aw/agent/review.json"# {
        return Err("review the changed preparation commands before local execution".into());
    }
    println!(
        "{}",
        run.replace("/tmp/gh-aw/agent/", r#""$RUNNER_TEMP/agent/""#)
    );
    Ok(())
}

fn main() -> Result<()> {
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [command, path] if command == "verify-lock" => verify_lock(Path::new(path)),
        [source, work] => prepare(Path::new(source), Path::new(work)),
        [work, responses, at] => replay(Path::new(work), Path::new(responses), at),
        _ => Err("expected SOURCE WORK or WORK RESPONSES TIME".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_matches_the_action_and_roster() -> Result<()> {
        let action: Value = serde_norway::from_str(include_str!(
            "../../../examples/github-fleet/action/seikika.yaml"
        ))?;
        let markdown = include_str!("../../../examples/github-fleet/workflows/fleet-review.md");
        let frontmatter = markdown
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---\n"))
            .ok_or("workflow frontmatter missing")?
            .0;
        let workflow: Value = serde_norway::from_str(frontmatter)?;
        let action = &action["actions"][0];
        let inputs = &workflow["on"]["workflow_dispatch"]["inputs"];
        let mut names: Vec<_> = targets()?.into_iter().map(|target| target.repo).collect();
        assert_eq!(
            action["inputs"]["properties"]["service"]["enum"],
            json!(names)
        );
        names.insert(0, "all".into());
        assert_eq!(inputs["service"]["options"], json!(names));
        assert_eq!(inputs["seikika_run"]["required"], true);
        assert_eq!(action["executor"]["workflow"], "fleet-review.lock.yml");
        assert_eq!(
            workflow["safe-outputs"]["upload-artifact"]["allowed-paths"],
            json!(["responses.json"])
        );
        Ok(())
    }

    fn targets() -> Result<Vec<Target>> {
        Ok(serde_json::from_str(include_str!(
            "../../../examples/github-fleet/roster.json"
        ))?)
    }

    fn rows() -> Result<Vec<Snapshot>> {
        Ok(serde_json::from_str(include_str!(
            "../../../examples/github-fleet/snapshots.json"
        ))?)
    }

    #[test]
    fn missing_duplicate_and_wrong_revision_stop_admission() -> Result<()> {
        let mut data = rows()?;
        data.pop();
        assert!(reconcile(targets()?, data).is_err());
        let mut data = rows()?;
        data.extend(rows()?);
        assert!(reconcile(targets()?, data).is_err());
        let mut data = rows()?;
        data[0].revision = "0".repeat(40);
        assert!(reconcile(targets()?, data).is_err());
        assert!(reconcile(Vec::new(), Vec::new()).is_err());
        Ok(())
    }

    #[test]
    fn the_two_measurements_can_disagree() -> Result<()> {
        let mut data = rows()?;
        data[0].restored = Some("different".into());
        let facts = reconcile(targets()?, data)?;
        assert_eq!(facts["payments"]["ci"], "success");
        assert_eq!(facts["payments"]["restore"], "different");
        assert_eq!(facts["archive"]["ci"], "unknown");
        assert_eq!(facts["archive"]["restore"], "unknown");
        Ok(())
    }

    #[test]
    fn a_changed_excerpt_stales_a_response_even_if_ci_stays_green() -> Result<()> {
        let original = reconcile(targets()?, rows()?)?;
        let mut data = rows()?;
        data[0].test = Some("Retry after timeout.".into());
        let changed = reconcile(targets()?, data)?;
        assert_ne!(original["payments"]["hash"], changed["payments"]["hash"]);
        assert_eq!(original["orders"], changed["orders"]);
        Ok(())
    }

    #[test]
    fn governance_must_cover_the_same_snapshot_offline() -> Result<()> {
        let original = reconcile(targets()?, rows()?)?;
        let subjects: Vec<_> = targets()?
            .iter()
            .map(|t| {
                json!({
                    "standard":"governance","subject":format!("service:{}", t.repo),
                    "revision":t.revision,"outcome":"unknown"
                })
            })
            .collect();
        let replay = json!({"offline":true,"incomplete":false,"http_reads":0,"rows":subjects});
        let apply = |input: &Value| -> Result<_> {
            let mut facts = original.clone();
            attach_governance(&mut facts, input)?;
            Ok(facts)
        };
        let mut changed = replay.clone();
        changed["rows"][0]["policy"] = json!("Owner approval required.");
        assert_ne!(
            apply(&replay)?["payments"]["hash"],
            apply(&changed)?["payments"]["hash"]
        );
        assert_eq!(apply(&replay)?["orders"], apply(&changed)?["orders"]);
        for (field, value) in [
            ("offline", json!(false)),
            ("incomplete", json!(true)),
            ("http_reads", json!(1)),
        ] {
            let mut bad = replay.clone();
            bad[field] = value;
            assert!(apply(&bad).is_err());
        }
        for (field, value) in [
            ("standard", "other"),
            ("revision", "old"),
            ("subject", "service:extra"),
            ("outcome", "ok"),
        ] {
            let mut bad = replay.clone();
            bad["rows"][0][field] = json!(value);
            assert!(apply(&bad).is_err());
        }
        let mut bad = replay.clone();
        bad["rows"][1] = replay["rows"][0].clone();
        assert!(apply(&bad).is_err());
        bad["rows"] = json!([]);
        assert!(apply(&bad).is_err());
        Ok(())
    }

    fn payment_review() -> Result<(Value, Value)> {
        let mut facts = reconcile(targets()?, rows()?)?;
        let controls: Vec<Value> =
            serde_json::from_str(include_str!("../../../examples/github-fleet/controls.json"))?;
        let payment = facts.get_mut("payments").ok_or("missing service")?;
        payment["policy"] = controls[0]["policy"].clone();
        payment["controls"] = json!({"owner_team": controls[0]["owner_team"]})
            .to_string()
            .into();
        let answers: Vec<Value> = serde_json::from_str(include_str!(
            "../../../examples/github-fleet/responses.json"
        ))?;
        let answer = &answers[2];
        let brief = json!({"entity":"service:payments","subjectHash":answer["subjectHash"],
            "rubric":{"name":"response","criteria":[{"name":"regression","revision":2},{"name":"cutover","revision":1},{"name":"ownership","revision":1}]},
            "rubricHash":answer["rubricHash"],"facts":facts["payments"]});
        Ok((brief, answer.clone()))
    }

    #[test]
    fn ownership_requires_a_named_team_even_with_a_real_policy_quote() -> Result<()> {
        let (mut brief, mut answer) = payment_review()?;
        for team in [
            Value::Null,
            json!(""),
            json!(" \t\r\n"),
            json!("\u{a0}\u{3000}"),
            json!("ledger"),
        ] {
            brief["facts"]["controls"] = json!({"owner_team":team}).to_string().into();
            for verdict in ["pass", "fail", "unsure"] {
                answer["verdicts"][2]["verdict"] = json!(verdict);
                let result = assessment(
                    &brief,
                    serde_json::from_value(answer.clone())?,
                    "2026-12-01T00:00:00Z",
                );
                assert_eq!(
                    result.is_ok(),
                    team == "ledger" || verdict == "unsure",
                    "team={team}, verdict={verdict}, result={result:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn reject_stale_out_of_scope_or_unsupported_claims() -> Result<()> {
        let (brief, answer) = payment_review()?;
        let check =
            |a: Value| assessment(&brief, serde_json::from_value(a)?, "2026-12-01T00:00:00Z");
        assert_eq!(check(answer.clone())?["verdicts"][0]["revision"], 2);
        for field in ["entity", "subjectHash", "rubricHash", "score"] {
            let mut copy = answer.clone();
            copy[field] = json!("changed");
            assert!(check(copy).is_err());
        }
        let mut copy = answer.clone();
        copy["verdicts"][0]["quote"] = json!("invented excerpt");
        assert!(check(copy).is_err());
        let mut copy = answer.clone();
        copy["verdicts"][2]["quote"] = json!("Any two ledger reviewers");
        assert!(check(copy).is_err());
        let mut copy = answer.clone();
        copy["verdicts"][1] = copy["verdicts"][0].clone();
        assert!(check(copy).is_err());
        Ok(())
    }
}
