//! Decode JSON without merging duplicate keys or treating serde's private
//! markers as data types. Dataset fields may include metrics and revisions.
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Number, Value};

const INVALID: &str = "invalid dataset JSON";

pub(super) fn parse(bytes: &[u8]) -> Result<Value, String> {
    check_integers(bytes)?;
    let mut source = serde_json::Deserializer::from_slice(bytes);
    let value = Json(64).deserialize(&mut source).map_err(|_| INVALID)?;
    source.end().map_err(|_| INVALID)?;
    Ok(value)
}

// serde_json delivers overflowing integer spellings as rounded f64. Check
// their bounds before type information is lost. Leave syntax to serde_json.
fn check_integers(bytes: &[u8]) -> Result<(), String> {
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                while i < bytes.len()
                    && matches!(bytes[i], b'-' | b'+' | b'0'..=b'9' | b'.' | b'e' | b'E')
                {
                    i += 1;
                }
                integer(&bytes[start..i])?;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    Ok(())
}

fn integer(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 19 || bytes.iter().any(|c| matches!(c, b'.' | b'e' | b'E')) {
        return Ok(());
    }
    let token = std::str::from_utf8(bytes).map_err(|_| INVALID)?;
    if token.parse::<u64>().is_err() && token.parse::<i64>().is_err() {
        return Err("dataset integer out of range".into());
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Json(u8);

impl Json {
    fn child<E: Error>(self) -> Result<Self, E> {
        self.0
            .checked_sub(1)
            .map(Json)
            .ok_or_else(|| E::custom(INVALID))
    }
}

impl<'de> DeserializeSeed<'de> for Json {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Json {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("dataset JSON")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
        let child = self.child()?;
        let mut members = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if members.insert(key, map.next_value_seed(child)?).is_some() {
                return Err(M::Error::custom(INVALID));
            }
        }
        Ok(Value::Object(members))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let child = self.child()?;
        let mut values = Vec::new();
        while let Some(item) = seq.next_element_seed(child)? {
            values.push(item);
        }
        Ok(Value::Array(values))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom(INVALID))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
}
