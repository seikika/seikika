//! Exact edge witnesses for simple nonnegative integer policies. Retain values only
//! from passing, rule-specific assertions in the fixture population that ran them.
use seikika_derive::Derived;
use seikika_expr::analysis::ScoreAssertion;
use std::collections::BTreeSet;
use std::sync::LazyLock;

#[derive(Default, Debug, Clone)]
pub(crate) struct Witnesses(pub BTreeSet<(String, i64)>);

fn edge(check: &str) -> Option<(&str, i64, i64)> {
    static LIMIT: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^\s*entity\.([a-zA-Z_]\w*)\s*(<=|>=|<|>|==)\s*([0-9]+)\s*$")
            .expect("constant integer comparison")
    });
    let parts = LIMIT.captures(check)?;
    let n: i64 = parts[3].parse().ok()?;
    let (pass, fail) = match &parts[2] {
        "<=" => (n, n.checked_add(1)?),
        "<" => (n - 1, n),
        ">=" => (n, n - 1),
        ">" => (n.checked_add(1)?, n),
        "==" if n == 0 => (0, 1),
        "==" => (n, n - 1),
        _ => return None,
    };
    Some((parts.get(1)?.as_str(), pass, fail))
}

pub(super) fn collect(
    manifest: &seikika_model::Manifest,
    derived: &Derived,
    pins: &[ScoreAssertion],
    out: &mut super::Boundaries,
) {
    for pin in pins {
        let Some((name, status)) = &pin.rule else {
            continue;
        };
        let Some(rule) = manifest
            .scorecards
            .iter()
            .find(|sc| sc.name == pin.card)
            .and_then(|sc| sc.rules.iter().find(|r| r.name == *name))
        else {
            continue;
        };
        let Some((field, _, _)) = edge(&rule.check) else {
            continue;
        };
        let Some(value) = derived
            .entities
            .get(&pin.entity)
            .and_then(|e| e.fields.get(field))
            .and_then(|v| v.as_i64())
        else {
            continue;
        };
        out.entry((pin.card.clone(), name.clone()))
            .or_default()
            .0
            .insert((status.clone(), value));
    }
}

pub(super) fn gaps(check: &str, witnesses: &Witnesses) -> Vec<String> {
    let Some((field, pass, fail)) = edge(check) else {
        return Vec::new();
    };
    [("pass", pass), ("fail", fail)]
        .into_iter()
        .filter(|(s, n)| !witnesses.0.contains(&(s.to_string(), *n)))
        .map(|(s, n)| format!("pin {s} at {field} = {n}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_neighbors_and_simple_expressions_only() {
        for (op, a, b) in [
            ("<=", 5, 6),
            ("<", 4, 5),
            (">=", 5, 4),
            (">", 6, 5),
            ("==", 5, 4),
        ] {
            assert_eq!(edge(&format!("entity.count {op} 5")), Some(("count", a, b)));
        }
        assert_eq!(edge("entity.matches==0"), Some(("matches", 0, 1)));
        assert_eq!(edge("entity.n > 0 && entity.ok"), None);
        assert_eq!(edge("entity.n <= 0.1"), None);
    }
    #[test]
    fn distant_or_opposite_outcomes_do_not_pin_the_edge() {
        let mut w = Witnesses::default();
        w.0.insert(("pass".into(), 500));
        w.0.insert(("fail".into(), 800));
        w.0.insert(("pass".into(), 501));
        assert_eq!(gaps("entity.lines <= 500", &w), ["pin fail at lines = 501"]);
        w.0.insert(("fail".into(), 501));
        assert!(gaps("entity.lines <= 500", &w).is_empty());
        assert!(gaps("entity.good", &w).is_empty());
    }
}
