//! An expression that somebody sends with a request, such as a list's filter. What a portal's owner
//! writes runs as it is. This runs on the server of others, so it may take only so much time and
//! memory: loops are counted, and nothing in one may make values that grow as it runs.

use crate::eval::{Expr, ExprValue};
use cel::common::ast::{CallExpr, EntryExpr, Expr as Ast, IdedExpr, LiteralValue, operators};
use cel::{Context, Env, ExecutionError, RuntimeOptions};
use regex::Regex;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Duration;

/// The longest expression, in bytes: a list of a hundred ids fits.
const LONGEST: usize = 8_000;
/// How deep brackets nest. The parser recurses, and running out of stack ends the process: an
/// unoptimised build has room for about 11 on a worker's 2 MB.
const NESTED: usize = 9;
/// Turns of all loops together, for one entity.
const TURNS: u64 = 10_000;
/// Values that the lists and maps written inside loops hold together: each turn makes them again.
const WRITTEN_IN_LOOPS: usize = 100;
/// `matches` calls.
const PATTERNS: usize = 10;
/// The largest compiled pattern, in bytes. Compiling one of these takes about a millisecond.
const PATTERN: usize = 64 * 1024;
/// How much processor time one evaluation may take. Ordinary ones take microseconds. Time on the
/// clock would not do: a busy machine pauses them.
const LONGEST_RUN: Duration = Duration::from_millis(100);
/// What a call of `matches` becomes: the same with the pattern compiled already. The library would
/// compile it again for each entity. No expression can name it, because of the space.
const COMPILED: &str = "compiled matches";

thread_local! {
    static ROOT: Context<'static, 'static> = {
        let mut env = Env::stdlib();
        env.set_options(RuntimeOptions::default().with_max_iterations(TURNS));
        crate::ordered::declare(&mut env).expect("no function has that name");
        let mut root = Context::with_env(Arc::new(env));
        root.add_function(COMPILED, |text: Arc<String>, pattern: i64| {
            PATTERNS_IN_USE.with_borrow(|patterns| patterns[pattern as usize].is_match(&text))
        })
        .expect("the standard library has no such name");
        root
    };
    /// The patterns of the question that this thread evaluates.
    static PATTERNS_IN_USE: RefCell<Arc<[Regex]>> = RefCell::new(Arc::new([]));
    static ASKED: Cell<u64> = const { Cell::new(0) };
}

/// How many questions this thread has evaluated (work on another thread is not in it), for tests that
/// none is asked about something hidden.
/// Do not put it in an answer: it tells how much there is.
#[doc(hidden)]
pub fn asked() -> u64 {
    ASKED.get()
}

/// Processor time that this thread has used. Not the time that passed: on a busy machine a quick
/// filter waits long for a processor, which is not its caller's doing. The difference of two values
/// means something only without an `await` between them that lets the task change threads.
pub fn worked() -> Duration {
    #[cfg(unix)]
    {
        let time = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
        Duration::new(
            u64::try_from(time.tv_sec).unwrap_or_default(),
            u32::try_from(time.tv_nsec).unwrap_or_default(),
        )
    }
    #[cfg(not(unix))]
    {
        static START: std::sync::LazyLock<std::time::Instant> =
            std::sync::LazyLock::new(std::time::Instant::now);
        START.elapsed()
    }
}

/// Why a question has no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unanswered {
    /// It takes more work than one evaluation may.
    TooMuchWork,
    /// It does not fit these values, such as a comparison of a string with a number.
    Failed(String),
}

/// A compiled expression from a caller.
#[derive(Debug, Clone)]
pub struct Question {
    expr: IdedExpr,
    patterns: Arc<[Regex]>,
}

impl Question {
    /// Parse `source`, and refuse what could grow without bound. The error says what to change.
    pub fn compile(source: &str) -> Result<Self, String> {
        if source.len() > LONGEST {
            return Err(format!("it is longer than {LONGEST} bytes"));
        }
        if nesting(source) > NESTED {
            return Err(format!("its brackets are nested more than {NESTED} deep"));
        }
        let expr = Expr::compile(source)?;
        let mut expr = expr.ast().clone();
        let mut seen = Seen::default();
        seen.walk(&mut expr, false)?;
        crate::ordered::fix(&mut expr);
        Ok(Self {
            expr,
            patterns: seen.patterns.into(),
        })
    }

    /// The `entity.<field> == '<string>'` comparisons that it requires.
    pub fn required_equalities(&self) -> Vec<(String, String)> {
        crate::analysis::equalities_in(&self.expr)
    }

