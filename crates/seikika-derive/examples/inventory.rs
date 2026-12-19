//! Compare both resident derivation engines on the same sequence of complete batches.
//! First stdin line is a validated portal document. Later lines contain arrays of records.

use seikika_derive::{Derived, DerivedState, FullRecompute, incremental::Incremental};
use seikika_store::InputSnapshot;
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::sync::Arc;
use std::time::Instant;

fn measure<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let result = f();
    (result, start.elapsed().as_secs_f64())
}

fn check(full: &Derived, cached: &Derived) -> Result<(), &'static str> {
    if full != cached {
        return Err("incremental drift");
    }
    if !full.diagnostics.is_empty() || !full.orphans.is_empty() {
        return Err("incomplete derivation");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut lines = io::stdin().lock().lines();
    let doc: Value = serde_json::from_str(&lines.next().ok_or("expected manifest")??)?;
    let (model, errors) = seikika_model::validate_manifest(&doc, "seikika.yaml");
    if !errors.is_empty() {
        return Err(format!("{errors:?}").into());
    }
    let model = Arc::new(model.ok_or("missing model")?);
    let engine = Incremental::new(model.clone());
    println!("ready");
    for (i, line) in lines.enumerate() {
        let snapshot = InputSnapshot {
            records: serde_json::from_str(&line?)?,
            version: i as u64,
            native: vec![],
        };
        let cold = || measure(|| FullRecompute.recompute(&model, &snapshot));
        let warm = || measure(|| engine.evaluate(&model, &snapshot));
        let ((full, baseline), ((cached, work), candidate)) = if i % 2 == 0 {
            (cold(), warm())
        } else {
            let first = warm();
            (cold(), first)
        };
        check(&full, &cached)?;
        if work.bypassed || work.mismatch {
            return Err("incremental engine unavailable".into());
        }
        let result = json!({
            "scores": cached.scores.get("workload"),
            "full":baseline, "incremental":candidate,
            "walks":work.walks.total, "reused":work.walks.reused,
            "entities":cached.entities.len(),
        });
        println!("{result}");
    }
    Ok(())
}
