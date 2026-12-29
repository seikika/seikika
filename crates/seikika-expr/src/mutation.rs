//! Deterministic single edits to Boolean CEL checks. The parser identifies
//! operators, so text inside strings and comments is never treated as code.
//! This module checks syntax, not types or semantic equivalence.

use crate::analysis::Walk;
use cel::Program;
use cel::common::ast::{Expr, IdedExpr, LiteralValue, operators as op};
use std::collections::BTreeSet;

/// The change at one expression node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Negate the complete predicate.
    Invert,
    /// Keep only the right operand of a top-level conjunction or disjunction.
    DropLeft,
    /// Keep only the left operand of a top-level conjunction or disjunction.
    DropRight,
    /// Toggle strictness, or increment the integer in an equality.
    Boundary,
}

impl Edit {
    /// Stable operation label for reports.
    pub fn name(self) -> &'static str {
        match self {
            Self::Invert => "invert",
            Self::DropLeft => "drop-left",
            Self::DropRight => "drop-right",
            Self::Boundary => "edge",
        }
    }
}

/// One compilable replacement. Scope IDs to the check and its source revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutation {
    /// Operation and zero-based AST child path, independent of whitespace.
    pub id: String,
    /// Mutation operator.
    pub edit: Edit,
    /// Entire mutated CEL source.
    pub source: String,
    /// Root inversion, direct field bound, or two simple atoms on distinct fields.
    pub direct: bool,
}

fn field(node: &IdedExpr) -> Option<&str> {
    if let Expr::Select(s) = &node.expr
        && !s.test
        && matches!(&s.operand.expr, Expr::Ident(x) if x == "entity")
    {
        Some(&s.field)
    } else {
        None
    }
}

fn atom(node: &IdedExpr) -> Option<&str> {
    let Expr::Call(c) = &node.expr else {
        return field(node);
    };
    let [lhs, rhs] = c.args.as_slice() else {
        return None;
    };
    if !matches!(
        c.func_name.as_str(),
        op::LESS | op::LESS_EQUALS | op::GREATER | op::GREATER_EQUALS | op::EQUALS | op::NOT_EQUALS
    ) || !matches!(
        rhs.expr,
        Expr::Literal(LiteralValue::Int(_) | LiteralValue::String(_))
    ) {
        return None;
    }
    if let Expr::Call(size) = &lhs.expr
        && size.func_name == "size"
        && size.args.is_empty()
    {
        field(size.target.as_deref()?)
    } else {
        field(lhs)
    }
}

struct Generator<'a> {
    text: &'a str,
    program: &'a Program,
    edits: Vec<Mutation>,
    seen: BTreeSet<String>,
    walk: Walk,
}

impl Generator<'_> {
    fn emit(&mut self, edit: Edit, path: &str, source: String, direct: bool) -> Result<(), String> {
        if source == self.text || !self.seen.insert(source.clone()) {
            return Ok(());
        }
        Program::compile(&source).map_err(|e| format!("{} at {path}: {e}", edit.name()))?;
        self.edits.push(Mutation {
            id: format!("{}@{path}", edit.name()),
            edit,
            source,
            direct,
        });
        Ok(())
    }

    // cel-rust exposes inclusive token offsets, not subtree ranges. Require
    // the expected spelling before editing, including for macro expansions.
    fn token(&self, node: &IdedExpr, spelling: &str) -> Option<std::ops::Range<usize>> {
        let (start, stop) = self.program.source_info().offset_for(node.id)?;
        let start = start as usize;
        let span = start..(stop as usize).checked_add(1)?;
        (self.text.get(span.clone()) == Some(spelling)).then_some(span)
    }

    fn split(
        &mut self,
        node: &IdedExpr,
        lhs: &IdedExpr,
        rhs: &IdedExpr,
        op: &str,
    ) -> Result<(), String> {
        let span = self
            .token(node, op)
            .ok_or("logical operator location unavailable")?;
        let mut left = self.text[..span.start].trim();
        let right = self.text[span.end..].trim();
        // Outer parentheses straddle the operator. Move the unmatched
        // openings to the right arm. Searching backwards for ')' would
        // mistake trailing comment text for syntax.
        let mut openings = 0;
        while Program::compile(left).is_err() {
            while left.starts_with("//") {
                left = left
                    .split_once('\n')
                    .ok_or("missing left operand")?
                    .1
                    .trim_start();
            }
            left = left
                .strip_prefix('(')
                .ok_or("cannot isolate left operand")?
                .trim();
            openings += 1;
        }
        let direct = matches!((atom(lhs),atom(rhs)),(Some(a),Some(b)) if a!=b);
        self.emit(Edit::DropLeft, "root", "(".repeat(openings) + right, direct)?;
        self.emit(Edit::DropRight, "root", left.to_owned(), direct)
    }

    fn visit(&mut self, node: &IdedExpr, path: &str) -> Result<(), String> {
        if let Expr::Call(c) = &node.expr
            && let [lhs, rhs] = c.args.as_slice()
        {
            let name = c.func_name.as_str();
            if path == "root" && matches!(name, op::LOGICAL_AND | op::LOGICAL_OR) {
                self.split(
                    node,
                    lhs,
                    rhs,
                    if name == op::LOGICAL_AND { "&&" } else { "||" },
                )?;
            }
            if let Expr::Literal(LiteralValue::Int(value)) = &rhs.expr
                && **value >= 0
            {
                let (target, old, new) = match name {
                    op::LESS => (node, "<".into(), "<=".into()),
                    op::LESS_EQUALS => (node, "<=".into(), "<".into()),
                    op::GREATER => (node, ">".into(), ">=".into()),
                    op::GREATER_EQUALS => (node, ">=".into(), ">".into()),
                    op::EQUALS if **value < i64::MAX => {
                        (rhs, value.inner().to_string(), (**value + 1).to_string())
                    }
                    _ => return self.children(node, path),
                };
                if let Some(span) = self.token(target, &old) {
                    let mut source = self.text.to_owned();
                    source.replace_range(span, &new);
                    self.emit(
                        Edit::Boundary,
                        path,
                        source,
                        path == "root" && field(lhs).is_some(),
                    )?;
                }
            }
        }
        self.children(node, path)
    }

    fn children(&mut self, node: &IdedExpr, path: &str) -> Result<(), String> {
        for (i, (child, _)) in self.walk.children(node, 0).into_iter().enumerate() {
            self.visit(child, &format!("{path}.{i}"))?;
        }
        Ok(())
    }
}

/// Parse a Boolean check and emit distinct replacements in preorder.
/// Boundaries target signed, nonnegative integer literals on the right.
/// Equality increments require a decimal literal that can be incremented without overflow.
/// Parser-generated nodes with no matching source token are skipped.
pub fn generate(source: &str) -> Result<Vec<Mutation>, String> {
    let program = Program::compile(source).map_err(|e| e.to_string())?;
    let root = program.expression();
    let mut generator = Generator {
        text: source,
        program: &program,
        edits: Vec::new(),
        seen: BTreeSet::new(),
        walk: Walk::default(),
    };
    let mut negated = format!("!({source})");
    if source.contains("//") && Program::compile(&negated).is_err() {
        negated = format!("!({source}\n)");
    }
    generator.emit(Edit::Invert, "root", negated, true)?;
    generator.visit(root, "root")?;
    Ok(generator.edits)
}