    /// Evaluate it with `vars` bound.
    pub fn eval(&self, vars: &[(&str, &ExprValue)]) -> Result<ExprValue, Unanswered> {
        ASKED.set(ASKED.get() + 1);
        let began = worked();
        let too_long = || worked().saturating_sub(began) >= LONGEST_RUN;
        let answer = ROOT.with(|root| {
            let mut ctx = root.new_inner_scope();
            ctx.set_interrupt(&too_long);
            for (name, value) in vars {
                ctx.add_variable_from_value(*name, value.0.clone());
            }
            PATTERNS_IN_USE.set(self.patterns.clone());
            ctx.resolve(&self.expr).map(ExprValue)
        });
        match answer {
            Err(ExecutionError::Interrupted | ExecutionError::IterationBudgetExceeded { .. }) => {
                Err(Unanswered::TooMuchWork)
            }
            Err(error) => Err(Unanswered::Failed(error.to_string())),
            Ok(value) => Ok(value),
        }
    }
}

/// How deep the brackets of `source` nest. It counts those inside strings too: the parser has a limit
/// of its own, so this needs to be right only for what people write.
fn nesting(source: &str) -> usize {
    let mut depth = 0usize;
    let mut deepest = 0;
    for byte in source.bytes() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        deepest = deepest.max(depth);
    }
    deepest
}

/// What a walk over an expression has counted.
#[derive(Default)]
struct Seen {
    patterns: Vec<Regex>,
    written: usize,
}

impl Seen {
    fn walk(&mut self, e: &mut IdedExpr, looped: bool) -> Result<(), String> {
        match &mut e.expr {
            Ast::Call(call) => {
                if call.func_name == "matches" {
                    self.pattern(call)?;
                }
                if looped && call.func_name == operators::ADD && !call.args.iter().any(is_number) {
                    return Err(
                        "inside all, exists, map or filter, one side of + is a number".into(),
                    );
                }
                call.target
                    .iter_mut()
                    .map(|target| &mut **target)
                    .chain(&mut call.args)
                    .try_for_each(|arg| self.walk(arg, looped))
            }
            Ast::Select(select) => self.walk(&mut select.operand, looped),
            Ast::Comprehension(c) => {
                self.walk(&mut c.iter_range, looped)?;
                self.walk(&mut c.loop_cond, true)?;
                self.step(&mut c.loop_step, &c.accu_var)
            }
            Ast::List(list) => {
                if looped {
                    list.elements.iter().try_for_each(|e| self.written(e))?;
                }
                list.elements
                    .iter_mut()
                    .try_for_each(|e| self.walk(e, looped))
            }
            Ast::Map(_) | Ast::Struct(_) if looped => {
                Err("a map cannot be made inside all, exists, map or filter".into())
            }
            Ast::Map(map) => map
                .entries
                .iter_mut()
                .try_for_each(|entry| match &mut entry.expr {
                    EntryExpr::MapEntry(entry) => {
                        self.walk(&mut entry.key, looped)?;
                        self.walk(&mut entry.value, looped)
                    }
                    EntryExpr::StructField(field) => self.walk(&mut field.value, looped),
                }),
            Ast::Struct(_) => Err("it makes a struct, and none is known here".into()),
            Ast::Ident(_) | Ast::Literal(_) | Ast::Unspecified => Ok(()),
        }
    }

    /// The step of a loop, which adds one element to the result so far. The macro wrote that `+`,
    /// not the caller.
    fn step(&mut self, e: &mut IdedExpr, result: &str) -> Result<(), String> {
        let is_result = |e: &IdedExpr| matches!(&e.expr, Ast::Ident(name) if name == result);
        match &mut e.expr {
            Ast::Call(call) if call.func_name == operators::ADD && is_result(&call.args[0]) => {
                match &mut call.args[1].expr {
                    Ast::List(one) => one.elements.iter_mut().try_for_each(|e| self.walk(e, true)),
                    _ => self.walk(&mut call.args[1], true),
                }
            }
            Ast::Call(call) if call.func_name == operators::CONDITIONAL => {
                self.walk(&mut call.args[0], true)?;
                call.args[1..]
                    .iter_mut()
                    .try_for_each(|arg| self.step(arg, result))
            }
            _ => self.walk(e, true),
        }
    }

    /// An element of a list written inside a loop.
    fn written(&mut self, e: &IdedExpr) -> Result<(), String> {
        self.written += 1;
        if self.written > WRITTEN_IN_LOOPS {
            return Err(format!(
                "the lists inside all, exists, map and filter hold more than {WRITTEN_IN_LOOPS} values"
            ));
        }
        match &e.expr {
            Ast::Literal(_) => Ok(()),
            _ => Err("a list inside all, exists, map or filter holds only literals".into()),
        }
    }

