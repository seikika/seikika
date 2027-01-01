//! A bounded session. Plan every statement before opening a source. Every
//! query sees the same captured inputs and shares the acquisition budget.
use super::{
    Options, Result, Snapshot,
    backend::{self, Backend},
    bounded_file, external,
    live::Reads,
    metrics::Event,
    now, sources,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn queries(o: &Options) -> Result<Vec<String>> {
    if let Some(path) = &o.batch {
        let list: Vec<String> = serde_json::from_slice(&bounded_file(path, 1024 * 1024)?)?;
        if !(1..=32).contains(&list.len()) {
            return Err("expected 1 to 32 queries".into());
        }
        return Ok(list);
    }
    Ok(vec![o.query.clone().ok_or("missing query")?])
}

#[derive(Default)]
struct BatchPlan {
    tables: BTreeSet<String>,
    plans: Vec<BTreeSet<String>>,
    explanations: Vec<String>,
}

impl BatchPlan {
    fn grants(
        &self,
        o: &Options,
        offline: bool,
    ) -> (BTreeSet<&'static str>, BTreeSet<&'static str>) {
        let mut grants = BTreeSet::new();
        let mut missing = BTreeSet::new();
        for table in &self.tables {
            let mut require = |flag: &'static str, supplied: bool| {
                grants.insert(flag);
                if !supplied {
                    missing.insert(flag);
                }
            };
            match table.split('.').next() {
                _ if offline => require("--from", true),
                Some("workspace") => require("--workspace", o.workspace.is_some()),
                Some("catalog" | "standards") => require(
                    if o.live {
                        "--portal --live"
                    } else {
                        "--portal"
                    },
                    o.portal.is_some(),
                ),
                Some("github") if o.github_org.is_some() => {
                    require("--github-org", true);
                    require(
                        if o.live {
                            "--portal --live"
                        } else {
                            "--portal"
                        },
                        o.portal.is_some(),
                    );
                }
                Some("github") => {
                    require("--github or --portal --github-org", !o.github.is_empty())
                }
                Some("argocd") => require("--argocd", !o.argocd.is_empty()),
                Some("federation") => {
                    require("--child", !o.child.is_empty());
                    match table.as_str() {
                        "federation.assessments" | "federation.levels" => {
                            require("--scorecard", o.scorecard.is_some());
                        }
                        "federation.panels" => require("--panel", !o.panel.is_empty()),
                        _ => {}
                    }
                }
                Some("byo") => require("--source", !o.source.is_empty()),
                _ => require("--from", false),
            }
        }
        (grants, missing)
    }

    fn explain(&self, o: &Options, checks: Option<&super::checks::Checks>) -> Value {
        let plan = if o.batch.is_some() || checks.is_some() {
            json!(self.explanations)
        } else {
            json!(self.explanations.first())
        };
        let offline = o.from.is_some();
        let (grants, missing) = self.grants(o, offline);
        let commands = self.tables.iter().filter(|t| t.starts_with("byo.")).count();
        let mut doc = json!({"engine":o.engine,"tables":self.tables, "http_budget":o.budget, "plan":plan,
            "grants":grants,"missing_grants":missing,"external_commands":if offline {0} else {commands},
            "engine_invocations":if o.engine_command.is_some(){self.plans.len() * if checks.is_some() || o.standard.is_some(){2}else{1}}else{0},"deadline_seconds":o.timeout});
        if let Some(spec) = checks {
            doc["checks"] = spec.describe(&self.plans);
        }
        doc
    }
}

fn plan_queries(
    db: &mut dyn Backend,
    sources: &external::Sources,
    snapshot: &mut Snapshot,
    queries: &[String],
    explain: bool,
) -> Result<BatchPlan> {
    for (name, source) in sources {
        snapshot
            .schemas
            .insert(name.clone(), source.columns.clone());
    }
    for (name, columns) in &snapshot.schemas {
        db.register(name, columns)?;
    }
    let mut batch = BatchPlan::default();
    for query in queries {
        let plan = db.plan(query)?;
        batch.tables.extend(plan.iter().cloned());
        batch.plans.push(plan);
        if explain {
            batch.explanations.push(db.explain()?);
        }
    }
    Ok(batch)
}

pub(super) struct Evaluation {
    pub results: Vec<Vec<Value>>,
    pub plans: Vec<BTreeSet<String>>,
}

fn verify(
    o: &Options,
    reads: &Reads,
    snapshot: &mut Snapshot,
    queries: &[String],
    batch: &BatchPlan,
    results: &[Vec<Value>],
) -> Result<()> {
    let mut frozen = Reads::new(o, true)?;
    frozen.deadline = reads.deadline;
    let mut evaluator = backend::open(snapshot, o)?;
    for (name, columns) in &snapshot.schemas {
        evaluator.register(name, columns)?;
    }
    for ((query, plan), rows) in queries.iter().zip(&batch.plans).zip(results) {
        if &evaluator.evaluate(query, plan, snapshot, &frozen)? != rows {
            return Err("unstable query result. Add a deterministic ORDER BY".into());
        }
    }
    Ok(())
}

pub(super) fn evaluate(
    checks: Option<&super::checks::Checks>,
    o: &Options,
    sources: &external::Sources,
    snapshot: &mut Snapshot,
    reads: &mut Reads,
    event: &mut Event,
) -> Result<Option<Evaluation>> {
    let offline = o.replay.is_some() || o.from.is_some() || o.migrate.is_some();
    let queries = match checks {
        Some(spec) => spec.queries()?,
        None => queries(o)?,
    };
    event.queries = queries.len();
    event.stage("plan");
    sources::validate_children(o)?;
    let mut db = backend::open(snapshot, o)?;
    let batch = plan_queries(&mut *db, sources, snapshot, &queries, o.explain)?;
    event.tables = batch.tables.len();
    if o.explain {
        println!("{}", batch.explain(o, checks));
        return Ok(None);
    }
    reads.remaining()?;
    event.stage("acquire");
    if !offline {
        if batch
            .tables
            .iter()
            .any(|name| name.starts_with("evidence."))
        {
            return Err("use --from CAPTURE to read materialized results and observations".into());
        }
        sources::collect(o, &batch.tables, reads, snapshot)?;
        if !sources.is_empty() {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(external::collect(sources, &batch.tables, snapshot, reads))?;
        }
    }
    event.input_rows = snapshot.tables.values().map(Vec::len).sum();
    #[cfg(feature = "datafusion-engine")]
    if let Some(batches) = snapshot.paths.get() {
        event.input_rows += batches.iter().map(|b| b.num_rows()).sum::<usize>();
    }
    if let Some(paths) = &snapshot.checkout {
        event.input_rows += paths.split_terminator('\0').count();
    }
    event.stage("execute");
    let mut results = Vec::new();
    for (sql, plan) in queries.iter().zip(&batch.plans) {
        let rows = db.evaluate(sql, plan, snapshot, reads)?;
        event.output_rows += rows.len();
        results.push(rows);
    }
    if !offline {
        snapshot.finished = now();
        if o.standard.is_some() || checks.is_some() {
            event.stage("verify");
            verify(o, reads, snapshot, &queries, &batch, &results)?;
        }
    }
    reads.remaining()?;
    event.hits = snapshot
        .observations
        .values()
        .filter(|v| v["cached"] == true)
        .count();
    event.errors = snapshot
        .observations
        .values()
        .filter(|v| v["error"].is_string())
        .count();
    Ok(Some(Evaluation {
        results,
        plans: batch.plans,
    }))
}
