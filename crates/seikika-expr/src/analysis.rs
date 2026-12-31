//! Static analysis of one CEL expression (docs/design/scorecards-for-scorecards.md §4): its size,
//! nesting and comprehension depth (a deterministic proxy for evaluation cost), the `entity` fields
//! it reads, and the functions it calls, with those the runtime doesn't declare. `seikika
//! validate` rejects undeclared functions, which otherwise fail only at evaluation time (`join`
//! and `flatten` did, twice, in Seikika for Seikika).

use cel::common::ast::{EntryExpr, Expr, IdedExpr};
use std::collections::BTreeSet;

/// What an expression is made of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Analysis {
    /// AST nodes.
    pub nodes: usize,
    /// Longest root-to-leaf path in the AST.
    pub depth: usize,
    /// Deepest nesting of comprehensions (`map`, `filter`, `all`, `exists` …): 2 means a loop
    /// inside a loop, which costs the product of two list lengths per entity.
    pub comprehension_depth: usize,
    /// Fields read as `entity.<field>` (top level only).
    pub fields: Vec<String>,
    /// Two-level reads, `entity.<first>.<second>`: how extension namespaces are read.
    pub entity_paths: Vec<(String, String)>,
    /// Identifiers appearing in the expression, including roots of field selections.
    pub identifiers: BTreeSet<String>,
    /// Identifiers used as values, including values accessed by dynamic indexing.
    pub value_identifiers: BTreeSet<String>,
    /// Every field name selected anywhere (`x.<name>`), e.g. fields of related entities read
    /// through `inbound` lists.
    pub selects: Vec<String>,
    /// Named functions called (operators excluded).
    pub functions: Vec<String>,
    /// Functions the runtime doesn't declare: the expression fails when it reaches them.
    pub undeclared: Vec<String>,
}

#[derive(Default)]
pub(super) struct Walk {
    nodes: usize,
    depth: usize,
    comprehension_depth: usize,
    fields: BTreeSet<String>,
    entity_paths: BTreeSet<(String, String)>,
    identifiers: BTreeSet<String>,
    value_identifiers: BTreeSet<String>,
    selects: BTreeSet<String>,
    functions: BTreeSet<String>,
}

impl Walk {
    fn expr(&mut self, e: &IdedExpr, depth: usize, loops: usize, selected: bool) {
        self.nodes += 1;
        self.depth = self.depth.max(depth);
        self.comprehension_depth = self.comprehension_depth.max(loops);
        if let Expr::Ident(name) = &e.expr {
            self.identifiers.insert(name.clone());
            if !selected {
                self.value_identifiers.insert(name.clone());
            }
        }
        for (child, l) in self.children(e, loops) {
            self.expr(child, depth + 1, l, matches!(e.expr, Expr::Select(_)));
        }
    }

    /// The sub-expressions of `e` with their loop depth, noting calls and `entity` fields on the way.
    pub(super) fn children<'e>(
        &mut self,
        e: &'e IdedExpr,
        loops: usize,
    ) -> Vec<(&'e IdedExpr, usize)> {
        match &e.expr {
            Expr::Call(c) => {
                if c.func_name.starts_with(|ch: char| ch.is_ascii_alphabetic()) {
                    self.functions.insert(c.func_name.clone());
                }
                c.target
                    .iter()
                    .map(|t| &**t)
                    .chain(&c.args)
                    .map(|x| (x, loops))
                    .collect()
            }
            Expr::Comprehension(c) => std::iter::once((&c.iter_range, loops))
                .chain(
                    [&c.accu_init, &c.loop_cond, &c.loop_step, &c.result].map(|x| (x, loops + 1)),
                )
                .collect(),
            Expr::List(l) => l.elements.iter().map(|x| (x, loops)).collect(),
            Expr::Map(m) => entries(&m.entries)
                .into_iter()
                .map(|x| (x, loops))
                .collect(),
            Expr::Struct(s) => entries(&s.entries)
                .into_iter()
                .map(|x| (x, loops))
                .collect(),
            Expr::Select(s) => {
                self.selects.insert(s.field.clone());
                if matches!(&s.operand.expr, Expr::Ident(root) if root == "entity") {
                    self.fields.insert(s.field.clone());
                }
                if let Expr::Select(inner) = &s.operand.expr
                    && matches!(&inner.operand.expr, Expr::Ident(root) if root == "entity")
                {
                    self.entity_paths
                        .insert((inner.field.clone(), s.field.clone()));
                }
                vec![(&*s.operand, loops)]
            }
            Expr::Ident(_) | Expr::Literal(_) | Expr::Unspecified => vec![],
        }
    }
}

