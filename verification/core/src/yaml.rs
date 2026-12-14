//! Preserve YAML presentation until forbidden syntax and ambiguous scalars are rejected.
//! Deserializing directly into Rust strings loses this information.
use alloc::{format, string::String, string::ToString, vec::Vec};
use saphyr_parser::{Event, Parser, ScalarStyle};
use serde_json::{Map, Value};

fn numeric(s: &str) -> bool {
    let decimal = s.strip_prefix(['+', '-']).unwrap_or(s);
    let float =
        decimal.bytes().all(|b| b"0123456789eE.+-".contains(&b)) && s.parse::<f64>().is_ok();
    float
        || matches!(decimal, ".inf" | ".Inf" | ".INF")
        || matches!(s, ".nan" | ".NaN" | ".NAN")
        || s.strip_prefix("0o")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| matches!(b, b'0'..=b'7')))
        || s.strip_prefix("0x")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn plain(s: String) -> Result<Value, String> {
    match s.as_str() {
        "true" => Ok(Value::Bool(true)),
        "false" => Ok(Value::Bool(false)),
        "" | "null" | "Null" | "NULL" | "~" | "True" | "TRUE" | "False" | "FALSE" => {
            Err("use a quoted string, lowercase boolean or unsigned count".into())
        }
        _ if s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0')) => {
            s.parse::<u64>().map(Value::from).map_err(|e| e.to_string())
        }
        _ if numeric(&s) => Err("noncanonical YAML number".into()),
        _ => Ok(Value::String(s)),
    }
}

#[derive(Default)]
struct Object {
    fields: Map<String, Value>,
    key: Option<String>,
}
impl Object {
    fn push(&mut self, value: Value) -> Result<(), String> {
        if let Some(name) = self.key.take() {
            if self.fields.insert(name.clone(), value).is_some() {
                return Err(format!("duplicate YAML key {name}"));
            }
        } else if let Value::String(name) = value {
            if name == "<<" {
                return Err("merge keys are forbidden".into());
            }
            self.key = Some(name);
        } else {
            return Err("expected a string key".into());
        }
        Ok(())
    }
}

// Only mappings and scalars, with at most root / require / bound nesting.
// The parser handles escapes, comments and folded text. No alias expansion.
pub(crate) fn mapping(yaml: &str) -> Result<Value, String> {
    if yaml.starts_with('\u{feff}') || yaml.split(['\r', '\n']).any(|l| l.starts_with('%')) {
        return Err("BOM and YAML directives are forbidden".into());
    }
    let mut stack = Vec::<Object>::new();
    let mut root = None;
    for event in Parser::new_from_str(yaml) {
        let (event, _) = event.map_err(|e| e.to_string())?;
        let value = match event {
            Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => continue,
            Event::DocumentStart(_) if root.is_none() => continue,
            Event::MappingStart(0, None) if stack.len() < 3 => {
                stack.push(Object::default());
                continue;
            }
            Event::MappingEnd => Value::Object(stack.pop().ok_or("unmatched mapping")?.fields),
            Event::Scalar(s, ScalarStyle::Plain, 0, None) => plain(s.into_owned())?,
            Event::Scalar(s, _, 0, None) => Value::String(s.into_owned()),
            _ => {
                return Err(
                    "expected a single untagged YAML mapping without aliases or anchors".into(),
                );
            }
        };
        if let Some(parent) = stack.last_mut() {
            parent.push(value)?;
        } else {
            root = Some(value);
        }
    }
    root.ok_or_else(|| "missing clause".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_spelling_matters_before_deserialization() {
        assert_eq!(mapping("field: '01'").unwrap()["field"], "01");
        assert_eq!(mapping("field: on").unwrap()["field"], "on");
        assert_eq!(mapping("field: --1").unwrap()["field"], "--1");
        assert_eq!(
            mapping("field: 18446744073709551615").unwrap()["field"],
            u64::MAX
        );
        for invalid in [
            "01",
            "-0",
            "18446744073709551616",
            "1e1",
            "!!str 1",
            "&n text",
        ] {
            assert!(mapping(&format!("field: {invalid}")).is_err(), "{invalid}");
        }
        assert!(mapping("x: 0\n'x': 1").is_err());
    }
}
