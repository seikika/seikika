//! Explicit, trusted observations for one offline report. No implicit
//! discovery, global cache, server admission or mutation of the baseline.
mod capture;
mod codec;
mod dataset;
mod plan;

pub(crate) use dataset::{dataset_records, export_packets};

use super::Options;
use crate::install::hex;
use codec::Packet;
use plan::{Plan, Source};
use seikika_connect::hub::{now, rfc3339};
use seikika_model::manifest::Connector;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, clap::ValueEnum, PartialEq, Eq)]
pub(super) enum Collection {
    Live,
    RequireExisting,
    PreferExisting,
    ObserveOnly,
}

#[derive(clap::Args)]
pub(super) struct Arguments {
    /// Trusted observation plan for all selected connectors. Defaults to require-existing.
    /// Skip reserved connectors explicitly. Never trust a plan supplied by an untrusted job.
    #[arg(long,requires="observation_state",conflicts_with_all=["fixtures","tree","cache","update","preview_update","against","accept"])]
    observations: Option<PathBuf>,
    /// Independently expected source snapshot as SCHEME:VALUE, including all effective inputs.
    #[arg(long, requires = "observations")]
    observation_state: Option<String>,
    /// Require this trusted SHA-256 of the exact plan bytes when importing a transferred plan.
    #[arg(long, requires = "observations")]
    observations_sha256: Option<String>,
    /// With --observations, require pins, run unpinned sources, compare against live data,
    /// or measure live. Prefer-existing never falls back on invalid evidence.
    #[arg(long, value_enum, requires = "observations")]
    collection: Option<Collection>,
    /// In live mode, capture once into a private directory. Use a new directory per attempt.
    #[arg(long, requires = "observations")]
    capture_observations: Option<PathBuf>,
}

impl Arguments {
    pub(super) fn enabled(&self) -> bool {
        self.observations.is_some()
    }
}

pub(crate) fn read_plan_file(path: &Path) -> Result<Vec<u8>, String> {
    plan::read(path, 4 * 1024 * 1024)
}

fn explain(s: &Source, packet: &Packet, outcome: &str, reason: &str) {
    eprintln!(
        "{}",
        json!({"event":"observation","connector":s.connector,"outcome":outcome,
        "reason":reason,"attempt":packet.attempt,"records":packet.records.len(),
        "ageSeconds":now().saturating_sub(packet.observed),"sha256":s.sha256})
    );
}

fn pinned(dir: &Path, s: &Source) -> Result<Packet, String> {
    let digest = s.sha256.as_deref().ok_or("missing observation pin")?;
    let bytes = plan::read(&dir.join(format!("{digest}.json")), 32 * 1024 * 1024)?;
    if hex(&bytes) != digest {
        return Err("observation digest mismatch".into());
    }
    codec::decode(&bytes)
}

fn facts(p: &Packet, timestamped: bool) -> BTreeMap<(&str, &str), (Option<u64>, &Value)> {
    p.records
        .iter()
        .map(|r| {
            (
                (r.kind.as_str(), r.external_id.as_str()),
                (timestamped.then_some(r.observed), &r.data),
            )
        })
        .collect()
}

fn frames(p: Packet, timestamped: bool) -> Result<Vec<Value>, String> {
    p.records
        .into_iter()
        .map(|row| {
            let mut msg = json!({"type":"record","kind":row.kind,"externalId":row.external_id});
            if timestamped {
                msg["observed_at"] = json!(rfc3339(row.observed));
            }
            msg["data"] = row.data;
            if !seikika_model::schema::connector_messages().is_valid(&msg) {
                return Err("invalid observation connector record".into());
            }
            Ok(msg)
        })
        .collect()
}

type Inputs = (
    PathBuf,
    seikika_model::Manifest,
    seikika_store::InputSnapshot,
);

pub(super) fn check_environment() -> Result<(), String> {
    if [
        "SEIKIKA_INTERNAL_SELF_PLAN",
        "SEIKIKA_INTERNAL_SELF_SHA256",
        "SEIKIKA_INTERNAL_SELF_CAPTURE",
        "SEIKIKA_CONNECTOR_CONFIG_OVERRIDES",
    ]
    .iter()
    .any(|k| std::env::var_os(k).is_some())
    {
        return Err(
            "observations are incompatible with connector overrides and the internal pilot".into(),
        );
    }
    Ok(())
}

