//! What plugs into the server: something a portal shows or answers that the server itself does not
//! know, such as documents, tool panels or workloads.
//!
//! The server depends on no capability. A capability's crate depends on this one, and the program
//! that serves the portal puts them together in [`Config::capabilities`](crate::Config). Each one runs in the server's
//! process, because who may see what it holds is decided on the snapshot a read is made against.
//!
//! This module is all that a capability may use: the [`Capability`] it implements, and the parts of
//! the server below that check permission, keep reads coherent and take turns.

pub use crate::access::{Caller, Guard, Reader, Visibility, redacted, withheld};
pub use crate::connectors::{RecordId, last_read};
pub use crate::live::{Question, Turns as LiveTurns, Unanswered, ask, reads};
pub use crate::reads::owner_is_visible;
pub use crate::routes::{
    coherent, missing_entity, of_snapshot, problem, snapshot_for, unkept, with_snapshot,
};
pub use crate::state::{AppState, Published};
pub use crate::turns::{TooMany, Turn, Turns};

use axum::Router;
use axum::http::{HeaderMap, Method, StatusCode};
use futures_util::future::BoxFuture;
use seikika_derive::{Derived, Diagnostic};
use seikika_model::Manifest;
use seikika_store::{InputSnapshot, Record};
use serde_json::Value;
use std::any::Any;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

/// Something that a portal shows or answers beside its catalog. Only [`Capability::routes`] and
/// [`Capability::project`] are needed.
pub trait Capability: fmt::Debug + Send + Sync {
    /// The routes it answers. Each checks for itself what the caller may see.
    fn routes(&self) -> Router<Arc<AppState>>;

    /// What it serves from one snapshot. It runs before the snapshot is published, off the threads
    /// that answer, and what it takes delays every change.
    fn project(&self, from: &Source) -> Projection;

    /// Whether a route waits on another system. The server then does not repeat the whole read when
    /// a new snapshot is published meanwhile, so the route checks permission in [`coherent`].
    fn waits(&self, _route: &str) -> bool {
        false
    }

    /// Work that reads would otherwise wait for, once the snapshot is published.
    fn prepare(&self, _published: &Published) {}

    /// Bring its gauges up to date. `age` is how old the snapshot is.
    fn measure(&self, _published: &Published, _age: Duration) {}

    /// Whether a portal is still filling up until these records are first read.
    fn fills(&self, _manifest: &Manifest, _connector: &str, _record: &str) -> bool {
        false
    }

    /// The records behind what `caller` may see on an entity, to read again when it is refreshed.
    fn records(
        &self,
        _state: &AppState,
        _published: &Published,
        _caller: &Caller,
        _entity: &str,
        _visible: Visibility,
    ) -> Vec<RecordId> {
        Vec::new()
    }

    /// Its tools for agents.
    fn tools(&self) -> Vec<Tool> {
        Vec::new()
    }
}

/// What a snapshot is made of.
pub struct Source<'a> {
    pub manifest: &'a Manifest,
    pub inputs: &'a InputSnapshot,
    pub derived: &'a Derived,
    /// The snapshot served now, to keep what has not changed.
    pub previous: Option<&'a Published>,
}

/// What a capability serves from one snapshot, and what an operator should know about it.
pub struct Projection {
    data: Data,
    diagnostics: Vec<Diagnostic>,
}

type Part = Arc<dyn Any + Send + Sync>;

enum Data {
    Ready(Part),
    /// Made of the records at these positions of [`Source::inputs`].
    Kept(Vec<usize>, Box<dyn FnOnce(Vec<Record>) -> Part>),
}

impl Projection {
    /// Reads find `data` by its type, as [`Published::part`].
    pub fn new<T: Any + Send + Sync>(data: T, diagnostics: Vec<Diagnostic>) -> Self {
        Projection {
            data: Data::Ready(Arc::new(data)),
            diagnostics,
        }
    }

    /// The same for data that holds whole records. It gets those at `positions` of
    /// [`Source::inputs`], in that order, without a copy if no other capability keeps them.
    pub fn of_records<T: Any + Send + Sync>(
        positions: Vec<usize>,
        data: impl FnOnce(Vec<Record>) -> T + 'static,
    ) -> Self {
        Projection {
            data: Data::Kept(positions, Box::new(|records| Arc::new(data(records)))),
            diagnostics: Vec::new(),
        }
    }
}

/// What the capabilities serve from one snapshot, by type.
#[derive(Default)]
pub struct Parts(Vec<Part>);

