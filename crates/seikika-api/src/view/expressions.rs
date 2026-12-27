//! Display expressions in page specs (entity-pages.md §4): `${…}` in a block's text, `when:` on a
//! block, and the `table` block's rows and columns. The core evaluates them once per entity, so the
//! report, REST and MCP show the same values, and no reader runs CEL.

use seikika_expr::{Env, Expr, ExprValue, Scope};
use seikika_model::page::{dynamic_blocks, expressions, split};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

/// The most rows a table shows; the rest are counted.
const ROWS: usize = 50;

/// What a page's expressions may read about one entity.
pub struct Subject<'a> {
    /// `{id, …fields}`: the entity as a scorecard check sees it.
    pub entity: Value,
    /// The entity's view facts: `owner`, `location`, `next`.
    pub view: Value,
    /// Each scorecard's level for the entity, for `standing(name)`.
    pub standings: BTreeMap<String, String>,
    /// The repository and branch `source(path)` links into.
    pub repository: Option<(&'a str, &'a str)>,
    /// The entity's own directory (its `path` field), which a relative path is read against.
    pub base: Option<String>,
}

/// A value as a reader sees it in text: numbers grouped, lists joined, nothing as a dash.
pub fn text(v: &Value) -> String {
    match v {
        Value::Null => "—".to_owned(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| decimal(n.as_f64().unwrap_or_default()), group),
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_owned(),
        Value::Array(a) => a.iter().map(text).collect::<Vec<_>>().join(", "),
        Value::Object(_) => v.to_string(),
    }
}

fn group(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn decimal(x: f64) -> String {
    if x.is_finite() && (x.fract() == 0.0 || x.abs() >= 100.0) && x.abs() < 9e15 {
        return group(x.round() as i64);
    }
    format!("{x:.1}")
}

/// The link for a path in the entity's repository: `file:line` becomes `#Lline`, and a relative
/// path is read against the entity's own directory.
pub fn source_link(
    repository: Option<(&str, &str)>,
    base: Option<&str>,
    at: &str,
) -> Option<String> {
    let (repo, branch) = repository?;
    let (path, line) = match at.rsplit_once(':') {
        Some((p, l)) if !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit()) => (p, Some(l)),
        _ => (at, None),
    };
    let path = path.trim_start_matches("./");
    let full = match base
        .map(|b| b.trim_end_matches('/'))
        .filter(|b| !b.is_empty())
    {
        Some(b) if !path.starts_with('/') => format!("{b}/{path}"),
        _ => path.trim_start_matches('/').to_owned(),
    };
    let mut url = format!("{}/blob/{branch}/{full}", repo.trim_end_matches('/'));
    if let Some(l) = line {
        url.push_str(&format!("#L{l}"));
    }
    Some(url)
}

/// The display functions: `num(x)`, `source(path)` and `standing(scorecard)`.
fn env(subject: &Subject<'_>) -> Result<Env, String> {
    let mut env = Env::default();
    env.function1_any("num", |v| Ok(json!(text(v))))?;
    let repo = subject
        .repository
        .map(|(r, b)| (r.to_owned(), b.to_owned()));
    let base = subject.base.clone();
    env.function1("source", move |at| {
        let repo = repo.as_ref().map(|(r, b)| (r.as_str(), b.as_str()));
        Ok(json!(source_link(repo, base.as_deref(), at)))
    })?;
    let standings = subject.standings.clone();
    env.function1("standing", move |card| Ok(json!(standings.get(card))))?;
    Ok(env)
}

/// A page's dynamic blocks with every expression compiled once, to evaluate for many entities.
pub struct Program {
    blocks: Vec<(String, String, Value)>,
    compiled: HashMap<String, Result<Expr, String>>,
}