/// The expressions inside map and struct literal entries.
fn entries(entries: &[cel::common::ast::IdedEntryExpr]) -> Vec<&IdedExpr> {
    entries
        .iter()
        .flat_map(|e| match &e.expr {
            EntryExpr::MapEntry(me) => vec![&me.key, &me.value],
            EntryExpr::StructField(f) => vec![&f.value],
        })
        .collect()
}

/// The functions of a portal's owner's expressions, by name: CEL's standard library and its strings
/// extension. This list is a promise (`docs/design/cel-contract.md` §3), so it is written out: a
/// new version of the `cel` crate that brings more functions does not widen what `seikika validate`
/// accepts, and one that loses a function fails a test.
pub const FUNCTIONS: &[&str] = &[
    "bool",
    "bytes",
    "charAt",
    "contains",
    "double",
    "duration",
    "dyn",
    "endsWith",
    "format",
    "getDate",
    "getDayOfMonth",
    "getDayOfWeek",
    "getDayOfYear",
    "getFullYear",
    "getHours",
    "getMilliseconds",
    "getMinutes",
    "getMonth",
    "getSeconds",
    "indexOf",
    "int",
    "join",
    "lastIndexOf",
    "lowerAscii",
    "matches",
    "replace",
    "reverse",
    "size",
    "split",
    "startsWith",
    "string",
    "substring",
    "timestamp",
    "trim",
    "type",
    "uint",
    "upperAscii",
];

/// Whether an expression of a portal's owner may call `name`, as a global or a member function.
pub fn declared(name: &str) -> bool {
    FUNCTIONS.contains(&name)
}

/// Analyse `expr`, or the parse error.
pub fn analyse(expr: &str) -> Result<Analysis, String> {
    let program = cel::Program::compile(expr).map_err(|e| e.to_string())?;
    let mut w = Walk::default();
    w.expr(program.expression(), 1, 0, false);
    let functions: Vec<String> = w.functions.into_iter().collect();
    let undeclared = functions.iter().filter(|f| !declared(f)).cloned().collect();
    Ok(Analysis {
        nodes: w.nodes,
        depth: w.depth,
        comprehension_depth: w.comprehension_depth,
        fields: w.fields.into_iter().collect(),
        entity_paths: w.entity_paths.into_iter().collect(),
        identifiers: w.identifiers,
        value_identifiers: w.value_identifiers,
        selects: w.selects.into_iter().collect(),
        functions,
        undeclared,
    })
}

/// The `entity.<field> == '<string>'` comparisons that `expr` requires: its top-level `&&`
/// conjuncts of that form, either way round. An entity the expression accepts has every one of
/// them, so a caller may narrow candidates by them before evaluating it.
pub fn required_equalities(expr: &str) -> Vec<(String, String)> {
    cel::Program::compile(expr).map_or_else(|_| Vec::new(), |p| equalities_in(p.expression()))
}

