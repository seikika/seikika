//! Backstage's own expression engine, YAML library and glob matcher, in an embedded interpreter.
//!
//! `engine/engine.js` is bundled from `npm/scaffold-engine`. The interpreter has no file system,
//! network, process or clock: a template can only compute. Memory, stack and time are bounded,
//! because a template's loops are the author's.

use rquickjs::{CatchResultExt, Context, Ctx, Function, Promise, Runtime};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

const SOURCE: &str = include_str!("../engine/engine.js");
const MEMORY: usize = 256 * 1024 * 1024;
const STACK: usize = 1024 * 1024;
/// One call renders one file or one step.
const TIME: Duration = Duration::from_secs(10);
/// All the calls of one run together.
const WHOLE: Duration = Duration::from_secs(60);

pub struct Engine {
    // Declared before the runtime it belongs to, so it is dropped first.
    context: Context,
    runtime: Runtime,
    deadline: Rc<Cell<Option<Instant>>>,
    spent: Cell<Duration>,
}

fn failed(e: impl std::fmt::Display) -> String {
    format!("the template engine failed: {e}")
}

impl Engine {
    /// `now` is the time that expressions see, in milliseconds since 1970.
    /// `hosts` maps each source host to its kind, such as `github.com` to `github`. `seed` decides
    /// what the `random` filter picks.
    pub fn new(hosts: &BTreeMap<String, String>, seed: u32, now: u64) -> Result<Engine, String> {
        let runtime = Runtime::new().map_err(failed)?;
        runtime.set_memory_limit(MEMORY);
        runtime.set_max_stack_size(STACK);
        let deadline = Rc::new(Cell::new(None::<Instant>));
        let limit = Rc::clone(&deadline);
        runtime.set_interrupt_handler(Some(Box::new(move || {
            limit.get().is_some_and(|at| Instant::now() > at)
        })));
        let context = Context::full(&runtime).map_err(failed)?;
        context.with(|ctx| -> Result<(), String> {
            let host_url = Function::new(ctx.clone(), host_url).map_err(failed)?;
            ctx.globals().set("__hostUrl", host_url).map_err(failed)?;
            ctx.eval::<(), _>(SOURCE).catch(&ctx).map_err(failed)
        })?;
        let engine = Engine {
            context,
            runtime,
            deadline,
            spent: Cell::new(Duration::ZERO),
        };
        engine.call::<Value>(
            "configure",
            &json!({"hosts": hosts, "seed": seed, "now": now}),
        )?;
        Ok(engine)
    }

    /// Call an entry point of the engine. `Err` carries the engine's own message.
    pub fn call<T: DeserializeOwned>(
        &self,
        name: &str,
        input: &impl Serialize,
    ) -> Result<T, String> {
        let input = serde_json::to_string(input).map_err(failed)?;
        self.call_text(name, &input)
    }

    /// The same with an input that is already JSON, which keeps the order of its keys.
    pub fn call_text<T: DeserializeOwned>(&self, name: &str, input: &str) -> Result<T, String> {
        let left = WHOLE.saturating_sub(self.spent.get());
        if left.is_zero() {
            return Err(format!(
                "the template computes for more than {} seconds in all",
                WHOLE.as_secs()
            ));
        }
        let started = Instant::now();
        self.deadline.set(Some(started + TIME.min(left)));
        let answer = self.context.with(|ctx| answer(&ctx, name, input));
        self.deadline.set(None);
        self.runtime.run_gc();
        let late = started.elapsed() >= TIME.min(left);
        let answer = answer.map_err(|e| match late {
            true => format!(
                "it computes for more than {} seconds",
                started.elapsed().as_secs()
            ),
            false => e,
        });
        self.spent.set(self.spent.get() + started.elapsed());
        let mut answer: Value = serde_json::from_str(&answer?).map_err(failed)?;
        if let Some(error) = answer["error"].as_str() {
            return Err(error.to_owned());
        }
        serde_json::from_value(answer["value"].take()).map_err(failed)
    }
}

fn answer(ctx: &Ctx<'_>, name: &str, input: &str) -> Result<String, String> {
    let entry: Function = ctx.globals().get("engine").map_err(failed)?;
    let promise: Promise = entry.call((name, input)).catch(ctx).map_err(failed)?;
    promise.finish::<String>().catch(ctx).map_err(failed)
}

/// The host and query of a URL as JSON, or `null`: the interpreter has no `URL`.
fn host_url(text: String) -> String {
    let Ok(url) = url::Url::parse(&text) else {
        return "null".into();
    };
    let host = match (url.host_str(), url.port()) {
        (Some(host), Some(port)) => format!("{host}:{port}"),
        (Some(host), None) => host.to_owned(),
        (None, _) => String::new(),
    };
    let mut query = serde_json::Map::new();
    for (key, value) in url.query_pairs() {
        // `URLSearchParams.get` answers with the first value.
        query
            .entry(key.into_owned())
            .or_insert_with(|| value.into_owned().into());
    }
    json!({"host": host, "query": query}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_bounded_expression_is_evaluated() {
        let engine = Engine::new(&BTreeMap::new(), 0, 0).unwrap();
        let out: Value = engine
            .call(
                "replace",
                &json!({"text": "hello world", "find": "world", "regex": false, "by": "there"}),
            )
            .unwrap();
        assert_eq!(out, json!("hello there"));
    }

    #[test]
    fn an_expression_that_never_finishes_is_stopped_not_left_to_hang() {
        // A template author controls the regex and the text a `replace` filter runs. A
        // catastrophic pattern backtracks effectively forever; the per-call interrupt must
        // stop it so one hostile template cannot hang the portal.
        let engine = Engine::new(&BTreeMap::new(), 0, 0).unwrap();
        let text = format!("{}!", "a".repeat(40));
        let started = Instant::now();
        let stopped: Result<Value, String> = engine.call(
            "replace",
            &json!({"text": text, "find": "(a+)+$", "regex": true, "by": "x"}),
        );
        let message = stopped.expect_err("a never-finishing expression must be refused");
        assert!(message.contains("computes for more than"), "{message}");
        // The interrupt fires near the per-call deadline rather than running unbounded.
        assert!(
            started.elapsed() < TIME * 3,
            "took {:?}, the per-call limit did not bite",
            started.elapsed()
        );
    }
}