impl Program {
    /// Compile the page's expressions; `None` when no block holds one.
    pub fn new(page: &Value) -> Option<Program> {
        let blocks = dynamic_blocks(page);
        if blocks.is_empty() {
            return None;
        }
        let mut compiled = HashMap::new();
        for (_, name, params) in &blocks {
            for (_, source) in expressions(name, params) {
                let expr = Expr::compile(&source).map_err(|e| format!("{source}: {e}"));
                compiled.entry(source).or_insert(expr);
            }
        }
        Some(Program { blocks, compiled })
    }

    /// Evaluate every dynamic block for one entity, keyed `section/index`: `{"params": …}` with
    /// the values filled in, `{"hidden": true}` when `when` is false, or `{"error": …}`.
    pub fn evaluate(&self, subject: &Subject<'_>) -> Map<String, Value> {
        let env = match env(subject) {
            Ok(env) => env,
            Err(e) => {
                return self
                    .blocks
                    .iter()
                    .map(|(key, ..)| (key.clone(), json!({"error": e})))
                    .collect();
            }
        };
        let entity = ExprValue::from_json(&subject.entity);
        let view = ExprValue::from_json(&subject.view);
        let run = Run {
            compiled: &self.compiled,
        };
        // Binding converts the whole entity, so it happens once here and not once per expression.
        env.with_vars(&[("entity", &entity), ("view", &view)], |scope| {
            self.blocks
                .iter()
                .map(|(key, name, params)| {
                    let out = run
                        .block(scope, name, params)
                        .unwrap_or_else(|e| json!({"error": e}));
                    (key.clone(), out)
                })
                .collect()
        })
    }
}

/// The page's compiled expressions, evaluated in a scope that holds one entity and, inside a
/// table, one row.
struct Run<'a> {
    compiled: &'a HashMap<String, Result<Expr, String>>,
}

