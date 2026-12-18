//! A private checkpoint of the inputs to offline derivation. No packet may
//! choose a connector, child, file or policy. Only the trusted local plan does.
mod codec;
mod dataset;
pub(crate) use dataset::Export;
mod paths;
mod planner;
mod stores;
use stores::Stores;

use super::{
    Options,
    tree::{self, Node},
};
use crate::install::hex;
use seikika_api::report::ReportPublications;
use seikika_connect::hub::now;
use seikika_model::{Manifest, reserved};
use seikika_store::InputSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

const FORMAT: &str = concat!("private-inputs-1/", env!("CARGO_PKG_VERSION"));
const LIMIT: u64 = 128 * 1024 * 1024;

/// Replay options shared by reports and assessment consumers.
#[derive(clap::Args)]
pub(crate) struct Reader {
    /// Read a private input bundle from the same trusted operator. No live fallback.
    #[arg(long, value_name="FILE", group="input_replay", requires_all=["inputs_sha256","input_state","max_input_age"], conflicts_with="observations")]
    replay_inputs: Option<PathBuf>,
    /// Read a portable dataset directory, with no live fallback. Add --dataset-grants for independent publishers.
    #[arg(long,value_name="DIR",group="input_replay",requires_all=["inputs_sha256","input_state","max_input_age"],conflicts_with="observations")]
    dataset: Option<PathBuf>,
    /// Fetch missing blobs into --dataset from trusted operator settings. Recheck all cached bytes.
    #[arg(long, value_name = "FILE", requires = "dataset")]
    dataset_origin: Option<PathBuf>,
    /// Require local per-component grants and detached publisher signatures, including at the root.
    #[arg(long, value_name = "FILE", requires = "dataset")]
    dataset_grants: Option<PathBuf>,
    /// Independently trusted SHA-256 of dataset.json or the entire private bundle.
    #[arg(long, requires = "input_replay")]
    inputs_sha256: Option<String>,
    /// Operator's expected snapshot identity (SCHEME:VALUE) at the root. Grants bind child states.
    #[arg(long)]
    input_state: Option<String>,
    /// Maximum seconds since capture began. Check source freshness separately.
    #[arg(long, value_name="SECONDS", requires="input_replay", value_parser=clap::value_parser!(u64).range(1..))]
    max_input_age: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    format: String,
    state: String,
    started: u64,
    fixtures: bool,
    tree: bool,
    skip: Vec<String>,
    nodes: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    source: String,
    definition: String,
    store_epoch: Option<String>,
    #[serde(with = "codec")]
    snapshot: InputSnapshot,
    assessments: Value,
    publications: Value,
}

pub(super) struct Ready {
    pub inputs: InputSnapshot,
    pub publications: ReportPublications,
    assessments: Value,
}

// Bind declarations before path expansion. Core jobs, package parameters
// and federation clones all embed worker-local paths in the loaded document.
// The original include entries also preserve the authority to supply reviews.
fn definition(node: &Node) -> Result<String, String> {
    let src = &node.loaded;
    let mut files = Vec::new();
    for name in std::iter::once(&src.manifest_file).chain(&src.included) {
        let file = src.root.join(name);
        // Package fragments use logical labels, covered by their package hash below.
        let digest = match std::fs::read(file) {
            Ok(bytes) => Some(hex(&bytes)),
            Err(e)
                if name.contains(':')
                    && !src.packages.is_empty()
                    && e.kind() == std::io::ErrorKind::NotFound =>
            {
                None
            }
            Err(e) => return Err(format!("reading portal declaration {name}: {e}")),
        };
        files.push((name, digest));
    }
    let packages: Vec<_> = src
        .packages
        .iter()
        .map(|dir| seikika_model::package::content_hash(dir))
        .collect();
    let grants: Vec<_> = node.manifest.review_sources.keys().collect();
    let bytes = serde_json::to_vec(&(files, packages, grants)).map_err(|e| e.to_string())?;
    Ok(hex(&bytes))
}

