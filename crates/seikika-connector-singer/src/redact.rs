//! Keeps the tap's configuration values out of what the adapter writes (L7 invariant 4,
//! docs/design/connector-adapters.md §4).
//!
//! The portal resolves `${secret:…}` before the adapter starts, so the adapter cannot tell which
//! values of `sourceConfig` were secrets. It treats every string value of at least
//! [`MIN_SECRET_CHARS`] characters as one. Over-redacting a diagnostic costs little; a token in a
//! log line is published to everyone who can read the portal's logs.

use serde_json::Value;
use std::borrow::Cow;
use std::sync::Arc;

/// Shorter strings (`us`, `true`, `info`) are too common in ordinary text to redact.
pub const MIN_SECRET_CHARS: usize = 6;

/// What a redacted value is replaced with.
pub const MASK: &str = "[redacted]";

/// The secret values to mask, longest first so a value that contains another is masked whole.
#[derive(Clone, Default)]
pub struct Redactor(Arc<Vec<String>>);

impl Redactor {
    /// Every string value in `config`, at any depth; its JSON-escaped forms, as serde and as
    /// Python's `json.dumps` (`\uXXXX` for non-ASCII) write it; and each line of a multi-line
    /// value, such as a PEM key, because the tap's stderr is redacted one line at a time.
    pub fn from_config(config: &Value) -> Self {
        let mut values = Vec::new();
        collect(config, &mut values);
        let mut forms: Vec<String> = Vec::new();
        for v in &values {
            let quoted = Value::String(v.clone()).to_string();
            let escaped = quoted[1..quoted.len() - 1].to_owned();
            forms.push(ascii_escaped(&escaped));
            forms.push(escaped);
            forms.extend(
                v.lines()
                    .map(str::trim)
                    .filter(|line| line.chars().count() >= MIN_SECRET_CHARS)
                    .map(str::to_owned),
            );
        }
        values.extend(forms);
        values.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        values.dedup();
        Self(Arc::new(values))
    }

    /// `text` with every secret value replaced by [`MASK`].
    pub fn apply<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut out = Cow::Borrowed(text);
        for secret in self.0.iter() {
            if out.contains(secret.as_str()) {
                out = Cow::Owned(out.replace(secret.as_str(), MASK));
            }
        }
        out
    }
}

/// `text` with every non-ASCII character as `\uXXXX` (a surrogate pair above U+FFFF).
fn ascii_escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

fn collect(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) if s.chars().count() >= MIN_SECRET_CHARS => out.push(s.clone()),
        Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
        Value::Object(map) => map.values().for_each(|v| collect(v, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn masks_nested_and_escaped_values_but_not_short_ones() {
        let r = Redactor::from_config(&json!({
            "token": "tok-123456", "auth": {"password": "pa\"ss-word"}, "region": "us", "n": 7
        }));
        assert_eq!(r.apply("using tok-123456 in us"), "using [redacted] in us");
        assert_eq!(
            r.apply(r#"{"password":"pa\"ss-word"}"#),
            r#"{"password":"[redacted]"}"#
        );
        assert_eq!(r.apply("plain"), "plain");
    }

    #[test]
    fn masks_each_line_of_a_multi_line_secret() {
        let key = "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASC\n-----END PRIVATE KEY-----\n";
        let r = Redactor::from_config(&json!({"private_key": key}));
        for line in key.lines() {
            assert_eq!(r.apply(&format!("tap: {line}")), "tap: [redacted]");
        }
    }

    #[test]
    fn masks_a_non_ascii_value_as_python_escapes_it() {
        let r = Redactor::from_config(&json!({"password": "pässwörd-😀"}));
        assert_eq!(
            r.apply(r#"{"password": "p\u00e4ssw\u00f6rd-\ud83d\ude00"}"#),
            r#"{"password": "[redacted]"}"#
        );
    }

    #[test]
    fn a_value_inside_another_is_masked_whole() {
        let r = Redactor::from_config(&json!({"a": "secret", "b": "secret-and-more"}));
        assert_eq!(r.apply("x secret-and-more y"), "x [redacted] y");
    }
}
