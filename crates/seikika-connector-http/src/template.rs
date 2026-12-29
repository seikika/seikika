//! Request addresses with values in them: `/repos/{{+ key }}/pulls`.
//!
//! `{{ CEL }}` writes a value with everything but letters, digits and `-._~` percent-encoded, so
//! it stays inside its path segment or query value. `{{+ CEL }}` keeps `/`, for a key that is a
//! path itself, such as `acme/payments`. Neither can write `.` or `..` as a segment, so a value
//! never leads a request elsewhere in the API.

use crate::config::cel;
use crate::scope::Scope;
use seikika_expr::Expr;
use serde_json::Value;

enum Part {
    Text(String),
    Value { expr: Expr, slashes: bool },
}

pub struct Template(Vec<Part>);

impl Template {
    /// `reads` are the variables its expressions may use.
    pub fn parse(source: &str, reads: &[&str]) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut rest = source;
        while let Some((text, after)) = rest.split_once("{{") {
            let (expr, after) = after
                .split_once("}}")
                .ok_or_else(|| format!("{source:?} has {{{{ without }}}}"))?;
            if !text.is_empty() {
                parts.push(Part::Text(text.to_owned()));
            }
            let (slashes, expr) = match expr.strip_prefix('+') {
                Some(expr) => (true, expr),
                None => (false, expr),
            };
            let expr = cel(expr.trim(), reads).map_err(|e| format!("{source:?}: {e}"))?;
            parts.push(Part::Value { expr, slashes });
            rest = after;
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_owned()));
        }
        Ok(Template(parts))
    }

    /// Whether the operator's own text has one of these. A value cannot: it is encoded.
    pub fn writes(&self, any: &[char]) -> bool {
        let mut parts = self.0.iter();
        parts.any(|part| matches!(part, Part::Text(text) if text.contains(any)))
    }

    /// As a path. Text is written as the operator wrote it, and a slash kept by `{{+ }}` as
    /// `slash`.
    pub fn path(&self, slash: &str, scope: &Scope) -> Result<String, String> {
        let mut path = String::new();
        for part in &self.0 {
            match part {
                Part::Text(text) => path.push_str(text),
                Part::Value { expr, slashes } => {
                    let value = plain(&scope.eval(expr)?)?.unwrap_or_default();
                    let segments: Vec<&str> = if *slashes {
                        value.split('/').collect()
                    } else {
                        vec![&value]
                    };
                    if segments.iter().any(|s| matches!(*s, "" | "." | "..")) {
                        return Err("a value cannot be used in the request's path".into());
                    }
                    let encoded: Vec<String> = segments.into_iter().map(encode).collect();
                    path.push_str(&encoded.join(slash));
                }
            }
        }
        Ok(path)
    }

    /// As the values of one query parameter: none when a single expression gives null, and one per
    /// element when it gives a list.
    pub fn query(&self, scope: &Scope) -> Result<Vec<String>, String> {
        if let [Part::Value { expr, .. }] = &self.0[..] {
            let value = scope.eval(expr)?;
            let values = match &value {
                Value::Array(list) => list.iter().map(plain).collect::<Result<Vec<_>, _>>()?,
                one => vec![plain(one)?],
            };
            return Ok(values.into_iter().flatten().collect());
        }
        let mut text = String::new();
        for part in &self.0 {
            match part {
                Part::Text(t) => text.push_str(t),
                Part::Value { expr, .. } => {
                    text.push_str(&plain(&scope.eval(expr)?)?.unwrap_or_default());
                }
            }
        }
        Ok(vec![text])
    }
}

fn plain(value: &Value) -> Result<Option<String>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.clone())),
        Value::Number(_) | Value::Bool(_) => Ok(Some(value.to_string())),
        _ => Err("a request can hold text, numbers and booleans only".into()),
    }
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scope(key: &str) -> Scope {
        Scope::default().with("key", &json!(key))
    }

    fn parse(source: &str) -> Result<Template, String> {
        Template::parse(source, &["key"])
    }

    #[test]
    fn a_value_stays_where_the_operator_put_it() {
        let one = parse("/projects/{{ key }}/pipelines").unwrap();
        let path = parse("/repos/{{+ key }}/pulls").unwrap();
        assert_eq!(
            one.path("/", &scope("shop/web app")).unwrap(),
            "/projects/shop%2Fweb%20app/pipelines"
        );
        assert_eq!(
            path.path("/", &scope("shop/web?x#y%2e")).unwrap(),
            "/repos/shop/web%3Fx%23y%252e/pulls"
        );
        for bad in ["..", "a/../b", "./a", "a//b", "/a", "a/", ""] {
            assert!(path.path("/", &scope(bad)).is_err(), "{bad}");
        }
        assert!(one.path("/", &scope("..")).is_err());
        let job = parse("/job/{{+ key }}/api").unwrap();
        assert_eq!(
            job.path("/job/", &scope("team/api")).unwrap(),
            "/job/team/job/api/api"
        );
    }

    #[test]
    fn a_question_mark_in_an_expression_is_not_the_operators_text() {
        let one = parse("/orgs/{{ key.contains('/') ? 'a' : 'b' }}/issues").unwrap();
        assert!(!one.writes(&['?', '#']));
        assert!(parse("/issues?of={{ key }}").unwrap().writes(&['?', '#']));
    }

    #[test]
    fn a_query_value_can_be_left_out_or_repeated() {
        let of = |t: &str| parse(t).unwrap().query(&scope("a b")).unwrap();
        assert_eq!(of("50"), ["50"]);
        assert_eq!(of("project = \"{{ key }}\""), ["project = \"a b\""]);
        assert_eq!(of("{{ null }}"), Vec::<String>::new());
        assert_eq!(of("{{ [key, 2] }}"), ["a b", "2"]);
        assert!(parse("{{ key").is_err());
        assert!(parse("{{ key + }}").is_err());
        assert!(parse("{{ item.id }}").is_err());
    }
}
