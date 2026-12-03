//! Which rubric criteria a deterministic rule or tool could decide instead of an agent.
//!
//! Candidates are generated deterministically and judged by people or agents, never the reverse
//! (docs/design/standards-graph.md §4). Each signal is a phrase in a criterion's question that a
//! check can decide: something is present, a count or limit, a pattern, a field the subject kind
//! already has, or the output of a tool that reports in a standard slot. A question that also asks
//! about meaning, intent or adequacy keeps its signal as a hint, not a finding, because the residue
//! after the check still needs judgement (D01M8Y571ZWW2ETYM027VJ8N5AX).

use regex::Regex;
use std::sync::OnceLock;

/// One reason a criterion looks decidable without judgement: a stable code and the phrase found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Signal {
    pub code: &'static str,
    pub phrase: String,
}

fn signals() -> &'static [(&'static str, Regex)] {
    static SIGNALS: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    SIGNALS.get_or_init(|| {
        [
            (
                "presence",
                r"(?i)^\s*(?:does (?:it|the \w+|each \w+|every \w+) (?:have|include|contain|declare|name|list|link)|is there|are there)\b|\b(?:exists?|is present|is set|is (?:non-)?empty|is missing)\b",
            ),
            (
                "count",
                r"(?i)\b(?:at (?:least|most)|more than|fewer than|less than|no more than|number of|how many|within \d+|\d+ or (?:more|fewer))\b",
            ),
            (
                "pattern",
                r"(?i)\b(?:match(?:es)? (?:the|a) (?:pattern|format|regex)|starts with|ends with|is (?:spelled|formatted|named) )",
            ),
            (
                "tool",
                r"(?i)\b(?:lint(?:er|s)? (?:pass|report)|compiles?|clippy|eslint|ruff|zizmor|actionlint|sarif|junit|test(?:s)? pass|coverage (?:is|above|below)|cve)\b",
            ),
        ]
        .into_iter()
        .map(|(code, pattern)| (code, Regex::new(pattern).expect("valid regex")))
        .collect()
    })
}

/// Words that ask for a judgement a check can't make: when present, a signal is only a hint.
fn judgement() -> &'static Regex {
    static JUDGEMENT: OnceLock<Regex> = OnceLock::new();
    JUDGEMENT.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:intent|intended|mean(?:s|ing)?|would|could|enough|adequate(?:ly)?|clear(?:ly)?|earned|justif(?:y|ied|ies)|worth|plausible|agree|coarsest|judgement|judgment|appropriate|rather than|risks?|purpose|why|reader|helps?)\b",
        )
        .expect("valid regex")
    })
}

/// Signals that a check could decide `question`, and whether the question also asks for judgement.
pub(crate) fn scan(question: &str, kind_fields: &[String]) -> (Vec<Signal>, bool) {
    let mut found: Vec<Signal> = signals()
        .iter()
        .filter_map(|(code, re)| {
            re.find(question).map(|m| Signal {
                code,
                phrase: m.as_str().trim().to_owned(),
            })
        })
        .collect();
    // A field the subject kind already carries, named in the question, is the strongest signal: a
    // CEL rule can read it today.
    let words: Vec<&str> = question
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if let Some(field) = kind_fields.iter().find(|f| {
        f.len() > 3 && f.chars().any(|c| c.is_ascii_uppercase()) && words.contains(&f.as_str())
    }) {
        found.push(Signal {
            code: "field",
            phrase: field.clone(),
        });
    }
    (found, judgement().is_match(question))
}

/// Criteria a check could decide outright, as `criterion: code ('phrase')`, and those whose signal
/// is demoted to a hint by a judgement word.
pub(crate) fn candidates(
    criteria: &[seikika_model::manifest::Criterion],
    kind_fields: &[String],
) -> (Vec<String>, Vec<String>) {
    let (mut findings, mut hints) = (Vec::new(), Vec::new());
    for c in criteria {
        let (found, judged) = scan(&c.question, kind_fields);
        let Some(first) = found.first() else { continue };
        let line = format!("{}: {} ('{}')", c.name, first.code, first.phrase);
        // A field named outright stays a finding even beside a judgement word: the field is the
        // check, and the judgement is usually about it.
        if judged && !found.iter().any(|s| s.code == "field") {
            hints.push(line);
        } else {
            findings.push(line);
        }
    }
    (findings, hints)
}

#[cfg(test)]
mod tests {
    use super::scan;

    fn codes(q: &str, fields: &[&str]) -> (Vec<&'static str>, bool) {
        let fields: Vec<String> = fields.iter().map(|f| (*f).to_owned()).collect();
        let (s, judged) = scan(q, &fields);
        (s.into_iter().map(|s| s.code).collect(), judged)
    }

    #[test]
    fn a_question_a_check_can_decide_is_a_candidate() {
        assert_eq!(
            codes("Does it have a README?", &[]),
            (vec!["presence"], false)
        );
        assert_eq!(
            codes("Is there a CODEOWNERS file?", &[]),
            (vec!["presence"], false)
        );
        assert_eq!(
            codes("Does it hold at most seven rules per level?", &[]),
            (vec!["count"], false)
        );
        assert_eq!(
            codes("Do the workflows pass zizmor with no finding?", &[]),
            (vec!["tool"], false)
        );
        assert_eq!(
            codes("Is its fixText under eighty words?", &["fixText"]),
            (vec!["field"], false)
        );
    }

    #[test]
    fn a_question_that_asks_for_judgement_is_not() {
        assert_eq!(
            codes(
                "Does passing the check mean what the rule's name says?",
                &[]
            ),
            (vec![], true)
        );
        assert_eq!(
            codes("Would two assessors reach the same verdict?", &[]),
            (vec![], true)
        );
        // The signal is found, and the judgement word demotes it to a hint.
        assert_eq!(
            codes("Is there enough evidence to justify the level?", &[]),
            (vec!["presence"], true)
        );
        assert_eq!(
            codes("Does it measure one concern for one audience?", &[]),
            (vec![], false)
        );
    }
}

#[cfg(test)]
mod self_score {
    /// The rubric for rubrics, and the root rubric, pass the deterministic grader: none of their
    /// criteria asks what a rule could decide. Together with its `needs-judgement` verdict on itself, that is the
    /// fixed point of the determinism check (D01M8Y571ZWW2ETYM027VJ8N5AX).
    #[test]
    fn the_rubric_for_rubrics_asks_only_for_judgement() {
        let mut rubrics: Vec<seikika_model::manifest::Rubric> = Vec::new();
        for fragment in ["catalog", "portal"] {
            let path = format!(
                "{}/../../packages/meta-scoring/fragments/{fragment}.yaml",
                env!("CARGO_MANIFEST_DIR")
            );
            let doc: serde_json::Value =
                serde_norway::from_str(&std::fs::read_to_string(path).expect("fragment"))
                    .expect("yaml");
            rubrics
                .extend(serde_json::from_value::<Vec<_>>(doc["rubrics"].clone()).expect("rubrics"));
        }
        for name in ["rubric-quality", "scorecard-quality", "portal-quality"] {
            let r = rubrics.iter().find(|r| r.name == name).expect("declared");
            let (findings, _) = super::candidates(&r.criteria, &[]);
            assert!(findings.is_empty(), "{name}: {findings:?}");
        }
    }
}