/// [`required_equalities`] of an expression that is parsed already.
pub(crate) fn equalities_in(expr: &IdedExpr) -> Vec<(String, String)> {
    fn walk(e: &IdedExpr, out: &mut Vec<(String, String)>) {
        let Expr::Call(c) = &e.expr else { return };
        match (c.func_name.as_str(), c.target.is_none(), c.args.as_slice()) {
            ("_&&_", true, [a, b]) => {
                walk(a, out);
                walk(b, out);
            }
            ("_==_", true, [a, b]) => {
                if let Some(eq) = field_literal(a, b).or_else(|| field_literal(b, a)) {
                    out.push(eq);
                }
            }
            _ => {}
        }
    }
    fn field_literal(f: &IdedExpr, l: &IdedExpr) -> Option<(String, String)> {
        let Expr::Select(s) = &f.expr else {
            return None;
        };
        let Expr::Literal(cel::common::ast::LiteralValue::String(v)) = &l.expr else {
            return None;
        };
        (matches!(&s.operand.expr, Expr::Ident(root) if root == "entity") && !s.test)
            .then(|| (s.field.clone(), v.inner().to_owned()))
    }
    let mut out = Vec::new();
    walk(expr, &mut out);
    out
}

/// The `entity` paths (`system`, `spec.owner`) that `expr` compares with `null` (`==` or `!=`,
/// either way round) without also testing them with `has()`. Reading an absent field is an error
/// in CEL, so on an entity without the field the comparison is unknown, not `true` or `false`.
pub fn unguarded_null_comparisons(expr: &str) -> Vec<String> {
    /// `entity.a.b` as `a.b`; `test` reads a `has()` macro's select as the path it tests.
    fn path(e: &IdedExpr, test: bool) -> Option<String> {
        let Expr::Select(s) = &e.expr else {
            return None;
        };
        if s.test != test {
            return None;
        }
        match &s.operand.expr {
            Expr::Ident(root) if root == "entity" => Some(s.field.clone()),
            _ => path(&s.operand, false).map(|p| format!("{p}.{}", s.field)),
        }
    }
    fn is_null(e: &IdedExpr) -> bool {
        matches!(&e.expr, Expr::Literal(cel::common::ast::LiteralValue::Null))
    }
    fn walk(e: &IdedExpr, compared: &mut BTreeSet<String>, tested: &mut BTreeSet<String>) {
        tested.extend(path(e, true));
        let children: Vec<&IdedExpr> = match &e.expr {
            Expr::Call(c) => {
                if let ("_==_" | "_!=_", true, [a, b]) =
                    (c.func_name.as_str(), c.target.is_none(), c.args.as_slice())
                {
                    let field = if is_null(b) { a } else { b };
                    if is_null(a) != is_null(b) {
                        compared.extend(path(field, false));
                    }
                }
                c.target.iter().map(|t| &**t).chain(&c.args).collect()
            }
            Expr::Comprehension(c) => vec![
                &c.iter_range,
                &c.accu_init,
                &c.loop_cond,
                &c.loop_step,
                &c.result,
            ],
            Expr::List(l) => l.elements.iter().collect(),
            Expr::Map(m) => entries(&m.entries),
            Expr::Struct(s) => entries(&s.entries),
            Expr::Select(s) => vec![&*s.operand],
            Expr::Ident(_) | Expr::Literal(_) | Expr::Unspecified => vec![],
        };
        for child in children {
            walk(child, compared, tested);
        }
    }
    let (mut compared, mut tested) = (BTreeSet::new(), BTreeSet::new());
    if let Ok(p) = cel::Program::compile(expr) {
        walk(p.expression(), &mut compared, &mut tested);
    }
    compared.difference(&tested).cloned().collect()
}

/// A scorecard level or rule outcome required by a fixture assertion.
#[derive(Debug, PartialEq, Eq)]
pub struct ScoreAssertion {
    pub card: String,
    pub entity: String,
    /// A rule and its asserted status, or `evidence` for an asserted diagnostic.
    pub rule: Option<(String, String)>,
}

fn string_literal(e: &IdedExpr) -> Option<&str> {
    match &e.expr {
        Expr::Literal(cel::common::ast::LiteralValue::String(s)) => Some(s.inner()),
        _ => None,
    }
}