fn preflight(nodes: &[Node], skip: &[String], fixtures: bool) -> Result<(), String> {
    super::portable::check_environment()?;
    if fixtures && !skip.is_empty() {
        return Err("fixtures do not support skipping individual input sources".into());
    }
    if skip.iter().any(|s| {
        !nodes
            .iter()
            .any(|n| n.manifest.connectors.iter().any(|c| c.name == *s))
    }) {
        return Err("unknown skipped input source".into());
    }
    for node in nodes {
        let m = &node.manifest;
        if m.portal.identity.is_some()
            || m.federation
                .iter()
                .flat_map(|f| f.report_sources.values())
                .any(|s| s.publisher.is_some())
        {
            return Err(format!(
                "{}: input bundles cannot attest portal or publisher identities",
                node.source
            ));
        }
    }
    Ok(())
}

fn selection(node: &Node, skip: &[String], fixtures: bool, store: bool) -> Result<(), String> {
    if store && (fixtures || !skip.is_empty()) {
        return Err("store snapshots require a complete non-fixture selection".into());
    }
    if !fixtures
        && !store
        && node
            .manifest
            .connectors
            .iter()
            .any(|c| c.runtime != "in-image" && !skip.contains(&c.name))
    {
        return Err(format!(
            "{}: supply a store or explicitly skip remote push connectors for local capture",
            node.source
        ));
    }
    Ok(())
}

impl Entry {
    fn capture(
        node: &Node,
        o: &Options,
        stores: &Stores,
        schedule: &planner::Schedule,
        definition: String,
    ) -> Result<Self, String> {
        let root = &node.loaded.root;
        let m = &node.manifest;
        let (snapshot, store_epoch) = if stores.contains(&node.source) {
            let (inputs, epoch) = stores.capture(&node.source)?;
            (inputs, Some(epoch))
        } else {
            let cwd = o.tree.then_some(node.directory.as_path());
            let store = super::inputs(
                o.fixtures,
                &o.skip,
                root,
                m,
                cwd,
                Some(&schedule.batches(node)?),
            )
            .map_err(|e| e.message)?;
            (store.snapshot(), None)
        };
        let assessments = crate::assess::freeze_documents(root, m)?;
        let mut public = m.clone();
        if let Some(f) = &mut public.federation {
            use seikika_model::sources::Audience;
            f.report_sources
                .retain(|_, s| Audience::of(s).is_ok_and(|a| a == Audience::Public));
        }
        let publications = super::read_publications(root, &public).freeze_public()?;
        Ok(Self {
            source: node.source.clone(),
            definition,
            store_epoch,
            snapshot,
            assessments,
            publications,
        })
    }

    fn bind(self, node: &Node, skip: &[String], fixtures: bool) -> Result<Ready, String> {
        if self.source != node.source || self.definition != definition(node)? {
            return Err("input bundle component or portal definition changed".into());
        }
        let m = &node.manifest;
        let inputs = self.snapshot;
        codec::check(&inputs)?;
        selection(node, skip, fixtures, self.store_epoch.is_some())?;
        if let Some(epoch) = &self.store_epoch {
            if epoch.trim().is_empty()
                || epoch.chars().any(char::is_control)
                || inputs.native.iter().any(|n| n.revision == 0)
            {
                return Err("invalid input store epoch or native revision".into());
            }
        } else if !fixtures && !inputs.native.is_empty() {
            return Err("connector-only capture cannot supply native writes".into());
        }
        validate_records(m, &inputs, skip)?;
        crate::assess::validate_frozen_documents(m, &self.assessments)?;
        if !fixtures && !skip.iter().any(|name| name == reserved::ASSESSMENTS) {
            crate::assess::validate_assessment_records(m, &self.assessments, &inputs)?;
        }
        let publications =
            ReportPublications::from_frozen_public(&node.loaded.root, m, &self.publications)?;
        Ok(Ready {
            inputs,
            publications,
            assessments: self.assessments,
        })
    }
}