/// Assessment consumers may only replay complete, independently pinned inputs.
#[derive(clap::Args)]
pub(crate) struct Replay {
    #[command(flatten)]
    bundle: super::bundle::Reader,
    /// Trusted observation plan. Never starts measurement jobs.
    #[arg(long, requires_all=["observation_state","observations_sha256"], conflicts_with="fixtures")]
    observations: Option<PathBuf>,
    /// Independently expected source snapshot as SCHEME:VALUE.
    #[arg(long, requires = "observations")]
    observation_state: Option<String>,
    /// Trusted SHA-256 of the exact plan bytes, supplied by the controller.
    #[arg(long, requires = "observations")]
    observations_sha256: Option<String>,
}

#[derive(Default)]
pub(crate) struct Trace {
    pub(crate) frozen: Option<crate::assess::FrozenDocuments>,
    digest: Option<String>,
    packets: BTreeMap<String, Value>,
}

impl Trace {
    pub(crate) fn for_subject(
        &self,
        id: &str,
        entity: &seikika_derive::Entity,
        rubric: &seikika_model::manifest::Rubric,
    ) -> Option<Value> {
        let digest = self.digest.as_ref()?;
        let rows: Vec<_> = entity
            .records
            .iter()
            .map(|(connector, kind, id)| {
                let mut record = json!({"connector":connector,"kind":kind,"externalId":id});
                if self.frozen.is_none() {
                    record["packet"] = json!(self.packets.get(connector));
                }
                record
            })
            .collect();
        let criteria: BTreeMap<_, _> = rubric
            .criteria
            .iter()
            .map(|c| {
                let fields: Vec<&str> = if c.evidence_fields.is_empty() {
                    vec![rubric.subject()]
                } else {
                    c.evidence_fields.iter().map(String::as_str).collect()
                };
                let input =
                    seikika_connect::assessment::criterion_input(rubric, c, id, &entity.fields);
                (&c.name, json!({"fields":fields,"inputHash":input}))
            })
            .collect();
        let key = if self.frozen.is_some() {
            "inputBundleSha256"
        } else {
            "planSha256"
        };
        Some(
            json!({(key):digest,"criteria":criteria,"records":rows,"fieldSources":entity.provenance}),
        )
    }
}

impl Replay {
    pub(crate) fn digest(&self) -> Option<&str> {
        self.observations_sha256
            .as_deref()
            .or_else(|| self.bundle_digest())
    }

    pub(crate) fn protect_output(&self, output: &Path) -> Result<(), String> {
        self.bundle.protect_output(output)
    }

    pub(crate) fn bundle_digest(&self) -> Option<&str> {
        self.bundle.digest()
    }

    pub(crate) fn load(
        &self,
        path: &Path,
        skip: &[String],
        fixtures: bool,
        trace: &mut Trace,
    ) -> Result<Option<Inputs>, String> {
        if self.bundle.requested() {
            let digest = self
                .bundle_digest()
                .ok_or("use --input-state with --replay-inputs and a trusted digest")?;
            let (root, manifest, inputs, documents) = self.bundle.load(path, skip, fixtures)?;
            trace.frozen = Some(crate::assess::FrozenDocuments::decode(&documents)?);
            trace.digest = Some(digest.to_owned());
            return Ok(Some((root, manifest, inputs)));
        }
        let Some(file) = &self.observations else {
            return Ok(None);
        };
        check_environment()?;
        let digest = self.digest().ok_or("missing trusted plan digest")?;
        let plan = Plan::load(file, Some(digest))?;
        let src = seikika_model::load::load(path).map_err(|e| e.to_string())?;
        let m = crate::portal::manifest_from(&src)?;
        let state = self
            .observation_state
            .as_deref()
            .ok_or("missing observation state")?;
        let jobs = plan.bind(&m, skip, state)?;
        let dir = file.parent().ok_or("missing observation directory")?;
        let snapshot = evaluate(
            &plan,
            &jobs,
            dir,
            Collection::RequireExisting,
            &src.root,
            Some(trace),
        )?;
        trace.digest = Some(digest.to_owned());
        Ok(Some((src.root, m, snapshot)))
    }
}