    /// Compile the pattern of a call of `matches`, and have the call use it.
    fn pattern(&mut self, call: &mut CallExpr) -> Result<(), String> {
        if self.patterns.len() == PATTERNS {
            return Err(format!("it calls matches more than {PATTERNS} times"));
        }
        let pattern = call.args.pop();
        let Some(Ast::Literal(LiteralValue::String(pattern))) = pattern.map(|a| a.expr) else {
            return Err("the pattern of matches must be a literal string".into());
        };
        let compiled = regex::RegexBuilder::new(pattern.inner())
            .size_limit(PATTERN)
            .build()
            .map_err(|e| match e {
                regex::Error::CompiledTooBig(_) => "the pattern of matches is too large".to_owned(),
                other => format!("the pattern of matches is not valid: {other}"),
            })?;
        // `text.matches(p)` and `matches(text, p)` are the same.
        let text = call.target.take().map(|t| *t).or_else(|| call.args.pop());
        let Some(text) = text.filter(|_| call.args.is_empty()) else {
            return Err("matches takes one text and one pattern".into());
        };
        let index = i64::try_from(self.patterns.len()).expect("a few patterns");
        self.patterns.push(compiled);
        call.func_name = COMPILED.into();
        call.args = vec![
            text,
            IdedExpr {
                id: 0,
                expr: Ast::Literal(LiteralValue::Int(index.into())),
            },
        ];
        Ok(())
    }
}

