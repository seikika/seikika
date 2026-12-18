//! Decide all routes before dispatch. Only the local controller can authorize
//! collection, reuse, or comparison against a previous measurement.
mod cache;
mod plan;
use super::workers::{Worker, Workers};
use super::{Bundle, Node, Options, Stores, dataset, hex, now};
use plan::Policy;
pub(super) use plan::Source;
use seikika_store::Record;
use serde_json::{Value, json};
use std::{borrow::Cow, collections::BTreeMap, fs::File};

struct Task {
    source: Source,
    key: String,
    previous: Option<(u64, Vec<Record>)>,
    worker: Option<Worker>,
    observed: Option<u64>,
}

impl Task {
    fn new(
        o: &Options,
        node: &Node,
        definition: &str,
        source: Source,
        workers: &mut Workers,
    ) -> Result<Self, String> {
        source.check(node, o)?;
        let bytes = serde_json::to_vec(&(
            "inputs/1",
            definition,
            o.reader.state()?,
            o.tree,
            &source.component,
            &source.connector,
            &source.procedure,
            &source.expected,
        ))
        .map_err(|e| e.to_string())?;
        let worker = workers.bind(&source, o.reader.state()?, &node.manifest.portal.name)?;
        let mut key = hex(&bytes);
        if let Some(worker) = &worker {
            key = worker.key(&key)?;
        }
        let previous = match source.mode() {
            Policy::Live | Policy::Refresh => None,
            _ => cache::load(
                o.input_cache.as_deref().ok_or("missing input cache")?,
                &key,
                &source,
            )?,
        };
        if previous.is_none()
            && matches!(source.mode(), Policy::RequireExisting | Policy::ObserveOnly)
        {
            return Err(format!(
                "{} {}: missing required input",
                source.component, source.connector
            ));
        }
        Ok(Self {
            source,
            key,
            previous,
            worker,
            observed: None,
        })
    }

    fn action(&self) -> (&'static str, &'static str) {
        match self.source.mode() {
            Policy::Live => ("run", "live requested"),
            Policy::Refresh => ("refresh", "explicit replacement"),
            Policy::ObserveOnly => ("compare", "check cached facts against live inputs"),
            _ if self.previous.is_some() => ("reuse", "verified local measurement"),
            _ => ("run", "no previous measurement"),
        }
    }

    fn batch(&mut self) -> Result<Option<Cow<'_, [Record]>>, String> {
        if let Some((_, rows)) = &self.previous
            && self.source.mode() != Policy::ObserveOnly
        {
            return Ok(Some(Cow::Borrowed(rows)));
        }
        let Some(worker) = &self.worker else {
            return Ok(None);
        };
        let (at, rows) = worker.run(&self.key, &self.source)?;
        self.observed = Some(at);
        Ok(Some(Cow::Owned(rows)))
    }

    fn verify(&self, rows: &[Record]) -> Result<(), String> {
        self.source.verify(rows)?;
        if let Some(at) = self.observed {
            cache::fresh(&self.source, at)?;
        }
        if let Some((at, previous)) = &self.previous {
            cache::fresh(&self.source, *at)?;
            // JSON number equality folds positive and negative zero. Preserve the wire value.
            let original = dataset::records(&previous.iter().collect::<Vec<_>>())?;
            if original != dataset::records(&rows.iter().collect::<Vec<_>>())? {
                return Err(format!(
                    "{} {}: input drift",
                    self.source.component, self.source.connector
                ));
            }
        }
        Ok(())
    }
}

type Batches = BTreeMap<String, Vec<Value>>;
#[derive(Default)]
pub(super) struct Schedule {
    tasks: Vec<Task>,
    _lock: Option<File>,
}

