//! What a portal shows beside its catalog. The server knows none of it: each module implements
//! [`Capability`], and uses nothing of the server but `seikika_api::capability`. The modules are
//! private, so the rest of this crate can only list them.

mod documents;
mod panels;
mod workloads;

use seikika_api::Published;
use seikika_api::capability::Capability;
use serde_json::{Value, json};
use std::sync::Arc;

/// Every capability, in the order they take their turns.
pub(crate) fn all() -> Vec<Arc<dyn Capability>> {
    vec![
        Arc::<documents::DocumentPages>::default(),
        Arc::<panels::ToolPanels>::default(),
        Arc::new(workloads::EntityWorkloads),
    ]
}

/// What a capability made of the snapshot. Only its own routes ask, and those exist only in a
/// server that runs it for every snapshot.
fn part<T: 'static>(published: &Published) -> &T {
    let part = published.part();
    part.expect("a capability is part of every snapshot its server publishes")
}

/// A tool that only reads one entity, as `tools/list` gives it.
fn reads_entity(name: &str, description: &str, more: Value, required: &[&str]) -> Value {
    let mut properties = json!({"id": {"type": "string",
        "description": "Entity id, e.g. repository:payments-api"}});
    if let (Some(all), Value::Object(more)) = (properties.as_object_mut(), more) {
        all.extend(more);
    }
    let required: Vec<&str> = ["id"].iter().chain(required).copied().collect();
    json!({"name": name, "description": description, "annotations": {"readOnlyHint": true},
           "inputSchema": {"type": "object", "properties": properties, "required": required}})
}

/// A tool's argument, or nothing.
fn arg<'a>(arguments: &'a Value, name: &str) -> &'a str {
    arguments[name].as_str().unwrap_or_default()
}