/// Literal scorecard names referenced by global `score(card, entity)` calls.
/// A reference alone does not guarantee that an assertion checks an outcome.
pub fn referenced_scorecards(source: &str) -> Result<BTreeSet<String>, String> {
    let program = cel::Program::compile(source).map_err(|e| e.to_string())?;
    let mut stack = vec![program.expression()];
    let mut cards = BTreeSet::new();
    let mut walk = Walk::default();
    while let Some(node) = stack.pop() {
        if let Expr::Call(call) = &node.expr
            && call.target.is_none()
            && call.func_name == "score"
            && let [card, _] = call.args.as_slice()
            && let Some(name) = string_literal(card)
        {
            cards.insert(name.to_owned());
        }
        stack.extend(walk.children(node, 0).into_iter().map(|(child, _)| child));
    }
    Ok(cards)
}

fn score_selection(e: &IdedExpr) -> Option<(&str, &str, &str)> {
    let Expr::Select(select) = &e.expr else {
        return None;
    };
    let Expr::Call(score) = &select.operand.expr else {
        return None;
    };
    match score.args.as_slice() {
        [card, id] if score.func_name == "score" && score.target.is_none() && !select.test => {
            Some((string_literal(card)?, string_literal(id)?, &select.field))
        }
        _ => None,
    }
}

fn is_literal(e: &IdedExpr) -> bool {
    match &e.expr {
        Expr::Literal(_) => true,
        Expr::List(list) => list.elements.iter().all(is_literal),
        _ => false,
    }
}

fn score_comparison(left: &IdedExpr, right: &IdedExpr) -> Option<ScoreAssertion> {
    if let Some((card, entity, "level")) = score_selection(left) {
        string_literal(right)?;
        return Some(ScoreAssertion {
            card: card.into(),
            entity: entity.into(),
            rule: None,
        });
    }
    let Expr::Call(index) = &left.expr else {
        return None;
    };
    let [map, key] = index.args.as_slice() else {
        return None;
    };
    if index.func_name != "_[_]" || index.target.is_some() {
        return None;
    }
    let (card, entity, field) = score_selection(map)?;
    let rule = string_literal(key)?;
    let outcome = match field {
        "rules" => match string_literal(right)? {
            o @ ("pass" | "fail" | "unknown" | "skipped" | "waived") => o,
            _ => return None,
        },
        "evidence" if is_literal(right) => "evidence",
        _ => return None,
    };
    Some(ScoreAssertion {
        card: card.into(),
        entity: entity.into(),
        rule: Some((rule.into(), outcome.into())),
    })
}

