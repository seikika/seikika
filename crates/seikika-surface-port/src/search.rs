//! The supported Port query grammar, parsed before evaluation on visible records.

use serde::Deserialize;
use serde_json::Value;
use std::cmp::Ordering;

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Expr {
    Group(Group),
    Rule(Rule),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    combinator: Combinator,
    rules: Vec<Expr>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Combinator {
    And,
    Or,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    property: String,
    operator: Operator,
    #[serde(default)]
    value: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Operator {
    #[serde(rename = "=")]
    Eq,
    #[serde(rename = "!=")]
    Ne,
    #[serde(rename = ">")]
    Gt,
    #[serde(rename = ">=")]
    Ge,
    #[serde(rename = "<")]
    Lt,
    #[serde(rename = "<=")]
    Le,
    In,
    NotIn,
    Contains,
    DoesNotContains,
    ContainsAny,
    BeginsWith,
    EndsWith,
    DoesNotBeginsWith,
    DoesNotEndsWith,
    IsEmpty,
    IsNotEmpty,
}

impl Expr {
    pub fn matches(&self, entity: &Value) -> bool {
        match self {
            Self::Group(g) => match g.combinator {
                Combinator::And => g.rules.iter().all(|q| q.matches(entity)),
                Combinator::Or => g.rules.iter().any(|q| q.matches(entity)),
            },
            Self::Rule(r) => r.matches(entity),
        }
    }

    pub fn verify(&self, budget: &mut usize) -> bool {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        match self {
            Self::Group(g) => g.rules.iter().all(|q| q.verify(budget)),
            Self::Rule(r) => match r.operator {
                Operator::In | Operator::NotIn | Operator::ContainsAny => r.value.is_array(),
                Operator::Gt | Operator::Ge | Operator::Lt | Operator::Le => {
                    r.value.is_number() || r.value.is_string()
                }
                Operator::BeginsWith
                | Operator::DoesNotBeginsWith
                | Operator::EndsWith
                | Operator::DoesNotEndsWith => r.value.is_string(),
                _ => true,
            },
        }
    }
}

impl Rule {
    fn matches(&self, entity: &Value) -> bool {
        let field = match self.property.strip_prefix('$') {
            Some(key @ ("identifier" | "title" | "blueprint" | "team" | "icon")) => &entity[key],
            Some(_) => &Value::Null,
            None => &entity["properties"][&self.property],
        };
        let value = &self.value;
        let contains = |find: &Value| {
            field.as_array().is_some_and(|a| a.contains(find))
                || field
                    .as_str()
                    .zip(find.as_str())
                    .is_some_and(|(s, needle)| s.contains(needle))
        };
        let compare = || {
            field
                .as_f64()
                .zip(value.as_f64())
                .and_then(|(x, y)| x.partial_cmp(&y))
                .or_else(|| field.as_str().zip(value.as_str()).map(|(x, y)| x.cmp(y)))
        };
        let empty = || {
            field.is_null()
                || field.as_str() == Some("")
                || field.as_array().is_some_and(Vec::is_empty)
                || field.as_object().is_some_and(serde_json::Map::is_empty)
        };
        match self.operator {
            Operator::Eq => field == value,
            Operator::Ne => field != value,
            Operator::Gt => compare() == Some(Ordering::Greater),
            Operator::Ge => matches!(compare(), Some(Ordering::Greater | Ordering::Equal)),
            Operator::Lt => compare() == Some(Ordering::Less),
            Operator::Le => matches!(compare(), Some(Ordering::Less | Ordering::Equal)),
            Operator::In => value.as_array().is_some_and(|a| a.contains(field)),
            Operator::NotIn => value.as_array().is_some_and(|a| !a.contains(field)),
            Operator::Contains => contains(value),
            Operator::DoesNotContains => !contains(value),
            Operator::ContainsAny => value.as_array().is_some_and(|a| a.iter().any(contains)),
            Operator::BeginsWith | Operator::DoesNotBeginsWith => {
                let matches = field
                    .as_str()
                    .zip(value.as_str())
                    .is_some_and(|(s, v)| s.starts_with(v));
                matches != matches!(self.operator, Operator::DoesNotBeginsWith)
            }
            Operator::EndsWith | Operator::DoesNotEndsWith => {
                let matches = field
                    .as_str()
                    .zip(value.as_str())
                    .is_some_and(|(s, v)| s.ends_with(v));
                matches != matches!(self.operator, Operator::DoesNotEndsWith)
            }
            Operator::IsEmpty => empty(),
            Operator::IsNotEmpty => !empty(),
        }
    }
}
