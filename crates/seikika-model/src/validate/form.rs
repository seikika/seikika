//! The form-renderable subset of JSON Schema for action inputs (D58, docs/design/minimal-ui.md §4).
//! examples/reference-portal/tools/validate.py holds the same rules; `check:parity` compares them.

use super::Checker;
use crate::action_inputs::{declared, rules};
use crate::manifest::Manifest;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const FIELD_KEYS: &[&str] = &[
    "type",
    "title",
    "description",
    "default",
    "examples",
    "enum",
    "enumFrom",
    "enumNames",
    "minLength",
    "maxLength",
    "pattern",
    "format",
    "minimum",
    "maximum",
    "items",
    "minItems",
    "maxItems",
    "uniqueItems",
    "properties",
    "required",
    "x-seikika-widget",
    "x-seikika-placeholder",
    "x-seikika-entities",
];
/// Keywords of the whole form, only on an action's `inputs` itself.
const FORM_KEYS: &[&str] = &["allOf", "x-seikika-sections"];
const SCALAR: &[&str] = &["string", "integer", "number", "boolean"];

/// Where a schema sits in the form.
#[derive(Clone, Copy)]
struct Place {
    depth: usize,
    /// Under a condition, so options cannot be computed ahead for each entity.
    conditional: bool,
}

type Object = Map<String, Value>;

impl Checker {
    /// Action inputs must stay within what every form can show.
    pub(super) fn form_subset(&mut self, m: &Manifest) {
        for (ai, a) in m.actions.iter().enumerate() {
            let base = format!("/actions/{ai}/inputs");
            let label = format!("action {} inputs", a.name);
            if a.inputs.get("type").and_then(Value::as_str) != Some("object") {
                self.push(
                    "form.inputs",
                    base.clone(),
                    format!("action {}: inputs must be an object", a.name),
                );
            }
            let top = Place {
                depth: 0,
                conditional: false,
            };
            self.form_node(m, &a.inputs, &label, &base, top);
            self.form_conditions(m, &a.inputs, &label, &base);
            self.form_sections(&a.inputs, &label, &base);
        }
    }

    fn outside(&mut self, ptr: impl Into<String>, message: String) {
        self.push("form.subset", ptr.into(), message);
    }

    fn form_node(&mut self, m: &Manifest, node: &Value, label: &str, ptr: &str, at: Place) {
        let Some(obj) = node.as_object() else {
            self.outside(ptr, format!("{label}: must be a schema object"));
            return;
        };
        self.form_keys(obj, label, ptr, at);
        self.form_hints(m, obj, label, ptr);
        match obj.get("type").and_then(Value::as_str) {
            Some("object") => {
                if at.depth > 1 {
                    self.outside(
                        ptr,
                        format!("{label}: objects may be nested one level only"),
                    );
                }
                self.form_fields(m, node, label, ptr, at);
            }
            Some("array") => {
                let items = obj.get("items").and_then(Value::as_object);
                let item = items.and_then(|i| i.get("type")).and_then(Value::as_str);
                if !item.is_some_and(|t| SCALAR.contains(&t)) {
                    self.outside(ptr, format!("{label}: arrays must hold scalars"));
                }
                if let Some(items) = items {
                    let (label, ptr) = (format!("{label} items"), format!("{ptr}/items"));
                    self.form_hints(m, items, &label, &ptr);
                    self.form_options(items, &label, &ptr, at);
                }
            }
            Some(t) if SCALAR.contains(&t) => {}
            other => self.outside(ptr, format!("{label}: unsupported type {other:?}")),
        }
    }

    fn form_fields(&mut self, m: &Manifest, node: &Value, label: &str, ptr: &str, at: Place) {
        let props = node.get("properties").and_then(Value::as_object);
        for (name, sub) in props.into_iter().flatten() {
            let inside = Place {
                depth: at.depth + 1,
                ..at
            };
            self.form_node(
                m,
                sub,
                &format!("{label}.{name}"),
                &format!("{ptr}/properties/{name}"),
                inside,
            );
        }
    }

    fn form_keys(&mut self, obj: &Object, label: &str, ptr: &str, at: Place) {
        // A form never sends fields it doesn't show, so closing an object is within the subset.
        let closed = obj.get("type").and_then(Value::as_str) == Some("object")
            && obj.get("additionalProperties") == Some(&Value::Bool(false));
        let bad: Vec<&str> = obj
            .keys()
            .map(String::as_str)
            .filter(|k| {
                !(FIELD_KEYS.contains(k)
                    || at.depth == 0 && FORM_KEYS.contains(k)
                    || closed && *k == "additionalProperties")
            })
            .collect();
        if !bad.is_empty() {
            let hints: Vec<String> = bad
                .iter()
                .filter_map(|k| crate::split_value_hint(k, &obj[*k]))
                .collect();
            self.outside(
                ptr,
                if hints.is_empty() {
                    format!("{label}: keywords outside the form subset: {bad:?}")
                } else {
                    format!("{label}: {}", hints.join("; "))
                },
            );
        }
        if closed && at.depth == 0 && obj.contains_key("allOf") {
            self.outside(
                ptr,
                format!(
                    "{label}: `additionalProperties: false` refuses every input that `allOf` adds; \
                     leave it out, since inputs that are not declared are refused anyway"
                ),
            );
        }
        self.form_options(obj, label, ptr, at);
    }