/// Recognize direct score comparisons in required branches of an assertion. For example, an
/// operand of `||` may be skipped, and text inside a string is never a score comparison.
pub(crate) fn score_assertions(expr: &IdedExpr) -> Vec<ScoreAssertion> {
    fn walk(e: &IdedExpr, out: &mut Vec<ScoreAssertion>) {
        let Expr::Call(c) = &e.expr else { return };
        match (c.func_name.as_str(), c.target.is_none(), c.args.as_slice()) {
            ("_&&_", true, [a, b]) => {
                walk(a, out);
                walk(b, out);
            }
            ("_==_", true, [a, b]) => {
                out.extend(score_comparison(a, b).or_else(|| score_comparison(b, a)));
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    walk(expr, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_required_score_comparisons() {
        let assertions = |src| crate::Expr::compile(src).unwrap().score_assertions();
        let a = |card: &str, entity: &str, rule: &str, outcome: &str| ScoreAssertion {
            card: card.into(),
            entity: entity.into(),
            rule: Some((rule.into(), outcome.into())),
        };
        assert_eq!(
            assertions(
                "score('a', 'x:1').rules['first'] == 'pass' &&
                 score('b', 'x:2').evidence['second'] == ['missing'] &&
                 'gold' == score('c', 'x:3').level",
            ),
            [
                a("a", "x:1", "first", "pass"),
                a("b", "x:2", "second", "evidence"),
                ScoreAssertion {
                    card: "c".into(),
                    entity: "x:3".into(),
                    rule: None
                },
            ]
        );
        for source in [
            "true || score('a', 'x:1').rules['first'] == 'pass'",
            "score('a', 'x:1').rules['first'] == score('a', 'x:1').rules['first']",
            "score('a', 'x:1').rules['first'] != 'fail'",
            "score('a', 'x:1').evidence['first'] == score('a', 'x:1').evidence['first']",
            "true || string(\"score('a', 'x:1').rules['first'] == 'pass'\") == ''",
        ] {
            assert!(assertions(source).is_empty(), "{source}");
        }
    }

    #[test]
    fn every_listed_function_exists() {
        for name in FUNCTIONS {
            // Either call fails with "no such overload" when the function exists.
            let exists = [format!("{name}()"), format!("'a'.{name}()")]
                .iter()
                .any(|call| {
                    let program = cel::Program::compile(call).unwrap();
                    !matches!(
                        program.execute(&crate::eval::library()),
                        Err(cel::ExecutionError::UndeclaredReference(_))
                    )
                });
            assert!(exists, "{name}");
        }
        for name in ["now", "value", "optional", "quote", "sort", "greatest"] {
            assert!(!declared(name), "{name}");
        }
    }

    #[test]
    fn finds_null_comparisons_without_has() {
        assert_eq!(
            unguarded_null_comparisons("entity.system != null"),
            ["system"]
        );
        assert_eq!(unguarded_null_comparisons("null == entity.a.b"), ["a.b"]);
        assert_eq!(
            unguarded_null_comparisons("entity.items.all(i, entity.x != null)"),
            ["x"]
        );
        assert_eq!(
            unguarded_null_comparisons("[{'none': entity.x == null}, P{a: entity.y == null}]"),
            ["x", "y"]
        );
        for none in [
            "has(entity.system)",
            "entity.system != ''",
            "has(entity.a.b) && entity.a.b != null",
            "!has(entity.x) || entity.x == null",
            "null == null",
            "other.x != null",
            "not cel (",
        ] {
            assert!(unguarded_null_comparisons(none).is_empty(), "{none}");
        }
    }

    #[test]
    fn finds_the_equalities_a_filter_requires() {
        let eq = |f: &str, v: &str| (f.to_owned(), v.to_owned());
        assert_eq!(
            required_equalities("entity.owner == 'group:g3'"),
            [eq("owner", "group:g3")]
        );
        assert_eq!(
            required_equalities("'prod' == entity.tier && entity.lines > 3 && entity.a == 'x'"),
            [eq("tier", "prod"), eq("a", "x")]
        );
        for none in [
            "entity.owner == 'a' || entity.owner == 'b'",
            "!(entity.owner == 'a')",
            "entity.owner == other.owner",
            "entity.size == 3",
            "entity.meta.owner == 'a'",
            "has(entity.owner) == 'a'",
            "not valid CEL ((",
        ] {
            assert!(required_equalities(none).is_empty(), "{none}");
        }
    }

    #[test]
    fn measures_size_fields_and_loops() {
        let a = analyse("entity.functions.filter(f, f.lines > 80).size() == 0 && entity.crateDoc")
            .unwrap();
        assert_eq!(a.fields, ["crateDoc", "functions"]);
        assert_eq!(a.comprehension_depth, 1);
        assert!(a.functions.contains(&"size".to_owned()));
        assert!(a.undeclared.is_empty());
        let nested = analyse("entity.a.all(x, entity.b.exists(y, y == x))").unwrap();
        assert_eq!(nested.comprehension_depth, 2);
        assert!(analyse("entity.x == 1").unwrap().nodes < a.nodes);
    }

    #[test]
    fn finds_undeclared_functions() {
        // Both reached Seikika for Seikika's manifests and failed only at evaluation time.
        assert_eq!(
            analyse("semver(entity.version)").unwrap().undeclared,
            ["semver"]
        );
        assert_eq!(
            analyse("[[1], [2]].flatten()").unwrap().undeclared,
            ["flatten"]
        );
        for ok in [
            "entity.s.startsWith('a')",
            "entity.s.matches('^a')",
            "entity.xs.join(', ')",
            "string(1)",
            "size([1])",
            "has(entity.x)",
        ] {
            assert!(analyse(ok).unwrap().undeclared.is_empty(), "{ok}");
        }
    }
}
