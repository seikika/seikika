//! Applying a case's `patch` to a scenario document, for the internal corpus of failing
//! configurations (crates/seikika-org/tests/failing) and the tests that replay it.

use serde_json::Value;

/// Apply `patch` to `doc`. Each key is a JSON pointer: a value sets it, `null` removes it, and a
/// key with a leading `+` appends the value to the list at that pointer. `~1` in the last
/// segment means `/`, so a key such as `jira/issue` can be named.
///
/// # Panics
/// On a pointer that names nothing: a case that patches nothing is a broken case.
pub fn apply(doc: &mut Value, patch: &serde_json::Map<String, Value>) {
    for (pointer, value) in patch {
        if let Some(list) = pointer.strip_prefix('+') {
            doc.pointer_mut(list)
                .unwrap_or_else(|| panic!("no list at {list}"))
                .as_array_mut()
                .unwrap_or_else(|| panic!("{list} is not a list"))
                .push(value.clone());
            continue;
        }
        let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
        let key = key.replace("~1", "/").replace("~0", "~");
        let parent = doc
            .pointer_mut(parent)
            .unwrap_or_else(|| panic!("no parent for {pointer}"));
        match parent {
            Value::Object(map) if value.is_null() => {
                assert!(map.remove(&key).is_some(), "nothing to remove at {pointer}");
            }
            Value::Object(map) => {
                map.insert(key, value.clone());
            }
            Value::Array(items) if value.is_null() => {
                items.remove(key.parse::<usize>().expect("a list index"));
            }
            Value::Array(items) => {
                items[key.parse::<usize>().expect("a list index")] = value.clone()
            }
            _ => panic!("{pointer}: parent is not a container"),
        }
    }
}
