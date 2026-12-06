//! External ids from Singer key properties (docs/design/connector-adapters.md §3.3).
//!
//! An id is `<connector>:<stream>/<k1>/<k2>…`. Each key value is written as canonical JSON (object
//! keys sorted, no whitespace), so `1` and `"1"` stay apart. In the stream name and in each value,
//! `%` becomes `%25` and `/` becomes `%2F`, so `/` only ever separates parts and the id decodes
//! back to the same stream and values.

use serde_json::Value;

/// The external id of a record of `stream` whose key properties hold `keys`, in key order.
pub fn encode(connector: &str, stream: &str, keys: &[&Value]) -> String {
    let mut id = format!("{connector}:{}", escape(stream));
    for key in keys {
        id.push('/');
        id.push_str(&escape(&canonical(key)));
    }
    id
}

/// `value` as canonical JSON: object keys sorted by their UTF-8 bytes, no insignificant
/// whitespace. Sorting here, not in `serde_json`, keeps ids stable if a feature such as
/// `preserve_order` is ever unified into the build.
pub fn canonical(value: &Value) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                write_canonical(&map[key], out);
            }
            out.push('}');
        }
        scalar => out.push_str(&scalar.to_string()),
    }
}

/// Whether `value` keeps its exact value through `serde_json`, which reads an integer beyond the
/// i64 and u64 range as an f64: two such keys (a `NUMERIC(38)` column, say) can read as one id.
pub fn exact(value: &Value) -> bool {
    match value {
        Value::Number(n) => {
            n.is_i64()
                || n.is_u64()
                || n.as_f64()
                    .is_some_and(|f| f.abs() < 9_007_199_254_740_992.0)
        }
        Value::Array(items) => items.iter().all(exact),
        Value::Object(map) => map.values().all(exact),
        _ => true,
    }
}

fn escape(text: &str) -> String {
    text.replace('%', "%25").replace('/', "%2F")
}

/// The connector, stream and key values an id was made from; `None` if it is not one.
#[cfg(test)]
pub fn decode(id: &str) -> Option<(String, String, Vec<Value>)> {
    let (connector, rest) = id.split_once(':')?;
    let mut parts = rest.split('/');
    let stream = unescape(parts.next()?)?;
    let keys = parts
        .map(|p| serde_json::from_str(&unescape(p)?).ok())
        .collect::<Option<Vec<Value>>>()?;
    Some((connector.to_owned(), stream, keys))
}

#[cfg(test)]
fn unescape(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        match rest.get(i..i + 3)? {
            "%25" => out.push('%'),
            "%2F" => out.push('/'),
            _ => return None,
        }
        rest = &rest[i + 3..];
    }
    out.push_str(rest);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_connect_core::rng::Rng;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn ids_follow_the_documented_shape() {
        assert_eq!(
            encode("shop", "orders", &[&json!(42), &json!("a/b%c")]),
            r#"shop:orders/42/"a%2Fb%25c""#
        );
        assert_eq!(
            encode("shop", "o/l", &[&json!({"b": 1, "a": [true, null]})]),
            r#"shop:o%2Fl/{"a":[true,null],"b":1}"#
        );
        assert!(seikika_connect_core::check::well_formed_external_id(
            &encode("shop", "orders", &[&json!("")])
        ));
    }

    /// A random JSON value, biased to the characters that could break the encoding.
    fn value(rng: &mut Rng, depth: u32) -> Value {
        const ALPHABET: &[&str] = &[
            "/", "%", "%2F", "%25", "a", "Z", "0", " ", "\"", "\\", "é", "\n", ":",
        ];
        let text = |rng: &mut Rng| -> String {
            (0..rng.below(6))
                .map(|_| ALPHABET[rng.below(ALPHABET.len())])
                .collect()
        };
        match rng.below(if depth == 0 { 5 } else { 7 }) {
            0 => Value::Null,
            1 => json!(rng.chance(0.5)),
            2 => json!(rng.below(1000) as i64 - 500),
            3 => json!(rng.unit() * 100.0),
            4 => json!(text(rng)),
            5 => Value::Array((0..rng.below(3)).map(|_| value(rng, depth - 1)).collect()),
            _ => Value::Object(
                (0..rng.below(3))
                    .map(|_| (text(rng), value(rng, depth - 1)))
                    .collect(),
            ),
        }
    }

    /// L1: every id decodes to the stream and values it was made from (so encoding is
    /// injective), and encoding is stable: the same values always give the same id.
    #[test]
    fn ids_round_trip_and_are_injective() {
        let mut rng = Rng::new(0x51_46_e7);
        let mut seen: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
        for _ in 0..20_000 {
            let stream = ["orders", "o/rders", "o%2Frders", "a", "a/b"][rng.below(5)].to_owned();
            let keys: Vec<Value> = (0..1 + rng.below(3)).map(|_| value(&mut rng, 2)).collect();
            let refs: Vec<&Value> = keys.iter().collect();
            let id = encode("shop", &stream, &refs);
            assert_eq!(id, encode("shop", &stream, &refs), "stable");
            let (connector, s, decoded) = decode(&id).expect("decodes");
            assert_eq!((connector.as_str(), s.as_str()), ("shop", stream.as_str()));
            assert_eq!(decoded, keys, "round trip of {id}");
            let canon: Vec<String> = keys.iter().map(canonical).collect();
            if let Some(prev) = seen.insert(id.clone(), (stream.clone(), canon.clone())) {
                assert_eq!(prev, (stream, canon), "two key tuples share the id {id}");
            }
        }
        assert!(seen.len() > 5_000, "the generator covers many ids");
    }

    #[test]
    fn a_slash_in_a_value_never_reads_as_two_keys() {
        let one = encode("c", "s", &[&json!("a/b")]);
        let two = encode("c", "s", &[&json!("a"), &json!("b")]);
        assert_ne!(one, two);
        assert_eq!(decode(&one).unwrap().2.len(), 1);
        assert_eq!(decode(&two).unwrap().2.len(), 2);
    }
}
