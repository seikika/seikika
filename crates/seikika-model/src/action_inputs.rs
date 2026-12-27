//! Conditional action inputs (docs/design/minimal-ui.md §4): which inputs an action takes for the
//! values given so far, what each condition says in words, and the defaults that apply.
//!
//! An action's `inputs` may hold `allOf: [{if, then, else?}]`. JSON Schema already validates that;
//! it cannot say that an input applies only under a condition, nor fill a default.

use jsonschema::Validator;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// An action's inputs, with each condition compiled once.
pub struct ActionInputs<'a> {
    top: Option<&'a Map<String, Value>>,
    rules: Vec<Rule<'a>>,
}

/// One `{if, then, else?}`.
struct Rule<'a> {
    condition: &'a Value,
    validator: Option<Validator>,
    then: Option<&'a Value>,
    otherwise: Option<&'a Value>,
}

/// The conditional parts of an `inputs` schema, or nothing when it has none.
pub fn rules(inputs: &Value) -> impl Iterator<Item = &Value> {
    inputs
        .get("allOf")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn properties(schema: Option<&Value>) -> impl Iterator<Item = (&String, &Value)> {
    schema
        .and_then(|s| s.get("properties"))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}

/// Every input the schema declares, at the top level or under a condition.
pub fn declared(inputs: &Value) -> BTreeSet<&str> {
    properties(Some(inputs))
        .chain(
            rules(inputs).flat_map(|r| properties(r.get("then")).chain(properties(r.get("else")))),
        )
        .map(|(name, _)| name.as_str())
        .collect()
}

impl<'a> ActionInputs<'a> {
    /// Read an action's `inputs` schema.
    pub fn new(inputs: &'a Value) -> Self {
        Self {
            top: inputs.get("properties").and_then(Value::as_object),
            rules: rules(inputs)
                .filter_map(|r| {
                    let condition = r.get("if")?;
                    Some(Rule {
                        condition,
                        validator: crate::schema::compile_inputs(condition).ok(),
                        then: r.get("then"),
                        otherwise: r.get("else"),
                    })
                })
                .collect(),
        }
    }

    /// The branch of each condition that holds for `values`.
    fn branches(&self, values: &Map<String, Value>) -> Vec<&'a Value> {
        if self.rules.is_empty() {
            return Vec::new();
        }
        let values = Value::Object(values.clone());
        self.rules
            .iter()
            .filter_map(|r| match &r.validator {
                Some(v) if v.is_valid(&values) => r.then,
                Some(_) => r.otherwise,
                None => None,
            })
            .collect()
    }

    /// The inputs that apply for `values`, each with its declarations: the top level's first, then
    /// those of the conditions that hold, in the order the action lists them.
    pub fn active(&self, values: &Map<String, Value>) -> BTreeMap<&'a str, Vec<&'a Value>> {
        let mut out: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
        for (name, spec) in self.top.into_iter().flatten() {
            out.entry(name).or_default().push(spec);
        }
        for branch in self.branches(values) {
            for (name, spec) in properties(Some(branch)) {
                out.entry(name).or_default().push(spec);
            }
        }
        out
    }

    /// `given` plus the default of every input that applies and was left out. A default can make
    /// another condition hold, so this repeats until nothing changes. Where several declarations
    /// of an input give a default, the last one wins: a condition is more specific than the top level.
    pub fn with_defaults(&self, given: &Map<String, Value>) -> Map<String, Value> {
        let mut out = given.clone();
        // Each round settles at least one more condition, unless they contradict each other.
        for _ in 0..self.rules.len() + 2 {
            let mut next = given.clone();
            for (name, specs) in self.active(&out) {
                if given.contains_key(name) {
                    continue;
                }
                if let Some(d) = specs.iter().rev().find_map(|s| s.get("default")) {
                    next.insert(name.to_owned(), d.clone());
                }
            }
            if next == out {
                break;
            }
            out = next;
        }
        out
    }

    /// When a conditional input applies, in words: `provider is aws`. `None` for an input that
    /// always applies or that the action does not declare.
    pub fn when(&self, name: &str) -> Option<String> {
        if self.top.is_some_and(|t| t.contains_key(name)) {
            return None;
        }
        let has = |schema: Option<&Value>| properties(schema).any(|(n, _)| n == name);
        let mut found: Vec<String> = Vec::new();
        for r in &self.rules {
            for (branch, negated) in [(r.then, false), (r.otherwise, true)] {
                if has(branch) {
                    let text = condition_in_words(r.condition, negated);
                    if !found.contains(&text) {
                        found.push(text);
                    }
                }
            }
        }
        (!found.is_empty()).then(|| found.join(", or when "))
    }
}

/// A condition in words, `provider is aws`, or its opposite.
pub fn condition_in_words(condition: &Value, negated: bool) -> String {
    phrase(condition, negated).0
}

