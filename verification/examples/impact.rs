//! Trial comparator for pairs of validated OpenClauseSpec editions, one JSON object per line.
//! It reads neither YAML nor signed evidence. See the verification README for the protocol.
use seikika_core::unique;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, BufRead, Write},
};

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
enum Atom {
    Flag(bool),
    Count(u64),
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Test {
    Equal(Atom),
    Minimum { min: u64 },
    Maximum { max: u64 },
}

#[derive(Deserialize)]
struct Edition {
    evidence: String,
    #[serde(deserialize_with = "unique")]
    require: BTreeMap<String, Test>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    previous: Edition,
    proposed: Edition,
}

// Ordering encodes conjunction, including failure in the presence of gaps.
#[derive(Clone, Copy, Ord, PartialOrd, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Verdict {
    Pass,
    Unknown,
    Fail,
}
use Verdict::*;

fn verdict(test: Option<&Test>, value: Option<Atom>) -> Verdict {
    let Some(test) = test else { return Pass };
    let holds = match (test, value) {
        (Test::Equal(Atom::Flag(a)), Some(Atom::Flag(b))) => *a == b,
        (Test::Equal(Atom::Count(a)), Some(Atom::Count(b))) => *a == b,
        (Test::Minimum { min }, Some(Atom::Count(n))) => *min <= n,
        (Test::Maximum { max }, Some(Atom::Count(n))) => n <= *max,
        _ => return Unknown,
    };
    if holds { Pass } else { Fail }
}

// Probe the threshold itself and both neighbours. Checked arithmetic at
// the ends of the domain prevents a wraparound from creating a witness.
fn probes(a: Option<&Test>, b: Option<&Test>) -> Vec<Option<Atom>> {
    let mut values = vec![
        None,
        Some(Atom::Flag(false)),
        Some(Atom::Flag(true)),
        Some(Atom::Count(0)),
    ];
    for test in [a, b].into_iter().flatten() {
        let n = match *test {
            Test::Equal(Atom::Flag(_)) => continue,
            Test::Equal(Atom::Count(n)) | Test::Minimum { min: n } | Test::Maximum { max: n } => n,
        };
        for v in [Some(n), n.checked_sub(1), n.checked_add(1)]
            .into_iter()
            .flatten()
        {
            values.push(Some(Atom::Count(v)));
        }
    }
    values
}

#[derive(Clone, Copy, Default)]
struct Path {
    size: usize,
    last: Option<usize>,
}

// Indices share prefixes without recursively dropping deep linked lists.
struct Step<'a> {
    name: &'a str,
    value: Atom,
    prior: Option<usize>,
}

type States = BTreeMap<(Verdict, Verdict), Path>;

fn advance<'a>(
    states: &States,
    history: &mut Vec<Step<'a>>,
    key: &'a str,
    a: Option<&Test>,
    b: Option<&Test>,
) -> (States, bool) {
    let mut winners = BTreeMap::new();
    let mut conflict = true;
    for v in probes(a, b) {
        let (x, y) = (verdict(a, v), verdict(b, v));
        conflict &= (x, y) != (Pass, Pass);
        for (&(i, j), &path) in states {
            let cost = path.size + usize::from(v.is_some());
            let entry = winners
                .entry((i.max(x), j.max(y)))
                .or_insert((cost, path.last, v));
            if cost < entry.0 {
                *entry = (cost, path.last, v);
            }
        }
    }
    let mut next = States::new();
    for (pair, (size, prior, v)) in winners {
        let last = if let Some(value) = v {
            history.push(Step {
                name: key,
                value,
                prior,
            });
            Some(history.len() - 1)
        } else {
            prior
        };
        next.insert(pair, Path { size, last });
    }
    (next, conflict)
}

fn witness<'a>(path: Path, history: &[Step<'a>]) -> BTreeMap<&'a str, Atom> {
    let mut facts = BTreeMap::new();
    let mut cursor = path.last;
    while let Some(index) = cursor {
        let step = &history[index];
        facts.insert(step.name, step.value);
        cursor = step.prior;
    }
    facts
}

fn compare(pair: Pair) -> Value {
    let Pair { previous, proposed } = pair;
    if previous.evidence != proposed.evidence {
        return json!({"relation":"different_contract","recollect":true});
    }
    let a = previous.require;
    let b = proposed.require;
    let keys: BTreeSet<_> = a.keys().chain(b.keys()).collect();
    let mut states = States::from([((Pass, Pass), Path::default())]);
    let mut history = Vec::new();
    let mut conflicts = Vec::new();
    for key in keys {
        let (next, conflict) = advance(&states, &mut history, key, a.get(key), b.get(key));
        states = next;
        if conflict {
            conflicts.push(key);
        }
    }
    let mut changes = Vec::new();
    let (mut old, mut new) = (None, None);
    for ((left, right), path) in states {
        if left == right {
            continue;
        }
        let facts = witness(path, &history);
        changes.push(json!({"previous":left,"proposed":right,"facts":facts}));
        // A transition to failure may also supply a key needed only by
        // the other edition. A pass-set witness needs no such extra fact.
        if left == Pass && path.size == a.len() {
            old = Some(facts);
        } else if right == Pass && path.size == b.len() {
            new = Some(facts);
        }
    }
    let relation = match (old.is_some(), new.is_some()) {
        (true, true) => "incomparable",
        (true, false) => "stronger",
        (false, true) => "weaker",
        (false, false) => "equivalent",
    };
    json!({"relation":relation,"conflicts":conflicts,"counterexamples":changes,
           "previous_only":old,"proposed_only":new})
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let pair: Pair = serde_json::from_str(&line?)?;
        if pair.previous.require.is_empty() || pair.proposed.require.is_empty() {
            return Err("empty requirements".into());
        }
        serde_json::to_writer(&mut out, &compare(pair))?;
        writeln!(out)?;
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_tests_and_duplicates_fail() {
        for input in [
            r#"{"x":true,"x":1}"#,
            r#"{"x":{"min":1,"max":2}}"#,
            r#"{"x":-1}"#,
            r#"{"x":18446744073709551616}"#,
            r#"{"x":{"max":false}}"#,
        ] {
            let json = format!(r#"{{"evidence":"v1","require":{input}}}"#);
            assert!(serde_json::from_str::<Edition>(&json).is_err(), "{input}");
        }
    }

    #[test]
    fn pass_set_witness_omits_a_key_only_needed_for_failure() {
        let req = json!({
            "previous":{"evidence":"v1","require":{"y":0}},
            "proposed":{"evidence":"v1","require":{"z":0}}
        });
        let result = compare(serde_json::from_value(req).unwrap());
        assert_eq!(result["previous_only"], json!({"y":0}));
        assert_eq!(result["proposed_only"], json!({"z":0}));
    }

    #[test]
    fn shared_endpoint_and_disjoint_types() {
        let req = json!({
            "previous":{"evidence":"v1","require":{"x":{"min":u64::MAX},"b":true}},
            "proposed":{"evidence":"v1","require":{"x":u64::MAX,"b":1}}
        });
        let result = compare(serde_json::from_value(req).unwrap());
        assert_eq!(result["conflicts"], json!(["b"]));
        assert_eq!(result["previous_only"], json!({"x":u64::MAX,"b":true}));
        assert_eq!(result["proposed_only"], json!({"x":u64::MAX,"b":1}));
    }
}
