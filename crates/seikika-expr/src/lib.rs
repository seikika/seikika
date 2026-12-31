//! CEL for Seikika (docs/v1-spec.md §4 "CEL compile and evaluate", §6.2): one crate owns the
//! expression language, so the rest of the workspace never names a `cel` type.
//!
//! - **Static checks** ([`check`]), used by `seikika validate`: an expression must parse, read only
//!   the top-level variables its manifest site provides ([`Site`]), and call only declared
//!   functions. Macro-bound variables (`i` in `xs.map(i, i.app)`) are not top-level references.
//! - **Types** ([`types`]): what can never work with the types that a kind declares. cel-rust has no
//!   checker, and a strict one refuses `cond ? check : null` (docs/design/cel-contract.md §4).
//! - **Conformance** (`conformance.rs`): Seikika's answers to the cases of cel-spec, recorded.
//! - **Compile and evaluate** ([`Expr`], [`eval`]): JSON in and out through [`ExprValue`], variables
//!   bound once per entity with [`with_vars`], and extra functions through [`Env`].
//! - **Questions** ([`question`]): expressions that callers send, which may take only so much time and
//!   memory.
//! - **Lazy lists** ([`lazy`]): `inbound.<relation>` converts only the elements an expression
//!   visits.
//! - **Mutation testing** ([`mutation`]): deterministic, single-edit variants of Boolean checks.
//! - **Analysis** ([`analysis`]): node count, depth, loop nesting and the fields an expression
//!   reads, for the meta standards' readability rules, and the field equalities a list filter
//!   requires, which the API narrows candidates by.
//!
//! The implementation is cel-rust (a default behind this contract, charter goal 3): swapping it
//! changes this crate only.

pub mod analysis;
#[cfg(test)]
mod conformance;
pub mod eval;
pub mod known;
pub mod lazy;
pub mod mutation;
mod ordered;
pub mod question;
pub mod types;

pub use eval::{Env, Expr, ExprValue, Lazy, NoAnswer, Scope, with_vals, with_vars};
pub use lazy::lazy_map;
#[doc(hidden)]
pub use question::asked;
pub use question::{Question, Unanswered, worked};

use std::fmt;

/// Variables available to CEL at each manifest site (docs/v1-spec.md §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    /// `kinds[].map[].id`, `.set`, `.relations.*`
    Map,
    /// `kinds[].fields.*.computed`
    Computed,
    /// A computed field with an explicit, validated relation sequence.
    Traversal,
    /// `scorecards[].appliesTo`, `scorecards[].rules[].check`
    Scorecard,
    /// `kinds[].workloads.select` and `panels[].select`
    Workloads,
    /// `panels[].key`
    PanelKey,
    /// `panels[].show`
    PanelShow,
    /// `panels[].link`
    PanelLink,
    /// `authz.tuples[].emit`
    Tuples,
    /// `actions[].inputs.**.enumFrom`
    Options,
    /// `actions[].approval`, `.preconditions[]`
    Action,
    /// `actions[].expect.postcondition`: also the executor's `outputs`
    Postcondition,
    /// `actions[].context.*.where`
    ContextLookup,
    /// `actions[].expect.refresh[].selector` and `.ids`: record fields are bare names, so only
    /// syntax is checked.
    RefreshScope,
    /// `kinds[].display.page` blocks: `${…}` in text, `when`, and a table's `rows`.
    Display,
    /// A `table` block's `filter`, `sort` and column `value` and `link`, where `row` is one of the
    /// table's rows.
    DisplayRow,
}