impl Schedule {
    pub(super) fn build(
        o: &Options,
        nodes: &[Node],
        definitions: &[String],
        stores: &Stores,
    ) -> Result<Self, String> {
        let Some(path) = &o.input_plan else {
            return Ok(Self::default());
        };
        let mut workers = Workers::load(o.input_workers.as_deref())?;
        let mut pending = BTreeMap::new();
        for source in plan::load(path)? {
            let k = (source.component.clone(), source.connector.clone());
            if pending.insert(k, source).is_some() {
                return Err("duplicate input source".into());
            }
        }
        let _lock = o
            .input_cache
            .as_deref()
            .map(|d| cache::lock(d, o.plan_inputs))
            .transpose()?
            .flatten();
        let mut tasks = vec![];
        for (node, definition) in nodes.iter().zip(definitions) {
            if stores.contains(&node.source) {
                continue;
            }
            for c in &node.manifest.connectors {
                if o.skip.contains(&c.name)
                    || c.reserved
                    || matches!(
                        c.package.as_str(),
                        "builtin:federation" | "builtin:workspace"
                    )
                {
                    continue;
                }
                let k = (node.source.clone(), c.name.clone());
                let source = pending
                    .remove(&k)
                    .ok_or_else(|| format!("{} {}: missing input route", node.source, c.name))?;
                tasks.push(Task::new(o, node, definition, source, &mut workers)?);
            }
        }
        if !pending.is_empty() {
            return Err("input plan contains unknown, reserved or skipped sources".into());
        }
        workers.finish()?;
        Ok(Self { tasks, _lock })
    }

    /// Remote push sources need a pull route at collection time. A complete
    /// offline snapshot can be read without retaining its executable map.
    pub(super) fn check_capture(
        &self,
        o: &Options,
        nodes: &[Node],
        stores: &Stores,
    ) -> Result<(), String> {
        for node in nodes {
            let store = stores.contains(&node.source);
            super::selection(&o.skip, o.fixtures, store)?;
            if store || o.fixtures {
                continue;
            }
            for c in &node.manifest.connectors {
                if c.runtime != "in-image"
                    && !o.skip.contains(&c.name)
                    && !self.tasks.iter().any(|t| {
                        t.worker.is_some()
                            && t.source.component == node.source
                            && t.source.connector == c.name
                    })
                {
                    return Err(format!(
                        "{}: supply a worker or store, or skip remote connector {}",
                        node.source, c.name
                    ));
                }
            }
        }
        Ok(())
    }

    pub(super) fn batches(&mut self, node: &Node) -> Result<Batches, String> {
        let mut batches = BTreeMap::new();
        for task in self
            .tasks
            .iter_mut()
            .filter(|t| t.source.component == node.source)
        {
            let (action, reason) = task.action();
            eprintln!(
                "{}",
                json!({"event":"input","component":node.source,"connector":task.source.connector,
                "action":action,"reason":reason,"task":task.key})
            );
            let connector = task.source.connector.clone();
            if let Some(rows) = task.batch()? {
                let bytes = dataset::records(&rows.iter().collect::<Vec<_>>())?;
                batches.insert(
                    connector,
                    std::str::from_utf8(&bytes)
                        .map_err(|e| e.to_string())?
                        .lines()
                        .map(|s| dataset::strict(s.as_bytes()))
                        .collect::<Result<_, _>>()?,
                );
            }
        }
        Ok(batches)
    }

    // Re-exporting old facts must never restart the consumer's freshness clock.
    pub(super) fn earliest(&self, start: u64) -> u64 {
        self.tasks
            .iter()
            .filter_map(|t| t.previous.as_ref().map(|(at, _)| *at))
            .chain(self.tasks.iter().filter_map(|t| t.observed))
            .fold(start, u64::min)
    }