    /// Options are computed for each entity ahead of the request, before any condition is known.
    fn form_options(&mut self, obj: &Object, label: &str, ptr: &str, at: Place) {
        if at.conditional && obj.contains_key("enumFrom") {
            self.outside(
                ptr,
                format!("{label}: `enumFrom` works on inputs that always apply; use `enum` under a condition"),
            );
        }
    }

    /// The keywords that only change how a value is shown or suggested.
    fn form_hints(&mut self, m: &Manifest, obj: &Object, label: &str, ptr: &str) {
        if let Some(names) = obj.get("enumNames") {
            let names = names.as_array().filter(|n| n.iter().all(Value::is_string));
            let values = obj.get("enum").and_then(Value::as_array);
            if names.is_none() || names.map(Vec::len) != values.map(Vec::len) {
                self.outside(
                    format!("{ptr}/enumNames"),
                    format!("{label}: `enumNames` must give one label for each value of `enum`"),
                );
            }
        }
        if obj
            .get("x-seikika-placeholder")
            .is_some_and(|p| !p.is_string())
        {
            self.outside(
                format!("{ptr}/x-seikika-placeholder"),
                format!("{label}: `x-seikika-placeholder` must be text"),
            );
        }
        let Some(entities) = obj.get("x-seikika-entities") else {
            return;
        };
        let ptr = format!("{ptr}/x-seikika-entities");
        if obj.get("type").and_then(Value::as_str) != Some("string") {
            self.outside(
                ptr.clone(),
                format!("{label}: `x-seikika-entities` belongs on a string, or on the `items` of a list of strings"),
            );
        }
        let kinds: Option<Vec<&str>> = entities
            .as_array()
            .filter(|k| !k.is_empty())
            .and_then(|k| k.iter().map(Value::as_str).collect());
        let Some(kinds) = kinds else {
            self.outside(
                ptr,
                format!("{label}: `x-seikika-entities` must list the kinds to suggest"),
            );
            return;
        };
        for (i, kind) in kinds.iter().enumerate() {
            if !m.kinds.iter().any(|k| k.name == *kind) {
                self.push(
                    "xref.kind",
                    format!("{ptr}/{i}"),
                    format!("{label}: `x-seikika-entities` names unknown kind {kind}"),
                );
            }
        }
    }

    /// `allOf: [{if, then, else?}]`: inputs that apply only while a condition holds.
    fn form_conditions(&mut self, m: &Manifest, inputs: &Value, label: &str, base: &str) {
        let Some(all) = inputs.get("allOf") else {
            return;
        };
        if !all.is_array() {
            self.outside(
                format!("{base}/allOf"),
                format!("{label}: `allOf` must be a list of {{if, then, else}}"),
            );
        }
        let known = declared(inputs);
        for (i, rule) in rules(inputs).enumerate() {
            let ptr = format!("{base}/allOf/{i}");
            let label = format!("{label}, condition {}", i + 1);
            let shape = rule.as_object().is_some_and(|r| {
                r.contains_key("if")
                    && r.contains_key("then")
                    && r.keys()
                        .all(|k| ["if", "then", "else"].contains(&k.as_str()))
            });
            if !shape {
                self.outside(
                    ptr,
                    format!("{label}: must have `if` and `then`, and may have `else`"),
                );
                continue;
            }
            self.form_condition(&rule["if"], &known, &label, &format!("{ptr}/if"));
            for key in ["then", "else"] {
                if let Some(branch) = rule.get(key) {
                    self.form_branch(m, branch, &known, &label, &format!("{ptr}/{key}"));
                }
            }
        }
    }

    fn form_branch(
        &mut self,
        m: &Manifest,
        branch: &Value,
        known: &BTreeSet<&str>,
        label: &str,
        ptr: &str,
    ) {
        let shape = branch
            .as_object()
            .is_some_and(|b| b.keys().all(|k| k == "properties" || k == "required"));
        if !shape {
            self.outside(
                ptr,
                format!("{label}: `then` and `else` take only `properties` and `required`"),
            );
            return;
        }
        self.form_names(branch, known, label, ptr);
        let at = Place {
            depth: 0,
            conditional: true,
        };
        self.form_fields(m, branch, label, ptr, at);
    }

