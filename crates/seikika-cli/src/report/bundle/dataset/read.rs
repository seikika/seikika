//! Walk the local plan. A file can neither add a portal nor change which
//! directory, connector, publication policy or assessment grant is used.
use super::super::Entry;
use super::trust::Trust;
use super::{
    InputSnapshot, Node, Options, Path, Reader, Ready, io::Files, now, observations, profiles,
    roster, sort_records, standalone, wire::*,
};
use std::collections::BTreeMap;

pub(in crate::report::bundle) struct Incoming {
    trust: Trust,
    files: Files,
    root: Index,
}

impl Incoming {
    pub(in crate::report::bundle) fn open(dir: &Path, reader: &Reader) -> Result<Self, String> {
        let mut files = Files::with_origin(dir, reader.dataset_origin.as_deref())?;
        let trust = Trust::load(dir, reader)?;
        let bytes = files.root(trust.digest())?;
        let root = Index::parse(&bytes)?;
        if root.identity.state != State::new(reader.state()?)? {
            return Err("dataset source state differs".into());
        }
        let age = now()
            .checked_sub(root.identity.created_at)
            .ok_or("future dataset")?;
        let limit = reader.max_input_age.ok_or("missing age limit")?;
        files.expire_at(root.identity.created_at.saturating_add(limit));
        if age > limit {
            return Err("expired dataset".into());
        }
        Ok(Self { files, root, trust })
    }

    pub(in crate::report::bundle) fn tree(&self) -> bool {
        self.root.snapshot.as_ref().is_some_and(|s| s.tree)
    }

    pub(super) fn admit(mut self, o: &Options, nodes: &[Node]) -> Result<Vec<Ready>, String> {
        if self.root.snapshot.is_some() {
            if o.export.dataset_plan.is_some() {
                return Err("expected a packet-only dataset".into());
            }
            return self.full(nodes, &o.skip, o.fixtures);
        }
        let [node] = nodes else {
            return Err("standalone dataset expects one portal".into());
        };
        self.trust.roster(nodes)?;
        let digest = self.trust.digest().to_owned();
        self.trust.verify(node, &self.root, &digest)?;
        if self.root.portal != node.manifest.portal.name || self.root.parts.is_empty() {
            return Err("expected a nonempty dataset for this portal".into());
        }
        let mut parts = Parts::new(&mut self.files, self.root.parts);
        let ready = if let Some(plan) = &o.export.dataset_plan {
            let mut packets = BTreeMap::new();
            for source in roster(node, &o.skip) {
                packets.insert(source.to_string(), parts.take(PACKET, source)?);
            }
            parts.finish()?;
            observations(o, node, &self.root.identity, plan, &packets)
        } else {
            let records = parts.records(node, &o.skip)?;
            parts.finish()?;
            standalone(o, node, records)
        }?;
        for item in &ready {
            self.trust.rows(node, &item.inputs)?;
        }
        self.trust.finish(now())?;
        Ok(ready)
    }

    pub(in crate::report::bundle) fn full(
        mut self,
        nodes: &[Node],
        skip: &[String],
        fixtures: bool,
    ) -> Result<Vec<Ready>, String> {
        let tree = self.tree();
        let id = self.root.identity.clone();
        self.trust.roster(nodes)?;
        let mut pending = BTreeMap::from([(0, (self.root, self.trust.digest().to_owned()))]);
        let mut children: BTreeMap<usize, Vec<(usize, &str)>> = BTreeMap::new();
        for (index, node) in nodes.iter().enumerate() {
            if let Some(parent) = node.parent {
                children.entry(parent).or_default().push((index, &node.key));
            }
        }
        let mut ready = Vec::with_capacity(nodes.len());
        for (index, node) in nodes.iter().enumerate() {
            let (manifest, digest) = pending.remove(&index).ok_or("missing child dataset")?;
            self.trust.verify(node, &manifest, &digest)?;
            if (!self.trust.active() && manifest.identity != id)
                || manifest.portal != node.manifest.portal.name
            {
                return Err("dataset component identity differs".into());
            }
            let meta = manifest
                .snapshot
                .ok_or("expected a full snapshot for each portal")?;
            if meta.tree != tree || meta.skip != skip || meta.fixtures != fixtures {
                return Err("dataset selection differs".into());
            }
            let mut parts = Parts::new(&mut self.files, manifest.parts);
            for (i, key) in children.remove(&index).unwrap_or_default() {
                pending.insert(i, parts.child(key)?);
            }
            let entry = parts.entry(node, meta)?;
            self.trust.rows(node, &entry.snapshot)?;
            parts.finish()?;
            ready.push(
                entry
                    .bind(node, skip, fixtures)
                    .map_err(|e| format!("{}: {e}", node.source))?,
            );
        }
        self.trust.finish(now())?;
        Ok(ready)
    }
}

struct Parts<'a> {
    files: &'a mut Files,
    hashes: BTreeMap<(String, String), String>,
}

impl<'a> Parts<'a> {
    fn new(files: &'a mut Files, parts: Vec<Part>) -> Self {
        Self {
            files,
            hashes: parts
                .into_iter()
                .map(|p| ((p.kind, p.source), p.sha256))
                .collect(),
        }
    }

    fn take(&mut self, kind: &str, source: &str) -> Result<Vec<u8>, String> {
        let sha = self
            .hashes
            .remove(&(kind.into(), source.into()))
            .ok_or_else(|| format!("missing {kind} part for {source}"))?;
        self.files.part(&sha, extension(kind)?)
    }

    fn child(&mut self, source: &str) -> Result<(Index, String), String> {
        let sha = self
            .hashes
            .remove(&(DATASET.into(), source.into()))
            .ok_or_else(|| format!("missing {DATASET} part for {source}"))?;
        let bytes = self.files.part(&sha, extension(DATASET)?)?;
        Ok((Index::parse(&bytes)?, sha))
    }

    fn finish(self) -> Result<(), String> {
        if !self.hashes.is_empty() {
            return Err("unexpected dataset part".into());
        }
        Ok(())
    }

    fn records(
        &mut self,
        node: &Node,
        skip: &[String],
    ) -> Result<Vec<seikika_store::Record>, String> {
        let mut records = Vec::new();
        for source in roster(node, skip) {
            records.extend(profiles::read_records(
                source,
                &self.take(RECORDS, source)?,
            )?);
        }
        Ok(records)
    }

    fn entry(&mut self, node: &Node, meta: Snapshot) -> Result<Entry, String> {
        let mut records = self.records(node, &meta.skip)?;
        sort_records(&mut records);
        let mut native = profiles::read_native(&self.take(NATIVE, ".")?)?;
        native.sort_by(|a, b| (&a.entity, &a.field).cmp(&(&b.entity, &b.field)));
        let inputs = InputSnapshot {
            version: meta.version,
            records,
            native,
        };
        Ok(Entry {
            source: node.source.clone(),
            definition: meta.definition,
            store_epoch: meta.epoch,
            snapshot: inputs,
            assessments: profiles::read_assessments(&self.take(ASSESSMENTS, ".")?)?,
            publications: profiles::read_publications(&self.take(PUBLICATIONS, ".")?)?,
        })
    }
}
