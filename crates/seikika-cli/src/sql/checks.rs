//! Coverage is independent of rule selection. A filtered-out subject is unknown.
//! Only the command line can authorize reads. A check file cannot add a grant.
use super::{Result, assess, bounded_file};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Checks {
    name: String,
    scope: String,
    rules: Vec<Rule>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    name: String,
    sql: String,
    fix: String,
    rationale: String,
}

pub(super) struct Verdict {
    pub rows: Vec<Value>,
    pub ok: bool,
    pub incomplete: bool,
}

impl Checks {
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Read a bounded YAML or JSON definition without opening any sources.
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = bounded_file(path, 1024 * 1024)?;
        Ok(serde_norway::from_slice(&bytes)?)
    }

    /// Validate the definition and return the scope followed by rules in file order.
    pub fn queries(&self) -> Result<Vec<String>> {
        let mut seen = BTreeSet::new();
        if !label(&self.name)
            || self.scope.trim().is_empty()
            || !(1..=31).contains(&self.rules.len())
        {
            return Err("checks require a name, scope and 1 to 31 rules".into());
        }
        let mut queries = vec![self.scope.clone()];
        for rule in &self.rules {
            if !label(&rule.name)
                || !seen.insert(&rule.name)
                || rule.sql.trim().is_empty()
                || rule.fix.trim().is_empty()
                || rule.rationale.trim().is_empty()
            {
                return Err("each rule needs a unique name, sql, rationale and fix".into());
            }
            queries.push(rule.sql.clone());
        }
        Ok(queries)
    }

    /// Pair each rule with its physical source dependencies for plan and result output.
    pub fn describe(&self, plans: &[BTreeSet<String>]) -> Value {
        let rules: Vec<_> = self.rules.iter().zip(plans.iter().skip(1)).map(|(rule, tables)| {
            json!({"name":rule.name, "rationale":rule.rationale,"fix":rule.fix,"tables":tables})
        }).collect();
        json!({"name":self.name,"scope_tables":plans.first(),"rules":rules})
    }

    /// Match every rule against the scope, preserving missing answers as unknown.
    pub fn decide(&self, mut results: Vec<Vec<Value>>, incomplete: bool) -> Result<Verdict> {
        if results.len() != self.rules.len() + 1 {
            return Err("missing rule result".into());
        }
        let mut scope = BTreeSet::new();
        let mut bytes = 0;
        for row in &results[0] {
            let id = row["subject"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("scope needs a nonempty text subject")?;
            if !scope.insert(id.to_owned()) {
                return Err("duplicate subject in scope".into());
            }
            bytes += id.len() + self.name.len() + 256;
        }
        if scope.len() * self.rules.len() > 100_000 || bytes * self.rules.len() > 32 * 1024 * 1024 {
            return Err("too many subject and rule combinations".into());
        }
        let mut verdict = Verdict {
            rows: vec![],
            ok: !scope.is_empty() && !incomplete,
            incomplete: incomplete || scope.is_empty(),
        };
        for (rule, rows) in self.rules.iter().zip(results.iter_mut().skip(1)) {
            verdict.ok &= assess(rows, &self.name, incomplete)?;
            let mut found = BTreeMap::new();
            for row in rows.iter() {
                let subject = row["subject"].as_str().ok_or("missing subject")?;
                if !scope.contains(subject) {
                    return Err(
                        format!("rule {} returned a subject outside the scope", rule.name).into(),
                    );
                }
                found.insert(subject, row);
            }
            for id in &scope {
                let hit = found.get(id.as_str());
                verdict.incomplete |= hit.is_none();
                let outcome = hit.map_or("unknown", |row| {
                    row["outcome"].as_str().unwrap_or("unknown")
                });
                verdict.ok &= outcome == "pass";
                verdict
                    .rows
                    .push(json!({"standard":self.name, "rule":rule.name,
                    "subject":id,"outcome":outcome, "missing":hit.is_none()}));
            }
        }
        Ok(verdict)
    }
}

fn label(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