impl Run<'_> {
    fn eval(&self, scope: &Scope<'_>, source: &str) -> Result<Value, String> {
        let expr = match self.compiled.get(source) {
            Some(Ok(e)) => e,
            Some(Err(e)) => return Err(e.clone()),
            None => return Err(format!("{source}: not compiled")),
        };
        expr.json_in(scope).map_err(|e| format!("{source}: {e}"))
    }

    fn block(&self, scope: &Scope<'_>, name: &str, params: &Value) -> Result<Value, String> {
        // `seikika validate` rejects a literal `when`; one that gets here still means what it says.
        if params["when"] == false {
            return Ok(json!({"hidden": true}));
        }
        if let Some(w) = params["when"].as_str() {
            match self.eval(scope, w)? {
                Value::Bool(false) | Value::Null => return Ok(json!({"hidden": true})),
                Value::Bool(true) => {}
                other => return Err(format!("when: {w} is {other}, not true or false")),
            }
        }
        let mut params = params.clone();
        if let Some(p) = params.as_object_mut() {
            p.remove("when");
        }
        if name == "table" {
            return Ok(json!({"params": self.table(scope, &params)?}));
        }
        self.fill(scope, &mut params)?;
        Ok(json!({"params": params}))
    }

    /// Replace each `${…}` in the parameters' text with its value.
    fn fill(&self, scope: &Scope<'_>, v: &mut Value) -> Result<(), String> {
        match v {
            Value::String(s) if s.contains("${") => {
                let mut out = String::new();
                for part in split(s) {
                    match part {
                        Ok(lit) => out.push_str(lit),
                        Err(e) => out.push_str(&text(&self.eval(scope, e)?)),
                    }
                }
                *v = Value::String(out);
            }
            Value::Array(a) => a.iter_mut().try_for_each(|x| self.fill(scope, x))?,
            Value::Object(o) => o.values_mut().try_for_each(|x| self.fill(scope, x))?,
            _ => {}
        }
        Ok(())
    }

    /// One row's cells, or `None` when the filter drops it, with its sort key.
    fn row(
        &self,
        scope: &Scope<'_>,
        params: &Value,
        columns: &[&Value],
    ) -> Result<Option<(Value, Vec<Value>)>, String> {
        if let Some(f) = params["filter"].as_str()
            && self.eval(scope, f)? != Value::Bool(true)
        {
            return Ok(None);
        }
        let key = match params["sort"].as_str() {
            Some(s) => self.eval(scope, s)?,
            None => Value::Null,
        };
        let mut cells = Vec::new();
        for c in columns {
            let value = match c["value"].as_str() {
                Some(e) => self.eval(scope, e)?,
                None => Value::Null,
            };
            let mut cell = json!({"text": text(&value)});
            if let Some(e) = c["link"].as_str()
                && let Some(link) = self.eval(scope, e)?.as_str().filter(|u| web(u))
            {
                cell["link"] = json!(link);
            }
            cells.push(cell);
        }
        Ok(Some((key, cells)))
    }

    /// A table's rows, filtered, sorted and cut to [`ROWS`], each cell as text and an optional link.
    fn table(&self, scope: &Scope<'_>, params: &Value) -> Result<Value, String> {
        let source = params["rows"].as_str().ok_or("table: `rows` is required")?;
        let rows = match self.eval(scope, source)? {
            Value::Array(rows) => rows,
            Value::Null => Vec::new(),
            other => return Err(format!("rows: {source} is {other}, not a list")),
        };
        let columns: Vec<&Value> = params["columns"].as_array().into_iter().flatten().collect();
        if columns.is_empty() {
            return Err("table: `columns` is required".to_owned());
        }
        let mut kept = Vec::new();
        for row in &rows {
            let row = ExprValue::from_json(row);
            let cells =
                scope.with_vars(&[("row", &row)], |scope| self.row(scope, params, &columns))?;
            if let Some(r) = cells {
                kept.push(r);
            }
        }
        if params["sort"].is_string() {
            kept.sort_by(|a, b| order(&a.0, &b.0));
            if params["desc"] == true {
                kept.reverse();
            }
        }
        let total = kept.len();
        let limit = params["limit"]
            .as_u64()
            .map_or(ROWS, |l| usize::try_from(l).unwrap_or(ROWS).min(ROWS));
        let labels: Vec<Value> = columns.iter().map(|c| c["label"].clone()).collect();
        let rows: Vec<Value> = kept
            .into_iter()
            .take(limit)
            .map(|(_, cells)| Value::Array(cells))
            .collect();
        let mut out = json!({"columns": labels, "rows": rows, "total": total});
        for key in ["caption", "empty"] {
            if let Some(t) = params[key].as_str() {
                out[key] = json!(t);
            }
        }
        Ok(out)
    }
}

fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// A total order for sort keys, as `sort_by` needs: numbers, then text, then nothing; numbers by
/// value and everything else by its text.
fn order(a: &Value, b: &Value) -> std::cmp::Ordering {
    let rank = |v: &Value| match v {
        Value::Number(_) => 0,
        Value::Null => 2,
        _ => 1,
    };
    rank(a)
        .cmp(&rank(b))
        .then_with(|| match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => text(a).cmp(&text(b)),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_sort_keys_order_without_panicking() {
        let mut keys: Vec<Value> = (0..200)
            .map(|i| match i % 3 {
                0 => json!(i),
                1 => json!(format!("{i}x")),
                _ => Value::Null,
            })
            .collect();
        keys.sort_by(order);
        assert!(keys[0].is_number() && keys[199].is_null());
        assert_eq!(keys.iter().filter(|k| k.is_string()).count(), 67);
    }

    fn subject() -> Subject<'static> {
        Subject {
            entity: json!({"id": "crate:a", "path": "crates/a", "functions": [
                {"name": "big", "at": "src/lib.rs:10", "complexity": 40, "lines": 120},
                {"name": "small", "at": "src/lib.rs:2", "complexity": 2, "lines": 5},
                {"name": "mid", "at": "src/x.rs:7", "complexity": 18, "lines": 30},
            ]}),
            view: json!({"owner": {"owner": "group:a"}}),
            standings: BTreeMap::from([("rust".to_owned(), "silver".to_owned())]),
            repository: Some(("https://github.com/o/r", "main")),
            base: Some("crates/a".into()),
        }
    }

    fn page(blocks: Value) -> Value {
        json!({"sections": [{"id": "s", "blocks": blocks}]})
    }

    #[test]
    fn a_table_filters_sorts_and_links_rows() {
        let p = page(json!([{"table": {
            "rows": "entity.functions", "filter": "row.complexity > 15", "sort": "row.complexity", "desc": true,
            "columns": [{"label": "Function", "value": "row.name", "link": "source(row.at)"}, {"label": "Lines", "value": "num(row.lines)"}],
        }}]));
        let out = Program::new(&p).unwrap().evaluate(&subject());
        let t = &out["s/0"]["params"];
        assert_eq!(t["columns"], json!(["Function", "Lines"]));
        assert_eq!(t["total"], 2);
        assert_eq!(
            t["rows"][0][0],
            json!({"text": "big", "link": "https://github.com/o/r/blob/main/crates/a/src/lib.rs#L10"})
        );
        assert_eq!(t["rows"][0][1], json!({"text": "120"}));
        assert_eq!(t["rows"][1][0]["text"], "mid");
    }

    #[test]
    fn text_is_interpolated_and_when_hides_a_block() {
        let p = page(json!([
            {"note": {"text": "${entity.functions.size()} functions; rust is ${standing('rust')}; ${num(12345)}"}},
            {"note": {"text": "never", "when": "entity.functions.size() > 10"}},
            {"note": {"text": "${entity.nothing}"}},
            {"about": {}},
        ]));
        let out = Program::new(&p).unwrap().evaluate(&subject());
        assert_eq!(
            out["s/0"]["params"]["text"],
            "3 functions; rust is silver; 12,345"
        );
        assert_eq!(out["s/1"], json!({"hidden": true}));
        assert!(out["s/2"]["error"].as_str().is_some(), "{:?}", out["s/2"]);
        assert!(!out.contains_key("s/3"), "a static block is not evaluated");
    }

    /// A page of many expressions costs about what one does: the entity is converted once. When it
    /// was converted for each expression, a catalog of 9,000 entities took over a minute to show.
    #[test]
    fn a_large_entity_is_bound_once_for_all_expressions() {
        let mut large = subject();
        large.entity["functions"] = (0..5_000)
            .map(|i| json!({"name": format!("f{i}"), "lines": i}))
            .collect();
        let fastest = |blocks: usize| {
            let notes: Vec<Value> = (0..blocks)
                .map(|i| json!({"note": {"text": format!("{i} ${{entity.id}}")}}))
                .collect();
            let program = Program::new(&page(json!(notes))).unwrap();
            (0..3)
                .map(|_| {
                    let start = std::time::Instant::now();
                    assert_eq!(program.evaluate(&large).len(), blocks);
                    start.elapsed()
                })
                .min()
                .unwrap()
        };
        let (one, many) = (fastest(1), fastest(100));
        assert!(many < one * 20, "1 block: {one:?}, 100 blocks: {many:?}");
    }

    #[test]
    fn a_page_without_expressions_has_no_program() {
        assert!(Program::new(&page(json!([{"about": {}}, {"facts": {}}]))).is_none());
    }

    #[test]
    fn numbers_and_links_read_well() {
        assert_eq!(text(&json!(1234567)), "1,234,567");
        assert_eq!(text(&json!(-1000)), "-1,000");
        assert_eq!(text(&json!(12.345)), "12.3");
        assert_eq!(text(&json!(250.6)), "251");
        assert_eq!(text(&json!(null)), "—");
        assert_eq!(
            source_link(Some(("https://g/o/r/", "dev")), None, "/README.md"),
            Some("https://g/o/r/blob/dev/README.md".to_owned())
        );
        assert_eq!(source_link(None, None, "a.rs"), None);
    }
}