impl fmt::Debug for Parts {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Parts({})", self.0.len())
    }
}

impl Parts {
    /// Ask each capability in turn. Their diagnostics join those of `derived`.
    pub(crate) fn project(
        capabilities: &[Arc<dyn Capability>],
        manifest: &Manifest,
        inputs: InputSnapshot,
        derived: &mut Derived,
        previous: Option<&Published>,
    ) -> Self {
        let mut parts = Vec::with_capacity(capabilities.len());
        for capability in capabilities {
            let projection = capability.project(&Source {
                manifest,
                inputs: &inputs,
                derived,
                previous,
            });
            derived.diagnostics.extend(projection.diagnostics);
            parts.push(projection.data);
        }
        // All have read the records, so the last one to keep a record can have it.
        let mut wanted = vec![0_u32; inputs.records.len()];
        for data in &parts {
            if let Data::Kept(positions, _) = data {
                positions.iter().for_each(|&at| wanted[at] += 1);
            }
        }
        let records = inputs.records.into_iter().zip(&wanted);
        let mut records: Vec<_> = records.map(|(r, n)| (*n > 0).then_some(r)).collect();
        let mut hand_over = |at: usize| {
            wanted[at] -= 1;
            let record = &mut records[at];
            let last = wanted[at] == 0;
            if last { record.take() } else { record.clone() }
        };
        let parts = parts.into_iter().map(|data| match data {
            Data::Ready(part) => part,
            Data::Kept(at, data) => data(at.into_iter().filter_map(&mut hand_over).collect()),
        });
        Parts(parts.collect())
    }

    pub(crate) fn get<T: Any>(&self) -> Option<&T> {
        self.0.iter().find_map(|part| part.downcast_ref())
    }
}

/// A tool for agents: what it takes, what it answers, and how that reads.
pub struct Tool {
    /// The tool as `tools/list` gives it.
    pub definition: Value,
    pub call: for<'a> fn(&'a Rest<'a>, &'a Value) -> BoxFuture<'a, (StatusCode, Value)>,
    pub markdown: fn(&Value) -> String,
}

/// The portal's own HTTP API, as the agent's user.
pub struct Rest<'a> {
    pub(crate) state: &'a Arc<AppState>,
    pub(crate) headers: &'a HeaderMap,
}

impl Rest<'_> {
    /// The status and body of a read of `uri`.
    pub async fn get(&self, uri: String) -> (StatusCode, Value) {
        crate::mcp::call_rest(self.state, self.headers, Method::GET, uri, None).await
    }
}

/// `text` as one segment or value of a [`Rest`] address.
pub fn encoded(text: &str) -> String {
    crate::mcp::enc(text)
}

/// The tool of that name, if a capability has one.
pub(crate) fn tool(capabilities: &[Arc<dyn Capability>], name: &str) -> Option<Tool> {
    let mut tools = capabilities.iter().flat_map(|c| c.tools());
    tools.find(|tool| tool.definition["name"] == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Keeps the records at these positions.
    #[derive(Debug)]
    struct Keeps<const N: usize>(Vec<usize>);

    struct Kept<const N: usize>(Vec<Record>);

    impl<const N: usize> Capability for Keeps<N> {
        fn routes(&self) -> Router<Arc<AppState>> {
            Router::new()
        }

        fn project(&self, _: &Source) -> Projection {
            Projection::of_records(self.0.clone(), Kept::<N>)
        }
    }

    #[test]
    fn capabilities_that_keep_the_same_record_all_get_it() {
        let record = |id: &str| Record {
            connector: "c".into(),
            kind: "k".into(),
            external_id: id.into(),
            data: json!({"name": id}),
            observed_at: None,
        };
        let inputs = InputSnapshot {
            records: ["a", "b", "c", "d"].map(record).into(),
            ..Default::default()
        };
        let capabilities: [Arc<dyn Capability>; 2] = [
            Arc::new(Keeps::<0>(vec![0, 2])),
            Arc::new(Keeps::<1>(vec![2, 3])),
        ];
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "p", "title": "P", "owner": "group:g", "seikika": "0.17"},
        }))
        .unwrap();
        let parts = Parts::project(
            &capabilities,
            &manifest,
            inputs,
            &mut Derived::default(),
            None,
        );

        assert_eq!(
            parts.get::<Kept<0>>().unwrap().0,
            [record("a"), record("c")]
        );
        assert_eq!(
            parts.get::<Kept<1>>().unwrap().0,
            [record("c"), record("d")]
        );
    }
}