impl Site {
    /// The variables an expression at this site may read. `None` means any identifier is allowed.
    pub fn variables(self) -> Option<&'static [&'static str]> {
        match self {
            // `observedAt` is the record envelope's `observed_at`, or null.
            // `connector` is the entry the record came in through, which the record cannot forge
            // (D01MAP987FEWP484WMBDM9Q7YC3).
            // `policy` lets a package keep tables an operator edits, such as aliases between
            // deployments, out of its rules (D01M96RQE7Z3Y49AQTJZNDGBAZ7).
            Site::Map => Some(&["record", "observedAt", "connector", "policy"]),
            Site::Traversal => Some(&["entity", "inbound", "paths", "policy"]),
            Site::Computed => Some(&["entity", "inbound", "policy"]),
            // `cards` is bound only for scorecards that read other scorecards' levels (a second
            // pass). Other sites never see it.
            Site::Scorecard => Some(&["entity", "policy", "cards", "executionGaps"]),
            Site::Workloads | Site::Tuples | Site::Options => Some(&["entity", "policy"]),
            Site::PanelKey => Some(&["record"]),
            Site::PanelShow => Some(&["record", "key"]),
            Site::PanelLink => Some(&["key"]),
            Site::Action => Some(&["entity", "inputs", "policy"]),
            Site::Postcondition => Some(&["entity", "inputs", "policy", "outputs"]),
            Site::ContextLookup => Some(&["candidate", "entity", "inputs", "policy"]),
            Site::RefreshScope => None,
            Site::Display => Some(&["entity", "view"]),
            Site::DisplayRow => Some(&["entity", "view", "row"]),
        }
    }

    /// Functions the runtime adds at this site, beyond the standard library.
    pub fn functions(self) -> &'static [&'static str] {
        match self {
            Site::Display | Site::DisplayRow => &["num", "source", "standing"],
            _ => &[],
        }
    }
}

/// A problem found in one CEL expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CelIssue {
    /// The expression doesn't parse.
    Syntax(String),
    /// The expression reads variables that aren't available at its site.
    UnknownVariables {
        found: Vec<String>,
        allowed: Vec<String>,
    },
    /// The expression calls functions the runtime doesn't declare (it would fail when evaluated).
    UndeclaredFunctions(Vec<String>),
}