    /// `required` in a condition or a branch names inputs the action has.
    fn form_names(&mut self, node: &Value, known: &BTreeSet<&str>, label: &str, ptr: &str) {
        let Some(required) = node.get("required") else {
            return;
        };
        let names: Option<Vec<&str>> = required
            .as_array()
            .and_then(|r| r.iter().map(Value::as_str).collect());
        match names {
            None => self.outside(
                format!("{ptr}/required"),
                format!("{label}: `required` must list input names"),
            ),
            Some(names) => {
                for name in names.iter().filter(|n| !known.contains(*n)) {
                    self.outside(
                        format!("{ptr}/required"),
                        format!("{label}: {name} is not an input of this action"),
                    );
                }
            }
        }
    }

    /// A condition compares inputs with constants, so a form can decide it while somebody types.
    fn form_condition(&mut self, node: &Value, known: &BTreeSet<&str>, label: &str, ptr: &str) {
        const KEYS: &[&str] = &["properties", "required", "allOf", "anyOf", "not"];
        let shape = node
            .as_object()
            .is_some_and(|c| !c.is_empty() && c.keys().all(|k| KEYS.contains(&k.as_str())));
        if !shape {
            self.outside(ptr, format!("{label}: a condition takes {KEYS:?}"));
            return;
        }
        self.form_names(node, known, label, ptr);
        if let Some(tests) = node.get("properties") {
            let ptr = format!("{ptr}/properties");
            let Some(tests) = tests.as_object() else {
                self.outside(ptr, format!("{label}: `properties` must name inputs"));
                return;
            };
            for (name, test) in tests {
                let ptr = format!("{ptr}/{name}");
                if !known.contains(name.as_str()) {
                    self.outside(
                        ptr.clone(),
                        format!("{label}: {name} is not an input of this action"),
                    );
                }
                let negated = test.as_object().filter(|t| t.len() == 1);
                if !compares(negated.and_then(|t| t.get("not")).unwrap_or(test)) {
                    self.outside(
                        ptr,
                        format!("{label}: {name} must be compared with `const`, `enum` or `not` around one of them"),
                    );
                }
            }
        }
        for key in ["allOf", "anyOf"] {
            match node.get(key) {
                None => {}
                Some(Value::Array(inner)) if !inner.is_empty() => {
                    for (i, c) in inner.iter().enumerate() {
                        self.form_condition(c, known, label, &format!("{ptr}/{key}/{i}"));
                    }
                }
                Some(_) => self.outside(
                    format!("{ptr}/{key}"),
                    format!("{label}: `{key}` must list conditions"),
                ),
            }
        }
        if let Some(inner) = node.get("not") {
            self.form_condition(inner, known, label, &format!("{ptr}/not"));
        }
    }

    /// `x-seikika-sections: [{title, description?, inputs}]`: the form's groups and their order.
    fn form_sections(&mut self, inputs: &Value, label: &str, base: &str) {
        let Some(sections) = inputs.get("x-seikika-sections") else {
            return;
        };
        let base = format!("{base}/x-seikika-sections");
        let Some(sections) = sections.as_array() else {
            self.outside(
                base,
                format!("{label}: `x-seikika-sections` must be a list"),
            );
            return;
        };
        let known = declared(inputs);
        let mut placed = BTreeSet::new();
        for (i, section) in sections.iter().enumerate() {
            let ptr = format!("{base}/{i}");
            let names: Option<Vec<&str>> = section
                .get("inputs")
                .and_then(Value::as_array)
                .and_then(|n| n.iter().map(Value::as_str).collect());
            let shape = section["title"].is_string()
                && section.get("description").is_none_or(Value::is_string)
                && section.as_object().is_some_and(|s| {
                    s.keys()
                        .all(|k| ["title", "description", "inputs"].contains(&k.as_str()))
                });
            let (true, Some(names)) = (shape, names) else {
                self.outside(
                    ptr,
                    format!("{label}: a section takes a `title`, the `inputs` it shows and a `description`"),
                );
                continue;
            };
            for (n, name) in names.iter().enumerate() {
                let ptr = format!("{ptr}/inputs/{n}");
                if !known.contains(name) {
                    self.outside(
                        ptr,
                        format!(
                            "{label}: a section shows {name}, which is not an input of this action"
                        ),
                    );
                } else if !placed.insert(*name) {
                    self.outside(ptr, format!("{label}: {name} is in two sections"));
                }
            }
        }
    }
}

/// `{const: …}` or `{enum: […]}`, alone.
fn compares(test: &Value) -> bool {
    test.as_object().is_some_and(|t| {
        t.len() == 1 && (t.contains_key("const") || t.get("enum").is_some_and(Value::is_array))
    })
}
