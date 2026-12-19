//! Fixed-length walks over resolved edges. Only materialize requested outbound indexes.
use super::incremental::Pass;
use seikika_expr::ExprValue;
use seikika_model::{Manifest, manifest::Kind};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type Neighbors<'a> = BTreeMap<&'a str, Vec<u32>>;
pub(super) type Paths = Result<Arc<Vec<Vec<u32>>>, &'static str>;

/// Keep the adjacency reads, including empty intermediate lists. The next
/// snapshot checks these before reusing ordinal paths. CEL cache keys still
/// use resolved entity IDs and the current base fields, never just ordinals.
pub(super) struct Memo {
    pub paths: Arc<Vec<Vec<u32>>>,
    reads: BTreeMap<(usize, u32), Vec<u32>>,
}
impl Memo {
    /// Check every prior adjacency read, including empty intermediate steps.
    pub fn unchanged(&self, graph: &Graph<'_>, steps: &[String]) -> bool {
        self.reads
            .iter()
            .all(|(&(step, node), old)| graph.neighbors(node, &steps[step]) == old.as_slice())
    }
}
pub(super) type Routes<'a> = BTreeMap<&'a str, Paths>;

pub(super) struct Graph<'a> {
    inbound: &'a [Neighbors<'a>],
    outbound: Vec<Neighbors<'a>>,
}

impl<'a> Graph<'a> {
    /// Build the outbound index only for relations used by a forward step.
    pub fn new(manifest: &Manifest, inbound: &'a [Neighbors<'a>]) -> Self {
        let names: BTreeSet<_> = manifest
            .kinds
            .iter()
            .flat_map(|k| k.fields.values())
            .flat_map(|f| &f.traverse)
            .filter(|s| !s.starts_with('^'))
            .map(String::as_str)
            .collect();
        let mut outbound = Vec::new();
        if !names.is_empty() {
            outbound.resize_with(inbound.len(), Neighbors::new);
            for (target, relations) in inbound.iter().enumerate() {
                for (&name, sources) in relations {
                    if names.contains(name) {
                        for &source in sources {
                            outbound[source as usize]
                                .entry(name)
                                .or_default()
                                .push(target as u32);
                        }
                    }
                }
            }
        }
        Self { inbound, outbound }
    }

    /// Resolve the traversals on one entity, reusing validated walks when available.
    pub fn routes<'k>(&self, root: u32, kind: &'k Kind, pass: Option<&Pass>) -> Routes<'k> {
        kind.fields
            .iter()
            .filter(|(_, f)| !f.traverse.is_empty())
            .map(|(field, f)| {
                let value = match pass {
                    Some(pass) => pass.routes(self, root, &f.traverse),
                    None => self.walk(root, &f.traverse, None),
                };
                (field.as_str(), value)
            })
            .collect()
    }

    fn neighbors(&self, node: u32, step: &str) -> &[u32] {
        let (index, name) = match step.strip_prefix('^') {
            Some(name) => (self.inbound, name),
            None => (self.outbound.as_slice(), step),
        };
        index
            .get(node as usize)
            .and_then(|row| row.get(name))
            .map_or(&[], Vec::as_slice)
    }

    /// Record the neighbors visited by a new walk for later invalidation.
    pub fn fresh(&self, root: u32, steps: &[String]) -> Result<Memo, &'static str> {
        let mut reads = BTreeMap::new();
        let paths = self.walk(root, steps, Some(&mut reads))?;
        Ok(Memo { paths, reads })
    }

    fn walk(
        &self,
        root: u32,
        steps: &[String],
        mut reads: Option<&mut BTreeMap<(usize, u32), Vec<u32>>>,
    ) -> Paths {
        if !(1..=6).contains(&steps.len()) {
            return Err("expected one to six relation steps");
        }
        let mut remaining = 16384;
        let mut paths = vec![Vec::new()];
        for (depth, step) in steps.iter().enumerate() {
            let mut next = Vec::new();
            for path in paths {
                let source = path.last().copied().unwrap_or(root);
                let neighbors = self.neighbors(source, step);
                if neighbors.len() > remaining {
                    return Err("traversal exceeds 16384 edge visits");
                }
                remaining -= neighbors.len();
                if let Some(trace) = reads.as_mut() {
                    trace
                        .entry((depth, source))
                        .or_insert_with(|| neighbors.to_vec());
                }
                for &neighbor in neighbors {
                    let mut extended = path.clone();
                    extended.push(neighbor);
                    next.push(extended);
                }
            }
            paths = next;
        }
        Ok(Arc::new(paths))
    }
}

