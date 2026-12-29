//! Kubernetes label selectors, as `kubectl --selector` and Backstage's
//! `backstage.io/kubernetes-label-selector` annotation write them.

use std::collections::BTreeMap;

pub(crate) type Labels = BTreeMap<String, String>;

/// Longest selector read, in bytes.
const MAX: usize = 4096;

/// Requirements that all hold for the labels a selector picks.
#[derive(Debug, PartialEq)]
pub(crate) struct Selector(Vec<Requirement>);

#[derive(Debug, PartialEq)]
struct Requirement {
    key: String,
    test: Test,
}

#[derive(Debug, PartialEq)]
enum Test {
    In(Vec<String>),
    /// As in Kubernetes, labels without the key pass.
    NotIn(Vec<String>),
    Exists,
    Missing,
}

impl Selector {
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX {
            return Err(format!("the label selector is longer than {MAX} bytes"));
        }
        let requirements = split(text)?
            .into_iter()
            .map(requirement)
            .collect::<Result<Vec<_>, _>>()?;
        // Kubernetes reads an empty selector as every object, which nobody means here.
        if requirements.is_empty() {
            return Err("the label selector is empty".into());
        }
        Ok(Selector(requirements))
    }

    pub(crate) fn matches(&self, labels: &Labels) -> bool {
        self.0.iter().all(|r| {
            let value = labels.get(&r.key);
            match &r.test {
                Test::In(values) => value.is_some_and(|v| values.contains(v)),
                Test::NotIn(values) => value.is_none_or(|v| !values.contains(v)),
                Test::Exists => value.is_some(),
                Test::Missing => value.is_none(),
            }
        })
    }
}

/// Split at the commas outside parentheses.
fn split(text: &str) -> Result<Vec<&str>, String> {
    let (mut parts, mut start, mut inside) = (Vec::new(), 0, false);
    for (at, c) in text.char_indices() {
        match c {
            '(' if !inside => inside = true,
            ')' if inside => inside = false,
            '(' | ')' => return Err(format!("unbalanced parentheses in {text:?}")),
            ',' if !inside => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    if inside {
        return Err(format!("unbalanced parentheses in {text:?}"));
    }
    parts.push(&text[start..]);
    Ok(parts.into_iter().filter(|p| !p.trim().is_empty()).collect())
}

fn requirement(text: &str) -> Result<Requirement, String> {
    let text = text.trim();
    let (key, test) = if let Some(open) = text.find('(') {
        let list = text[open + 1..]
            .strip_suffix(')')
            .ok_or_else(|| format!("{text:?} has text after its values"))?;
        let values = list.split(',').map(|v| v.trim().to_owned()).collect();
        let mut words = text[..open].split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some(key), Some("in"), None) => (key, Test::In(values)),
            (Some(key), Some("notin"), None) => (key, Test::NotIn(values)),
            _ => return Err(format!("{text:?} is not `key in (…)` or `key notin (…)`")),
        }
    } else if let Some((key, value)) = text.split_once("!=") {
        (key.trim(), Test::NotIn(vec![value.trim().to_owned()]))
    } else if let Some((key, value)) = text.split_once("==").or_else(|| text.split_once('=')) {
        (key.trim(), Test::In(vec![value.trim().to_owned()]))
    } else if let Some(key) = text.strip_prefix('!') {
        (key.trim(), Test::Missing)
    } else {
        (text, Test::Exists)
    };
    let values = match &test {
        Test::In(v) | Test::NotIn(v) => v.as_slice(),
        Test::Exists | Test::Missing => &[],
    };
    if key.is_empty() || !label(key) || !values.iter().all(|v| label(v)) {
        return Err(format!("{text:?} is not a label requirement"));
    }
    Ok(Requirement {
        key: key.to_owned(),
        test,
    })
}

/// The characters of a label's key (with its `prefix/`) or value.
fn label(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(pairs: &[(&str, &str)]) -> Labels {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn picks_what_kubectl_picks() {
        let web = labels(&[("app", "web"), ("tier", "front"), ("example.com/id", "7")]);
        for (selector, want) in [
            ("app=web", true),
            ("app==web , tier = front", true),
            ("app=web,tier=back", false),
            ("app!=web", false),
            ("env!=prod", true),
            ("tier in (front, back)", true),
            ("tier in (back)", false),
            ("env in (prod)", false),
            ("env notin (prod),app", true),
            ("tier notin (front,back)", false),
            ("example.com/id=7", true),
            ("app", true),
            ("env", false),
            ("!env", true),
            ("!app", false),
            ("app=web,", true),
        ] {
            let parsed = Selector::parse(selector).unwrap();
            assert_eq!(parsed.matches(&web), want, "{selector}");
        }
        assert!(
            Selector::parse("app=")
                .unwrap()
                .matches(&labels(&[("app", "")]))
        );
    }

    #[test]
    fn refuses_what_it_cannot_read_and_an_empty_selector() {
        for bad in [
            "",
            " , ",
            "=web",
            "tier in front",
            "tier in (front",
            "tier in (front) x",
            "tier near (front)",
            "app=web tier=front",
            "app=a=b",
            "app)",
            "tier in ((front))",
            "app>3",
        ] {
            assert!(Selector::parse(bad).is_err(), "{bad:?}");
        }
        assert!(Selector::parse(&"a".repeat(MAX + 1)).is_err());
    }
}
