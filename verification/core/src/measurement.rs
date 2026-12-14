//! Tool-neutral measurements. There is deliberately no reference to a policy here.
use crate::{identifier, unique, valid_digest};
use alloc::collections::BTreeMap;
use alloc::string::String;
use core::{fmt, marker::PhantomData};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};

// Derived struct deserializers also accept positional arrays. Require a map at
// each object boundary, preserving duplicate keys for the typed deserializer.
#[derive(Deserialize)]
#[serde(transparent, bound(deserialize = "T: Deserialize<'de>"))]
pub(crate) struct Object<T>(#[serde(deserialize_with = "object")] pub T);

fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    struct Named<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Named<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    d.deserialize_map(Named(PhantomData))
}

pub(crate) fn single_object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<[T; 1], D::Error> {
    let [Object(item)] = <[Object<T>; 1]>::deserialize(d)?;
    Ok([item])
}

/// Accepted in-toto statement version.
pub const STATEMENT: &str = "https://in-toto.io/Statement/v1";
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
/// An observed boolean or unsigned count.
pub enum Fact {
    /// A boolean, distinct from a count of zero or one.
    Bool(bool),
    /// An unsigned integral measurement.
    Count(u64),
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(v) => v.fmt(f),
            Self::Count(v) => v.fmt(f),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(transparent)]
/// Flat fact names mapped to their observations.
pub struct Facts(#[serde(deserialize_with = "unique")] pub BTreeMap<String, Fact>);

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
/// A scoped name and digest, both required to match.
pub struct Subject {
    /// Name assigned by the operator.
    pub name: String,
    /// Expected or observed content identity.
    #[serde(deserialize_with = "object")]
    pub digest: Digest,
    /// Independently expected selection and optional run challenge.
    #[serde(
        default,
        deserialize_with = "object",
        skip_serializing_if = "Context::is_empty"
    )]
    pub annotations: Context,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
/// Restricted in-toto digest set.
pub struct Digest {
    /// Lowercase hexadecimal SHA-256 digest.
    pub sha256: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
/// Single-subject subset of an in-toto v1 statement.
pub struct Statement {
    #[serde(rename = "_type")]
    /// The in-toto statement type.
    pub kind: String,
    /// The sole subject measured.
    #[serde(deserialize_with = "single_object")]
    pub subject: [Subject; 1],
    #[serde(rename = "predicateType")]
    /// Versioned contract implemented by the producer.
    pub predicate_type: String,
    /// Observed facts, independent of any particular threshold.
    pub predicate: Facts,
}
impl Statement {
    pub(crate) fn valid(&self) -> bool {
        self.kind == STATEMENT
            && self.subject[0].valid()
            && identifier(&self.predicate_type)
            && self
                .predicate
                .0
                .keys()
                .all(|k| !k.trim_matches([' ', '\t', '\r', '\n']).is_empty())
    }
}

// A missing annotation is optional. An explicit null is not a string.
fn annotation<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

/// Optional in-toto subject annotations. Every value must match exactly.
#[derive(Debug, Default, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Context {
    /// Stable suite or operational selection agreed between producer and consumer.
    #[serde(
        default,
        deserialize_with = "annotation",
        skip_serializing_if = "Option::is_none"
    )]
    pub scope: Option<String>,
    /// Fresh opaque value supplied by the verifier to prevent cross-run reuse.
    #[serde(
        default,
        deserialize_with = "annotation",
        skip_serializing_if = "Option::is_none"
    )]
    pub challenge: Option<String>,
    /// SHA-256 of a separately supplied measurement profile, including tool and configuration pins.
    #[serde(
        default,
        deserialize_with = "annotation",
        skip_serializing_if = "Option::is_none"
    )]
    pub profile_sha256: Option<String>,
}
impl Context {
    fn is_empty(&self) -> bool {
        self.scope.is_none() && self.challenge.is_none() && self.profile_sha256.is_none()
    }
    pub(crate) fn valid(&self) -> bool {
        self.profile_sha256.as_deref().is_none_or(valid_digest)
            && [&self.scope, &self.challenge]
                .into_iter()
                .flatten()
                .all(|s| !s.trim().is_empty())
    }
}
impl Subject {
    pub(crate) fn valid(&self) -> bool {
        valid_digest(&self.digest.sha256)
            && !self.name.trim().is_empty()
            && self.annotations.valid()
    }
}

/// A producer declares what was measured, never the threshold or verdict.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    /// Versioned meaning of the fields.
    #[serde(rename = "predicateType")]
    pub predicate_type: String,
    /// Only facts actually measured.
    pub predicate: Facts,
}
impl Measurement {
    /// Decode one adapter JSON object. Bind it to a subject before issuing evidence.
    pub fn parse(bytes: &[u8]) -> serde_json::Result<Self> {
        let Object(measurement) = serde_json::from_slice(bytes)?;
        Ok(measurement)
    }

    /// Attach the independently captured subject. A subject is required even locally.
    pub fn bind(self, subject: Subject) -> Result<Statement, String> {
        let statement = Statement {
            kind: STATEMENT.into(),
            subject: [subject],
            predicate_type: self.predicate_type,
            predicate: self.predicate,
        };
        if !statement.valid() {
            return Err("invalid subject, evidence identifier or fact name".into());
        }
        Ok(statement)
    }
}