pub(super) fn values(paths: &[Vec<u32>], base: &[ExprValue]) -> ExprValue {
    ExprValue::list(
        paths
            .iter()
            .map(|path| ExprValue::list(path.iter().map(|&i| base[i as usize].clone()))),
    )
}

#[test]
fn overflow_never_returns_partial_paths() {
    let incoming = [BTreeMap::from([("self", vec![0; 16385])])];
    let graph = Graph {
        inbound: &incoming,
        outbound: Vec::new(),
    };
    assert!(graph.walk(0, &["^self".into()], None).is_err());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_is_inclusive_and_counts_all_levels() {
        let incoming = [BTreeMap::from([("branch", vec![0; 128]), ("one", vec![0])])];
        let graph = Graph {
            inbound: &incoming,
            outbound: Vec::new(),
        };
        let branch = "^branch".to_owned();
        assert!(graph.fresh(0, &[branch.clone(), branch]).is_err());
        let exact = [BTreeMap::from([("edge", vec![0; 16_384])])];
        let graph = Graph {
            inbound: &exact,
            outbound: Vec::new(),
        };
        assert_eq!(
            graph.fresh(0, &["^edge".into()]).unwrap().paths.len(),
            16_384
        );
        assert!(graph.walk(0, &[], None).is_err());
        assert!(graph.walk(0, &vec!["^edge".into(); 7], None).is_err());
    }

    #[test]
    fn every_three_vertex_graph_matches_independent_edge_scan() {
        // All 2^9 graphs, including self edges, disconnected vertices and diamonds.
        // Enumerate vertex triples directly. Never consult the index for the oracle.
        let model: Manifest = serde_json::from_value(serde_json::json!({
            "apiVersion":"seikika.com/v1alpha1",
            "portal":{"name":"test","owner":"group:test","seikika":"0.1"},
            "kinds":[{"name":"Demo","identityFrom":["connector:x"],"sources":{"default":["connector:x"]},"fields":{"target":{"type":"list",
                "traverse":["edge"], "computed":"paths"}}}]
        }))
        .unwrap();
        for mask in 0_u32..512 {
            let has = |a: u32, b: u32| mask & (1 << (3 * a + b)) != 0;
            let incoming: Vec<_> = (0..3)
                .map(|b| BTreeMap::from([("edge", (0..3).filter(|&a| has(a, b)).collect())]))
                .collect();
            let graph = Graph::new(&model, &incoming);
            for root in 0..3 {
                for direction in 0..8 {
                    let steps: Vec<String> = (0..3)
                        .map(|i| {
                            if direction & (1 << i) == 0 {
                                "edge"
                            } else {
                                "^edge"
                            }
                            .into()
                        })
                        .collect();
                    let matches = |i: usize, a, b| {
                        if steps[i] == "edge" {
                            has(a, b)
                        } else {
                            has(b, a)
                        }
                    };
                    let mut expected = Vec::new();
                    for a in 0..3 {
                        for b in 0..3 {
                            for c in 0..3 {
                                if matches(0, root, a) && matches(1, a, b) && matches(2, b, c) {
                                    expected.push(vec![a, b, c]);
                                }
                            }
                        }
                    }
                    let result = graph.fresh(root, &steps).unwrap();
                    assert_eq!(
                        *result.paths, expected,
                        "graph {mask}, {steps:?}, root {root}"
                    );
                    assert!(result.unchanged(&graph, &steps));
                }
            }
        }
    }
}
