//! Write immutable leaves before their parents and publish the root last.
use super::super::{Bundle, Entry, capture};
use super::{
    Identity, Node, Options, Path, Ready, io::Writer, observations, portable, profiles, roster,
    wire::*,
};
use std::collections::BTreeMap;

pub(super) fn export(
    o: &Options,
    nodes: &[Node],
    dir: &Path,
    id: Identity,
) -> Result<(Vec<Ready>, String), String> {
    let mut writer = Writer::new(dir)?;
    let (ready, root) = if let Some(plan) = &o.export.dataset_plan {
        let node = &nodes[0];
        let packets = portable::export_packets(
            plan,
            &node.manifest,
            &o.skip,
            o.reader.state()?,
            &id.scope,
            &id.issuer,
        )?;
        let ready = observations(o, node, &id, plan, &packets)?;
        let mut index = Index::new(id, node, None);
        for (name, bytes) in packets {
            index.add(&mut writer, PACKET, &name, &bytes)?;
        }
        (ready, index.encode()?)
    } else {
        let bundle = capture(o, nodes)?;
        let root = tree(&mut writer, nodes, &bundle, id)?;
        (bundle.bind(nodes)?, root)
    };
    Ok((ready, writer.finish(&root)?))
}

fn tree(
    writer: &mut Writer,
    nodes: &[Node],
    bundle: &Bundle,
    mut id: Identity,
) -> Result<Vec<u8>, String> {
    id.created_at = bundle.started;
    let mut children: BTreeMap<usize, Vec<Part>> = BTreeMap::new();
    for (i, node) in nodes.iter().enumerate().rev() {
        let entry = &bundle.nodes[i];
        let snapshot = Snapshot {
            definition: entry.definition.clone(),
            tree: bundle.tree,
            fixtures: bundle.fixtures,
            skip: bundle.skip.clone(),
            epoch: entry.store_epoch.clone(),
            version: entry.snapshot.version,
        };
        let mut index = Index::new(id.clone(), node, Some(snapshot));
        index.inputs(writer, node, entry, &bundle.skip)?;
        index.parts.extend(children.remove(&i).unwrap_or_default());
        let bytes = index.encode()?;
        let Some(parent) = node.parent else {
            return Ok(bytes);
        };
        children.entry(parent).or_default().push(Part {
            kind: DATASET.into(),
            source: node.key.clone(),
            sha256: writer.part(&bytes, "json")?,
        });
    }
    Err("missing dataset root".into())
}

impl Index {
    fn add(
        &mut self,
        writer: &mut Writer,
        kind: &str,
        source: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let sha256 = writer.part(bytes, extension(kind)?)?;
        self.parts.push(Part {
            kind: kind.into(),
            source: source.into(),
            sha256,
        });
        Ok(())
    }

    fn inputs(
        &mut self,
        writer: &mut Writer,
        node: &Node,
        entry: &Entry,
        skip: &[String],
    ) -> Result<(), String> {
        let inputs = &entry.snapshot;
        let mut groups = BTreeMap::new();
        for row in &inputs.records {
            groups
                .entry(row.connector.as_str())
                .or_insert_with(Vec::new)
                .push(row);
        }
        for source in roster(node, skip) {
            let rows = groups.remove(source).unwrap_or_default();
            self.add(writer, RECORDS, source, &profiles::records(&rows)?)?;
        }
        if !groups.is_empty() {
            return Err("unexpected connector in dataset export".into());
        }
        self.add(writer, NATIVE, ".", &profiles::native(&inputs.native)?)?;
        self.add(
            writer,
            ASSESSMENTS,
            ".",
            &profiles::assessments(&entry.assessments)?,
        )?;
        self.add(
            writer,
            PUBLICATIONS,
            ".",
            &profiles::publications(&entry.publications)?,
        )
    }
}