fn is_number(e: &IdedExpr) -> bool {
    matches!(
        &e.expr,
        Ast::Literal(LiteralValue::Int(_) | LiteralValue::UInt(_) | LiteralValue::Double(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entity() -> ExprValue {
        ExprValue::from_json(&json!({
            "title": "Payments", "tags": ["api", "java"], "links": [{"n": 1}, {"n": 2}],
        }))
    }

    fn ask(source: &str) -> Result<bool, Unanswered> {
        let question = Question::compile(source).unwrap_or_else(|e| panic!("{source}: {e}"));
        let answer = question.eval(&[("entity", &entity())])?;
        Ok(answer.as_bool().unwrap())
    }

    /// A test that nothing hidden is asked about relies on this.
    #[test]
    fn every_evaluation_counts_also_one_that_fails() {
        let before = asked();
        assert!(Question::compile("true").unwrap().eval(&[]).is_ok());
        assert!(Question::compile("missing").unwrap().eval(&[]).is_err());
        assert_eq!(asked() - before, 2);
    }

    #[test]
    fn ordinary_filters_are_answered() {
        for source in [
            "entity.title == 'Payments' && !has(entity.owner)",
            "entity.tags.exists(t, t in ['java', 'kotlin']) && 'api' in entity.tags",
            "entity.links.map(l, l.n + 1) == [2, 3] && entity.links[0] == {'n': 1}",
            "entity.links.filter(l, l.n > 1).size() == 1 && entity.links.exists_one(l, l.n == 1)",
            "entity.title.matches('(?i)^pay\\\\w+$') && entity.title + '!' == 'Payments!'",
            "entity.links.all(l, entity.tags.exists(t, t.startsWith('j') && l.n < 3))",
        ] {
            assert_eq!(ask(source), Ok(true), "{source}");
        }
        assert!(matches!(
            ask("entity.title < 3"),
            Err(Unanswered::Failed(_))
        ));
    }

    #[test]
    fn a_busy_machine_does_not_make_a_filter_too_much_work() {
        let list = format!("[{}]", vec!["0"; 16].join(","));
        let source = format!("{list}.all(a, {list}.all(b, {list}.all(c, true)))");
        let done = std::sync::atomic::AtomicBool::new(false);
        let busy = || {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                std::hint::spin_loop()
            }
        };
        std::thread::scope(|scope| {
            let threads = std::thread::available_parallelism().unwrap().get() * 16;
            for _ in 0..threads {
                scope.spawn(busy);
            }
            let answers: Vec<_> = (0..5).map(|_| ask(&source)).collect();
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(answers, vec![Ok(true); 5]);
        });
    }

    #[test]
    fn what_a_filter_requires_is_known_before_it_runs() {
        let question = Question::compile("entity.kind == 'API' && entity.title != ''").unwrap();
        let kind = ("kind".to_owned(), "API".to_owned());
        assert_eq!(question.required_equalities(), [kind]);
    }

    #[test]
    fn a_question_that_loops_too_often_ends() {
        let ten = "[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]";
        let mut source = "a0 >= 0".to_owned();
        for depth in 0..7 {
            source = format!("{ten}.all(a{depth}, {source})");
        }
        assert_eq!(ask(&source), Err(Unanswered::TooMuchWork));
        let many = "[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21]";
        let lists = format!("{many}.all(a, {many}.all(b, {many}.all(c, true)))");
        assert_eq!(ask(&lists), Err(Unanswered::TooMuchWork));
        // The answer of one side does not hide it.
        assert_eq!(
            ask(&format!("{lists} || true")),
            Err(Unanswered::TooMuchWork)
        );
    }

    #[test]
    fn a_question_with_few_turns_but_slow_ones_ends() {
        let list = format!("[{}]", vec!["0"; 16].join(","));
        // 4,368 turns at most, so the count of turns does not stop it.
        let all = |of| format!("{list}.all(a, {list}.all(b, {list}.all(c, {of})))");
        assert_eq!(ask(&all("true")), Ok(true));
        // No single letter to look for, so each match reads the whole title.
        let slow = Question::compile(&all("!entity.title.matches('[a-d]+[e-z]')")).unwrap();
        let entity = ExprValue::from_json(&json!({"title": "a".repeat(200_000)}));
        let answer = slow.eval(&[("entity", &entity)]);
        assert_eq!(answer.err(), Some(Unanswered::TooMuchWork));
    }

    #[test]
    fn deep_nesting_does_not_end_the_process() {
        for (open, close) in [("(", ")"), ("[", "]"), ("size(", ")"), ("{1:", "}")] {
            let nested = |depth| format!("{}1{}", open.repeat(depth), close.repeat(depth));
            Question::compile(&nested(NESTED)).unwrap();
            for depth in [NESTED + 1, 90, (LONGEST - 1) / (open.len() + close.len())] {
                let refused = Question::compile(&nested(depth)).unwrap_err();
                assert!(refused.contains("nested"), "{open} {depth}: {refused}");
            }
        }
        // These nest without brackets. Whether they are accepted does not matter here.
        for source in [
            format!("{}true", "!".repeat(LONGEST - 4)),
            format!("1{}", "+1".repeat(LONGEST / 2 - 1)),
            format!("a{}", ".a".repeat(LONGEST / 2 - 1)),
            format!("a{}", "[0]".repeat(LONGEST / 3 - 1)),
            format!("true{}", "||true".repeat(LONGEST / 6 - 1)),
            format!("true{}", "?true:true".repeat(LONGEST / 10 - 1)),
        ] {
            if let Ok(question) = Question::compile(&source) {
                let _ = question.eval(&[]);
            }
        }
    }

    /// No page mentions them. Whether they stay is open (docs/design/cel-contract.md §7).
    #[test]
    fn optional_values_are_accepted() {
        let q = Question::compile("optional.of(1).orValue(2) == 1").unwrap();
        assert_eq!(q.eval(&[]).ok().and_then(|v| v.as_bool()), Some(true));
        assert!(Question::compile("optional.none().hasValue()").is_ok());
    }

    #[test]
    fn what_could_grow_is_refused_with_a_reason() {
        for (source, reason) in [
            ("['x'].map(a, a + a).map(b, b + b) == []", "one side of +"),
            ("entity.tags.map(t, [t, t]).size() > 0", "only literals"),
            ("entity.tags.map(t, {'a': t}).size() > 0", "a map"),
            ("{'a': entity.title.matches(entity.title)} == {}", "literal"),
            ("Point{x: 1} == entity.title", "a struct"),
            (
                "entity.title.matches('(a?){1000}(a?){1000}a{1000}')",
                "too large",
            ),
            ("entity.title.matches(entity.title)", "literal"),
            ("entity.title.matches('(')", "not valid"),
            ("matches(entity.title, 'a', 'b')", "one text"),
        ] {
            let refused = Question::compile(source).unwrap_err();
            assert!(refused.contains(reason), "{source}: {refused}");
        }
        let many = vec!["1"; WRITTEN_IN_LOOPS + 1].join(", ");
        let refused = Question::compile(&format!("entity.tags.exists(t, t in [{many}])"));
        assert!(refused.unwrap_err().contains("more than 100 values"));
        assert!(Question::compile(&format!("entity.n in [{many}]")).is_ok());
        let long = format!("entity.title == '{}'", "x".repeat(LONGEST));
        assert!(Question::compile(&long).unwrap_err().contains("longer"));
        let patterns = ["entity.title.matches('a')"; PATTERNS + 1].join(" || ");
        assert!(
            Question::compile(&patterns)
                .unwrap_err()
                .contains("more than 10 times")
        );
    }
}