    pub(super) fn finish(
        &self,
        o: &Options,
        bundle: &Bundle,
        nodes: &[Node],
    ) -> Result<(), String> {
        if self.tasks.is_empty() {
            return Ok(());
        }
        let mut measurements = BTreeMap::<_, Vec<_>>::new();
        for (entry, node) in bundle.nodes.iter().zip(nodes) {
            if entry.definition != super::definition(node)? {
                return Err("portal changed during collection".into());
            }
            super::validate_records(&node.manifest, &entry.snapshot, &o.skip)?;
            for row in &entry.snapshot.records {
                measurements
                    .entry((&entry.source, &row.connector))
                    .or_default()
                    .push(row.clone());
            }
        }
        let mut pending = vec![];
        for task in &self.tasks {
            let rows = measurements
                .remove(&(&task.source.component, &task.source.connector))
                .unwrap_or_default();
            task.verify(&rows)?;
            if task.previous.is_none() && task.source.mode() != Policy::Live {
                cache::fresh(&task.source, task.observed.unwrap_or(bundle.started))?;
                pending.push((task, rows));
            }
        }
        for (task, rows) in pending {
            let dir = o.input_cache.as_deref().ok_or("missing input cache")?;
            let digest = cache::store(
                dir,
                &task.key,
                task.observed.unwrap_or(bundle.started),
                &rows,
            )?;
            eprintln!(
                "{}",
                json!({"event":"input-stored","task":task.key,"sha256":digest})
            );
        }
        Ok(())
    }
}

pub(super) fn preview(o: &Options) -> Result<Value, String> {
    if o.reader.dataset_origin.is_some() {
        return Err("preview does not fetch remote datasets".into());
    }
    if o.export.dataset_plan.is_some() && o.reader.dataset.is_none() {
        return Err("preview does not support exporting pinned observation packets".into());
    }
    let nodes = super::tree::plan(&o.path, o.tree)?;
    if o.bundled() {
        super::preflight(&nodes, &o.skip, o.fixtures)?;
    }
    let replay = o.reader.dataset.is_some() || o.reader.replay_inputs.is_some();
    let stores = Stores::load(o.input_stores.as_deref(), &nodes)?;
    if replay {
        super::prepare(o, &nodes)?;
    }
    let definitions = nodes
        .iter()
        .map(super::definition)
        .collect::<Result<Vec<_>, _>>()?;
    let plan = Schedule::build(o, &nodes, &definitions, &stores)?;
    if !replay && o.bundled() {
        plan.check_capture(o, &nodes, &stores)?;
    }
    let sources: Vec<_> = nodes
        .iter()
        .flat_map(|node| explain_node(o, node, &plan, replay, &stores))
        .collect();
    Ok(
        json!({"format":"seikika.input-plan/1","sources":sources,"skipped":o.skip,"components":nodes.len()}),
    )
}
fn explain_node(
    o: &Options,
    node: &Node,
    plan: &Schedule,
    replay: bool,
    stores: &Stores,
) -> Vec<Value> {
    let mut sources = vec![];
    if let Some(f) = &node.manifest.federation {
        for (name, source) in &f.report_sources {
            use seikika_model::sources::Audience;
            if Audience::of(source).is_ok_and(|a| a == Audience::Public) {
                sources.push(json!({"component":node.source,"publication":name,"action":if replay {"reuse"}else{"read"},"reason":"public report source"}));
            }
        }
    }
    let store = stores.contains(&node.source);
    for c in &node.manifest.connectors {
        if o.skip.contains(&c.name) {
            continue;
        }
        let task = plan
            .tasks
            .iter()
            .find(|t| t.source.component == node.source && t.source.connector == c.name);
        let (action, reason) = match task {
            Some(task) => task.action(),
            None if replay => ("reuse", "verified snapshot"),
            None if store => ("store", "one pinned store snapshot for this component"),
            None if o.fixtures => ("fixtures", "local fixtures"),
            None if c.runtime != "in-image" => ("skip", "remote push connector"),
            None => ("run", "local collection"),
        };
        sources.push(
            json!({"component":node.source,"connector":c.name,"action":action,"reason":reason,
                "task":task.map(|t|&t.key),"worker":task.is_some_and(|t|t.worker.is_some())}),
        );
    }
    sources
}