/// A condition or its opposite in words, and whether it has several parts.
fn phrase(condition: &Value, negated: bool) -> (String, bool) {
    let mut parts: Vec<(String, bool)> = Vec::new();
    let tests = condition.get("properties").and_then(Value::as_object);
    for (name, test) in tests.into_iter().flatten() {
        let (test, not) = match test.get("not") {
            Some(inner) => (inner, true),
            None => (test, false),
        };
        let is = if not == negated { "is" } else { "is not" };
        let values: Vec<String> = match (test.get("const"), test.get("enum")) {
            (Some(v), _) => vec![shown(v)],
            (None, Some(Value::Array(vs))) => vs.iter().map(shown).collect(),
            _ => continue,
        };
        parts.push((format!("{name} {is} {}", one_of(&values)), false));
    }
    let required = condition.get("required").and_then(Value::as_array);
    for name in required.into_iter().flatten().filter_map(Value::as_str) {
        if !tests.is_some_and(|t| t.contains_key(name)) {
            let is = if negated { "is not" } else { "is" };
            parts.push((format!("{name} {is} given"), false));
        }
    }
    for (key, together) in [("allOf", true), ("anyOf", false)] {
        if let Some(inner) = condition.get(key).and_then(Value::as_array) {
            let inner = inner.iter().map(|c| phrase(c, negated)).collect();
            parts.push(join(inner, if together == negated { "or" } else { "and" }));
        }
    }
    if let Some(inner) = condition.get("not") {
        parts.push(phrase(inner, !negated));
    }
    join(parts, if negated { "or" } else { "and" })
}

fn join(mut parts: Vec<(String, bool)>, word: &str) -> (String, bool) {
    if parts.len() == 1 {
        return parts.remove(0);
    }
    let text = parts
        .into_iter()
        .map(|(text, compound)| if compound { format!("({text})") } else { text })
        .collect::<Vec<_>>()
        .join(&format!(" {word} "));
    (text, true)
}

fn shown(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

fn one_of(values: &[String]) -> String {
    match values {
        [rest @ .., last] if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => values.concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn hosting() -> Value {
        json!({"type": "object", "properties": {"provider": {"type": "string", "default": "aws"}},
        "allOf": [
            {"if": {"properties": {"tier": {"const": "gold"}}, "required": ["tier"]},
             "then": {"properties": {"pager": {"type": "string", "default": "primary"}}}},
            {"if": {"properties": {"provider": {"const": "aws"}}},
             "then": {"properties": {"tier": {"type": "string", "default": "gold"},
                                     "region": {"type": "string", "default": "us-east-1"}}},
             "else": {"properties": {"region": {"type": "string", "default": "europe-west1"}}}}
        ]})
    }

    #[test]
    fn a_default_can_make_another_condition_hold() {
        let schema = hosting();
        let inputs = ActionInputs::new(&schema);
        // provider → tier → pager, although pager's condition is listed first.
        assert_eq!(
            Value::Object(inputs.with_defaults(&Map::new())),
            json!({"provider": "aws", "tier": "gold", "region": "us-east-1", "pager": "primary"})
        );
        assert_eq!(
            Value::Object(inputs.with_defaults(&map(json!({"provider": "gcp"})))),
            json!({"provider": "gcp", "region": "europe-west1"})
        );
        assert_eq!(
            Value::Object(inputs.with_defaults(&map(json!({"tier": "silver"})))),
            json!({"provider": "aws", "tier": "silver", "region": "us-east-1"})
        );
    }

    #[test]
    fn conditions_that_contradict_each_other_still_end() {
        let schema = json!({"type": "object", "allOf": [
            {"if": {"not": {"required": ["b"]}}, "then": {"properties": {"b": {"type": "string", "default": "x"}}}}]});
        let filled = ActionInputs::new(&schema).with_defaults(&Map::new());
        // The default takes away the condition that gives it, so either answer is right.
        assert!(filled.is_empty() || filled == map(json!({"b": "x"})));
    }

    #[test]
    fn only_a_condition_that_compiles_decides_anything() {
        let plain = json!({"type": "object", "properties": {"a": {"default": 1}}});
        let filled = ActionInputs::new(&plain).with_defaults(&Map::new());
        assert_eq!(filled, map(json!({"a": 1})));
        let schema = json!({"type": "object", "allOf": [
            {"if": {"type": 5}, "then": {"properties": {"a": {"default": 1}}},
             "else": {"properties": {"b": {"default": 2}}}}]});
        assert!(
            ActionInputs::new(&schema)
                .with_defaults(&Map::new())
                .is_empty()
        );
    }

    #[test]
    fn a_condition_reads_as_words() {
        let schema = hosting();
        let inputs = ActionInputs::new(&schema);
        assert_eq!(inputs.when("pager").unwrap(), "tier is gold");
        assert_eq!(
            inputs.when("region").unwrap(),
            "provider is aws, or when provider is not aws"
        );
        assert_eq!(inputs.when("provider"), None);
        assert_eq!(inputs.when("nothing"), None);
        for (condition, yes, no) in [
            (
                json!({"properties": {"a": {"enum": ["x", "y", "z"]}, "b": {"not": {"const": 2}}}}),
                "a is x, y or z and b is not 2",
                "a is not x, y or z or b is 2",
            ),
            (
                json!({"required": ["a"], "anyOf": [{"properties": {"b": {"const": true}}}, {"not": {"required": ["c"]}}]}),
                "a is given and (b is true or c is not given)",
                "a is not given or (b is not true and c is given)",
            ),
            // A test that has no words is left out.
            (
                json!({"properties": {"a": {"const": 1}, "b": {"minLength": 2}}}),
                "a is 1",
                "a is not 1",
            ),
        ] {
            assert_eq!(condition_in_words(&condition, false), yes);
            assert_eq!(condition_in_words(&condition, true), no);
        }
    }
}