pub(super) fn collect(o: &Options) -> Result<Inputs, String> {
    check_environment()?;
    let args = &o.portable;
    let src = seikika_model::load::load(&o.path).map_err(|e| e.to_string())?;
    let m = crate::portal::manifest_from(&src)?;
    if (o.html.is_some() || matches!(o.output.as_deref(), Some("html" | "web" | "snapshot")))
        && (m.portal.identity.is_some()
            || m.federation.iter().any(|f| !f.report_sources.is_empty()))
    {
        return Err("observation reports cannot execute identity or federation publication hooks. Use -o json without --html".into());
    }
    let file = args
        .observations
        .as_ref()
        .ok_or("missing observation plan")?;
    let mut plan = Plan::load(file, args.observations_sha256.as_deref())?;
    let state = args
        .observation_state
        .as_deref()
        .ok_or("missing observation state")?;
    let jobs = plan.bind(&m, &o.skip, state)?;
    let mut mode = args.collection.unwrap_or(Collection::RequireExisting);
    let mut dir = file.parent().ok_or("missing observation directory")?;
    if let Some(dest) = &args.capture_observations {
        if mode != Collection::Live {
            return Err("--capture-observations requires --collection live".into());
        }
        plan = capture::acquire(&plan, &jobs, dest, &src.root)?;
        dir = dest;
        mode = Collection::RequireExisting;
    }
    let snapshot = evaluate(&plan, &jobs, dir, mode, &src.root, None)?;
    Ok((src.root, m, snapshot))
}

fn evaluate(
    plan: &Plan,
    jobs: &[&Connector],
    dir: &Path,
    mode: Collection,
    root: &Path,
    mut trace: Option<&mut Trace>,
) -> Result<seikika_store::InputSnapshot, String> {
    // Validate all imported inputs before dispatching any permitted live work.
    let mut packets = Vec::new();
    for s in &plan.sources {
        let item = match (mode, s.sha256.is_some()) {
            (Collection::Live, true) => {
                return Err("live collection expects unpinned sources".into());
            }
            (Collection::Live | Collection::PreferExisting, false) => None,
            _ => {
                let p = pinned(dir, s).map_err(|e| format!("connector {}: {e}", s.connector))?;
                s.validate(plan, &p, now())?;
                Some(p)
            }
        };
        packets.push(item);
    }
    let mut store = seikika_store::MemStore::new();
    let mut selected = Vec::new();
    for ((s, c), packet) in plan.sources.iter().zip(jobs).zip(packets) {
        let result = match packet {
            Some(p) if mode == Collection::ObserveOnly => {
                let live = capture::run(plan, s, c, root)?;
                s.validate(plan, &live, now())?;
                s.validate(plan, &p, now())?;
                if facts(&p, s.timestamped) != facts(&live, s.timestamped) {
                    return Err(format!("observation drift for {}", c.name));
                }
                explain(s, &p, "compared", "live facts match");
                let mut executed = s.clone();
                executed.sha256 = None;
                explain(&executed, &live, "executed", "independent live comparison");
                live
            }
            Some(p) => {
                explain(s, &p, "reused", "verified packet");
                p
            }
            None => {
                let live = capture::run(plan, s, c, root)?;
                s.validate(plan, &live, now())?;
                explain(
                    s,
                    &live,
                    "executed",
                    if mode == Collection::Live {
                        "live requested"
                    } else {
                        "no pin supplied"
                    },
                );
                live
            }
        };
        selected.push(result);
    }
    let at = now();
    for (s, p) in plan.sources.iter().zip(selected) {
        s.validate(plan, &p, at)?;
        if let Some(trace) = trace.as_deref_mut() {
            trace.packets.insert(s.connector.clone(),json!({
                "sha256":s.sha256,"issuer":p.issuer,"id":p.id,"attempt":p.attempt,"task":p.task,
                "artifact":p.artifact,"procedure":p.procedure,"observed":p.observed,"state":p.state,"scope":p.scope
            }));
        }
        store.ingest(&s.connector, &frames(p, s.timestamped)?);
    }
    Ok(store.snapshot())
}