impl fmt::Display for CelIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CelIssue::Syntax(msg) => {
                write!(f, "CEL syntax error: {}", msg.lines().next().unwrap_or(msg))
            }
            CelIssue::UnknownVariables { found, allowed } => write!(
                f,
                "CEL reads {} not available here (available: {})",
                found
                    .iter()
                    .map(|v| format!("`{v}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
                allowed.join(", ")
            ),
            CelIssue::UndeclaredFunctions(names) => write!(
                f,
                "CEL calls {} which the runtime doesn't provide",
                names
                    .iter()
                    .map(|v| format!("`{v}()`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

/// Parse `expr` and check its top-level variables against `site`.
pub fn check(expr: &str, site: Site) -> Result<(), CelIssue> {
    check_with(expr, site.functions(), site.variables())
}

/// Parse `expr` and check that it reads only `variables`, for an expression outside a manifest,
/// such as one in a connector's config.
pub fn check_variables(expr: &str, variables: &[&str]) -> Result<(), CelIssue> {
    check_with(expr, &[], Some(variables))
}

fn check_with(expr: &str, functions: &[&str], variables: Option<&[&str]>) -> Result<(), CelIssue> {
    let program = cel::Program::compile(expr).map_err(|e| CelIssue::Syntax(e.to_string()))?;
    let mut undeclared: Vec<String> = program
        .references()
        .functions()
        .into_iter()
        .filter(|f| f.chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
        .filter(|f| !functions.contains(f) && !analysis::declared(f))
        .map(str::to_owned)
        .collect();
    if !undeclared.is_empty() {
        undeclared.sort();
        return Err(CelIssue::UndeclaredFunctions(undeclared));
    }
    let Some(allowed) = variables else {
        return Ok(());
    };
    let refs = program.references();
    let mut found: Vec<String> = refs
        .variables()
        .into_iter()
        .filter(|v| !allowed.contains(v))
        .map(str::to_owned)
        .collect();
    if found.is_empty() {
        return Ok(());
    }
    found.sort();
    found.dedup();
    Err(CelIssue::UnknownVariables {
        found,
        allowed: allowed.iter().map(|s| s.to_string()).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_variables_are_not_references() {
        assert_eq!(
            check("inbound.installedOn.map(i, i.app)", Site::Computed),
            Ok(())
        );
        assert_eq!(
            check(
                "policy.approvedApps.filter(a, !(a in entity.installedApps))",
                Site::Options
            ),
            Ok(())
        );
    }

    #[test]
    fn each_part_of_a_panel_reads_its_own_variables() {
        assert_eq!(check("record.project", Site::PanelKey), Ok(()));
        assert_eq!(
            check("{'title': record.name + key}", Site::PanelShow),
            Ok(())
        );
        assert_eq!(
            check("'https://ci.example/' + key", Site::PanelLink),
            Ok(())
        );
        for (expr, site) in [
            ("entity.id", Site::PanelKey),
            ("entity.id", Site::PanelShow),
            ("record.url", Site::PanelLink),
        ] {
            assert!(check(expr, site).is_err(), "{expr} at {site:?}");
        }
        assert_eq!(check_variables("item.id + key", &["item", "key"]), Ok(()));
        assert!(check_variables("item.id", &["key"]).is_err());
    }

    #[test]
    fn unknown_variables_are_reported() {
        let err = check("entity.archived && inputs.app == 'x'", Site::Scorecard).unwrap_err();
        assert_eq!(
            err,
            CelIssue::UnknownVariables {
                found: vec!["inputs".into()],
                allowed: vec![
                    "entity".into(),
                    "policy".into(),
                    "cards".into(),
                    "executionGaps".into()
                ]
            }
        );
    }

    #[test]
    fn undeclared_functions_are_reported() {
        assert_eq!(
            check(
                "semver(entity.version) == 'a' && size(entity.xs) > 0",
                Site::Scorecard
            ),
            Err(CelIssue::UndeclaredFunctions(vec!["semver".into()]))
        );
    }

    #[test]
    fn a_manifest_takes_a_string_apart_and_a_caller_does_not() {
        let entity = ExprValue::from_json(&serde_json::json!({"job": "main:a, b"}));
        let source = "entity.job.split(':')[1].split(',').map(j, j.trim().replace('b', 'c'))";
        assert_eq!(check(source, Site::Options), Ok(()));
        let jobs = with_vars(&[("entity", &entity)], |scope| {
            Expr::compile(source)
                .unwrap()
                .eval_in(scope)
                .unwrap()
                .to_json()
        });
        assert_eq!(jobs, Ok(serde_json::json!(["a", "c"])));
        // These functions can make values that grow, so a filter in a request has none of them.
        let question = question::Question::compile("entity.job.split(':').size() == 2").unwrap();
        assert!(question.eval(&[("entity", &entity)]).is_err());
    }

    #[test]
    fn syntax_errors_are_reported() {
        assert!(matches!(
            check("entity.(", Site::Scorecard),
            Err(CelIssue::Syntax(_))
        ));
    }

    #[test]
    fn only_a_postcondition_reads_the_executor_outputs() {
        assert_eq!(
            check(
                "outputs.branch != '' && has(entity.license)",
                Site::Postcondition
            ),
            Ok(())
        );
        assert_eq!(
            check("outputs.branch != ''", Site::Action),
            Err(CelIssue::UnknownVariables {
                found: vec!["outputs".into()],
                allowed: vec!["entity".into(), "inputs".into(), "policy".into()]
            })
        );
    }

    #[test]
    fn refresh_scopes_only_check_syntax() {
        assert_eq!(check("app == inputs.app", Site::RefreshScope), Ok(()));
    }

    #[test]
    fn a_discreet_error_quotes_no_value() {
        let item = ExprValue::from_json(&serde_json::json!({"t": "canary", "n": [1]}));
        let failed = |source: &str| {
            let expr = Expr::compile(source).unwrap();
            expr.eval_discreet(&[("item", &item)]).unwrap_err()
        };
        for source in [
            "item.t + 1",
            "{'a': 1}[item.t]",
            "item[item.t]",
            "item.n[item.t]",
            "{[item.t]: 1}",
            "double(item.t)",
            "timestamp(item.t)",
            "duration(item.t)",
            "'a'.matches(item.t + '(')",
            "-item.t",
            "item.t ? 1 : 2",
            "item.t < 3",
        ] {
            let said = failed(source);
            assert!(!said.contains("canary"), "{source}: {said}");
        }
        assert_eq!(failed("item.missing"), "No such key: missing");
        assert_eq!(failed("1 / 0"), "Division by zero");
    }
}