fn validate_records(m: &Manifest, inputs: &InputSnapshot, skip: &[String]) -> Result<(), String> {
    let clock = now();
    for row in &inputs.records {
        if let Some(at) = &row.observed_at
            && (!at.ends_with('Z')
                || seikika_connect::hub::parse_rfc3339(at).is_none_or(|t| t > clock))
        {
            return Err("input observation time must be UTC and cannot be in the future".into());
        }
        if skip.contains(&row.connector)
            || !m
                .connectors
                .iter()
                .any(|c| c.name == row.connector && c.records.contains(&row.kind))
        {
            return Err("input record is outside the selected connector and kind roster".into());
        }
    }
    Ok(())
}

fn parse(bytes: &[u8]) -> Result<Bundle, String> {
    let bundle: Bundle =
        serde_json::from_slice(bytes).map_err(|_| "invalid private input bundle")?;
    // Accept only the writer's exact encoding, including in nested arbitrary
    // JSON values. This rejects duplicate keys and ambiguous numeric encodings.
    if serde_json::to_vec(&bundle).map_err(|e| e.to_string())? != bytes {
        return Err("noncanonical input bundle".into());
    }
    Ok(bundle)
}

impl Reader {
    pub(crate) fn requested(&self) -> bool {
        self.input_state.is_some() || self.replay_inputs.is_some() || self.dataset.is_some()
    }
    pub(crate) fn digest(&self) -> Option<&str> {
        self.inputs_sha256.as_deref()
    }

    fn state(&self) -> Result<&str, String> {
        self.input_state
            .as_deref()
            .filter(|s| {
                s.len() <= 1024
                    && !s.chars().any(char::is_control)
                    && s.split_once(':').is_some_and(|(k, v)| {
                        !k.is_empty()
                            && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                            && !v.trim().is_empty()
                    })
            })
            .ok_or_else(|| "input state must be SCHEME:VALUE".into())
    }

    fn read(&self, path: &Path, skip: &[String], fixtures: bool) -> Result<Bundle, String> {
        super::portable::check_environment()?;
        if !path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= LIMIT)
        {
            return Err("expected a regular private input bundle up to 128 MiB".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT || self.digest() != Some(hex(&bytes).as_str()) {
            return Err("input bundle digest mismatch".into());
        }
        let bundle = parse(&bytes)?;
        if bundle.format != FORMAT
            || bundle.state != self.state()?
            || bundle.fixtures != fixtures
            || skip != bundle.skip
        {
            return Err("input bundle format, state, fixtures or skipped sources differ".into());
        }
        let age = now()
            .checked_sub(bundle.started)
            .ok_or("input bundle is from the future")?;
        if age > self.max_input_age.ok_or("missing input age policy")? {
            return Err("input bundle expired".into());
        }
        Ok(bundle)
    }

    pub(crate) fn load(
        &self,
        path: &Path,
        skip: &[String],
        fixtures: bool,
    ) -> Result<(PathBuf, Manifest, InputSnapshot, Value), String> {
        let (nodes, ready) = if let Some(dir) = &self.dataset {
            let incoming = dataset::Incoming::open(dir, self)?;
            let nodes = tree::plan(path, incoming.tree())?;
            preflight(&nodes, skip, fixtures)?;
            let ready = incoming.full(&nodes, skip, fixtures)?;
            (nodes, ready)
        } else {
            let file = self
                .replay_inputs
                .as_ref()
                .ok_or("expected --replay-inputs")?;
            let bundle = self.read(file, skip, fixtures)?;
            let nodes = tree::plan(path, bundle.tree)?;
            preflight(&nodes, skip, fixtures)?;
            let ready = bundle.bind(&nodes)?;
            (nodes, ready)
        };
        let root = nodes.into_iter().next().ok_or("missing root portal")?;
        let entry = ready.into_iter().next().ok_or("missing root inputs")?;
        Ok((
            root.loaded.root,
            root.manifest,
            entry.inputs,
            entry.assessments,
        ))
    }
}

impl Bundle {
    fn bind(self, nodes: &[Node]) -> Result<Vec<Ready>, String> {
        if nodes.len() != self.nodes.len() {
            return Err("incomplete input bundle component roster".into());
        }
        nodes
            .iter()
            .zip(self.nodes)
            .map(|(node, e)| {
                e.bind(node, &self.skip, self.fixtures)
                    .map_err(|e| format!("{}: {e}", node.source))
            })
            .collect()
    }
}

fn private_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    file.persist_noclobber(path)
        .map_err(|e| format!("saving private input bundle: {}", e.error))?;
    Ok(())
}

