//! Compiles GitHub Linguist's rule files into Rust tables, so the binary never parses YAML for
//! them at run time. `LINGUIST_DIR` names the directory with `languages.yml`, `heuristics.yml`,
//! `vendor.yml` and `documentation.yml` (Linguist v9.8.1, see README.md for the download).
//!
//! Ruby regular expressions are translated to the `regex` crate's dialect: Ruby's `^` and `$`
//! always match at line boundaries (so every pattern gets `(?m)`), Ruby's `m` flag is dot-all
//! (`s` here), and `\h` is a hex digit. Every translated pattern is test-compiled here; one that
//! fails is kept and flagged, and a rule that needs it never matches, as in the Python prototype.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_norway::Value;

fn load(dir: &Path, file: &str) -> Value {
    let path = dir.join(file);
    println!("cargo:rerun-if-changed={}", path.display());
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (set LINGUIST_DIR, see README.md)", path.display()));
    serde_norway::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Sequence(xs)) => xs
            .iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect(),
        _ => vec![],
    }
}

fn translate(ruby: &str) -> String {
    let p = ruby
        .replace(r"\h", "[0-9a-fA-F]")
        .replace("(?m)", "(?s)")
        .replace("(?m:", "(?s:")
        .replace("(?-m)", "(?-s)")
        .replace("(?-m:", "(?-s:");
    format!("(?m){p}")
}

#[derive(Default)]
struct Patterns {
    list: Vec<String>,
    index: HashMap<String, usize>,
}

impl Patterns {
    fn add(&mut self, ruby: &str) -> usize {
        let t = translate(ruby);
        if let Some(&i) = self.index.get(&t) {
            return i;
        }
        self.list.push(t.clone());
        self.index.insert(t, self.list.len() - 1);
        self.list.len() - 1
    }
}

struct Cond {
    pos: Vec<Vec<usize>>,
    neg: Vec<usize>,
}

fn flatten(rule: &Value, named: &HashMap<String, Vec<String>>, pats: &mut Patterns) -> Vec<Cond> {
    if let Some(Value::Sequence(subs)) = rule.get("and") {
        return subs.iter().flat_map(|r| flatten(r, named, pats)).collect();
    }
    let mut cond = Cond {
        pos: vec![],
        neg: vec![],
    };
    if rule.get("pattern").is_some() {
        cond.pos.push(
            strings(rule.get("pattern"))
                .iter()
                .map(|p| pats.add(p))
                .collect(),
        );
    }
    if let Some(n) = rule.get("named_pattern").and_then(Value::as_str) {
        let group = named.get(n).cloned().unwrap_or_default();
        cond.pos.push(group.iter().map(|p| pats.add(p)).collect());
    }
    if rule.get("negative_pattern").is_some() {
        cond.neg = strings(rule.get("negative_pattern"))
            .iter()
            .map(|p| pats.add(p))
            .collect();
    }
    vec![cond]
}

fn table(out: &mut String, name: &str, map: &BTreeMap<String, Vec<usize>>) {
    writeln!(out, "pub static {name}: &[(&str, &[u16])] = &[").unwrap();
    for (k, v) in map {
        writeln!(out, "    ({k:?}, &{v:?}),").unwrap();
    }
    out.push_str("];\n");
}

