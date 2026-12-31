//! A bounded session. Plan every statement before opening a source. Every
//! query sees the same captured inputs and shares the acquisition budget.
use super::{
    Options, Result, Snapshot, bounded_file, engine::Database, external, live::Reads,
    metrics::Event, now, sources,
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
    fn explain(&self, o: &Options) -> Value {
        let plan = if o.batch.is_some() {
            json!(self.explanations)
        } else {
            json!(self.explanations.first())
        };
        json!({"tables":self.tables,"http_budget":o.budget,"plan":plan})
    }
}

fn plan_queries(
    db: &mut Database,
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

pub(super) fn evaluate(
    o: &Options,
    sources: &external::Sources,
    snapshot: &mut Snapshot,
    reads: &mut Reads,
    event: &mut Event,
) -> Result<Option<Vec<Vec<Value>>>> {
    let offline = o.replay.is_some() || o.from.is_some() || o.migrate.is_some();
    let queries = queries(o)?;
    event.queries = queries.len();
    event.stage("plan");
    sources::validate_children(o)?;
    let mut db = Database::new(snapshot)?;
    let batch = plan_queries(&mut db, sources, snapshot, &queries, o.explain)?;
    event.tables = batch.tables.len();
    if o.explain {
        println!("{}", batch.explain(o));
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
        db.rt
            .block_on(external::collect(sources, &batch.tables, snapshot, reads))?;
    }
    event.input_rows = snapshot.tables.values().map(Vec::len).sum();
    if let Some(batches) = snapshot.paths.get() {
        event.input_rows += batches.iter().map(|b| b.num_rows()).sum::<usize>();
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
        if o.standard.is_some() {
            event.stage("verify");
            let mut frozen = Reads::new(o, true)?;
            frozen.deadline = reads.deadline;
            let mut evaluator = Database::new(snapshot)?;
            for (name, columns) in &snapshot.schemas {
                evaluator.register(name, columns)?;
            }
            if evaluator.evaluate(&queries[0], &batch.plans[0], snapshot, &frozen)? != results[0] {
                return Err("unstable query result. Add a deterministic ORDER BY".into());
            }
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
    Ok(Some(results))
}