fn capture(o: &Options, nodes: &[Node]) -> Result<Bundle, String> {
    let stores = Stores::load(o.input_stores.as_deref(), nodes)?;
    for node in nodes {
        selection(node, &o.skip, o.fixtures, stores.contains(&node.source))?;
    }
    let definitions = nodes
        .iter()
        .map(definition)
        .collect::<Result<Vec<_>, _>>()?;
    let schedule = planner::Schedule::build(o, nodes, &definitions, &stores)?;
    let mut bundle = Bundle {
        format: FORMAT.into(),
        state: o.reader.state()?.into(),
        started: now(),
        fixtures: o.fixtures,
        tree: o.tree,
        skip: o.skip.clone(),
        nodes: nodes
            .iter()
            .zip(definitions)
            .map(|(n, d)| {
                Entry::capture(n, o, &stores, &schedule, d)
                    .map_err(|e| format!("{}: {e}", n.source))
            })
            .collect::<Result<_, _>>()?,
    };
    schedule.finish(o, &bundle, nodes)?;
    bundle.started = schedule.earliest(bundle.started);
    Ok(bundle)
}

pub(super) fn explain(o: &Options) -> std::process::ExitCode {
    match planner::preview(o) {
        Ok(plan) => {
            println!("{plan}");
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            println!(
                "{}",
                json!({"format":"seikika.input-plan/1","blocked":true,"reason":e})
            );
            std::process::ExitCode::from(2)
        }
    }
}

pub(super) fn prepare(o: &Options, nodes: &[Node]) -> Result<Vec<Ready>, String> {
    let reader = &o.reader;
    reader.state()?;
    preflight(nodes, &o.skip, o.fixtures)?;
    if reader.dataset.is_some() || o.export.requested() {
        return dataset::prepare(o, nodes);
    }
    if let Some(file) = &reader.replay_inputs {
        let bundle = reader.read(file, &o.skip, o.fixtures)?;
        if bundle.tree != o.tree {
            return Err("input bundle tree selection differs".into());
        }
        let result = bundle.bind(nodes)?;
        eprintln!(
            "{}",
            json!({"event":"inputs","outcome":"reused","sha256":reader.digest(),"portals":nodes.len()})
        );
        return Ok(result);
    }
    if o.input_plan.is_some() && o.capture_inputs.is_none() {
        return capture(o, nodes)?.bind(nodes);
    }
    let path = o
        .capture_inputs
        .as_ref()
        .ok_or("use --input-state with --capture-inputs or --replay-inputs")?;
    if path.symlink_metadata().is_ok() {
        return Err("use a new private input bundle file".into());
    }
    let bundle = capture(o, nodes)?;
    let bytes = serde_json::to_vec(&bundle).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("private input bundle exceeds 128 MiB".into());
    }
    let ready = parse(&bytes)?.bind(nodes)?;
    private_write(path, &bytes)?;
    eprintln!(
        "{}",
        json!({"event":"inputs","outcome":"captured","sha256":hex(&bytes),"portals":nodes.len()})
    );
    Ok(ready)
}

pub(super) fn validate_options(o: &Options) -> Result<(), String> {
    if o.cache
        || o.proposes_update()
        || o.against.is_some()
        || !o.accept.is_empty()
        || o.portable.enabled()
        || o.output.as_deref() == Some("standard")
    {
        return Err("private inputs require a read-only report without cache, observations or revision comparison".into());
    }
    if o.input_plan.is_none()
        && o.capture_inputs.is_none()
        && o.reader.replay_inputs.is_none()
        && o.reader.dataset.is_none()
        && !o.export.requested()
    {
        return Err("use --input-state with --capture-inputs or --replay-inputs".into());
    }
    o.export.validate(o)?;
    paths::check(o)
}