fn main() {
    println!("cargo:rerun-if-env-changed=LINGUIST_DIR");
    let dir = PathBuf::from(
        std::env::var("LINGUIST_DIR")
            .expect("set LINGUIST_DIR to Linguist v9.8.1's lib/linguist files (see README.md)"),
    );
    let languages = load(&dir, "languages.yml");
    let heuristics = load(&dir, "heuristics.yml");
    let vendor = load(&dir, "vendor.yml");
    let documentation = load(&dir, "documentation.yml");

    let mut names = vec![];
    let mut kinds = vec![];
    let (mut ext, mut file, mut interp) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let mut alias: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (name, lang)) in languages.as_mapping().unwrap().iter().enumerate() {
        let name = name.as_str().unwrap().to_owned();
        alias.insert(name.to_lowercase(), i);
        for a in strings(lang.get("aliases")) {
            alias.insert(a.to_lowercase(), i);
        }
        for e in strings(lang.get("extensions")) {
            ext.entry(e.to_lowercase()).or_insert_with(Vec::new).push(i);
        }
        for f in strings(lang.get("filenames")) {
            file.entry(f).or_insert_with(Vec::new).push(i);
        }
        for x in strings(lang.get("interpreters")) {
            interp.entry(x).or_insert_with(Vec::new).push(i);
        }
        kinds.push(
            lang.get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        );
        names.push(name);
    }

    let named: HashMap<String, Vec<String>> = heuristics
        .get("named_patterns")
        .and_then(Value::as_mapping)
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.as_str().unwrap().to_owned(), strings(Some(v))))
                .collect()
        })
        .unwrap_or_default();
    let mut pats = Patterns::default();
    let mut out =
        String::from("// Generated by build.rs from Linguist's rule files. Do not edit.\n\n");
    writeln!(out, "pub static LANGS: &[&str] = &{names:?};").unwrap();
    writeln!(out, "pub static LANG_TYPES: &[&str] = &{kinds:?};").unwrap();
    table(&mut out, "BY_EXT", &ext);
    table(&mut out, "BY_NAME", &file);
    table(&mut out, "BY_INTERP", &interp);
    out.push_str("pub static BY_ALIAS: &[(&str, u16)] = &[\n");
    for (k, v) in &alias {
        writeln!(out, "    ({k:?}, {v}),").unwrap();
    }
    out.push_str("];\n");

    out.push_str("pub static DISAMBIGUATIONS: &[Disamb] = &[\n");
    for d in heuristics
        .get("disambiguations")
        .and_then(Value::as_sequence)
        .unwrap()
    {
        let exts = strings(d.get("extensions"));
        writeln!(out, "    Disamb {{ exts: &{exts:?}, rules: &[").unwrap();
        for rule in d.get("rules").and_then(Value::as_sequence).unwrap() {
            let langs = strings(rule.get("language"));
            out.push_str("        Rule { conds: &[");
            for c in flatten(rule, &named, &mut pats) {
                write!(out, "Cond {{ pos: &[").unwrap();
                for g in &c.pos {
                    write!(out, "&{g:?},").unwrap();
                }
                write!(out, "], neg: &{:?} }}, ", c.neg).unwrap();
            }
            writeln!(out, "], langs: &{langs:?} }},").unwrap();
        }
        out.push_str("    ] },\n");
    }
    out.push_str("];\n");

    let bad: Vec<bool> = pats
        .list
        .iter()
        .map(|p| regex::Regex::new(p).is_err())
        .collect();
    let nbad = bad.iter().filter(|b| **b).count();
    if nbad > 0 {
        println!(
            "cargo:warning={nbad} Linguist heuristic patterns do not compile in the regex crate"
        );
    }
    writeln!(out, "pub static PATTERNS: &[&str] = &{:?};", pats.list).unwrap();
    writeln!(out, "pub static BAD_PATTERNS: &[bool] = &{bad:?};").unwrap();
    // Path rules: carried for completeness; the answer does not report vendored or documentation.
    let vendor: Vec<String> = strings(Some(&vendor))
        .iter()
        .map(|p| translate(p))
        .collect();
    let docs: Vec<String> = strings(Some(&documentation))
        .iter()
        .map(|p| translate(p))
        .collect();
    writeln!(out, "pub static VENDOR: &[&str] = &{vendor:?};").unwrap();
    writeln!(out, "pub static DOCUMENTATION: &[&str] = &{docs:?};").unwrap();

    let dest = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("linguist_tables.rs");
    std::fs::write(dest, out).unwrap();
}
