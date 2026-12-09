//! Linguist-order classification over the tables `build.rs` compiles in: override
//! (`.gitattributes`) > modeline > filename > shebang > extension > heuristics, then stop.
//! A port of `../linguist.py`'s `Linguist.classify`.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

pub struct Cond {
    pub pos: &'static [&'static [u16]],
    pub neg: &'static [u16],
}
pub struct Rule {
    pub conds: &'static [Cond],
    pub langs: &'static [&'static str],
}
pub struct Disamb {
    pub exts: &'static [&'static str],
    pub rules: &'static [Rule],
}

// LANG_TYPES, VENDOR and DOCUMENTATION are compiled in but unused: no answer field needs them.
#[allow(dead_code)]
mod tables {
    use super::{Cond, Disamb, Rule};
    include!(concat!(env!("OUT_DIR"), "/linguist_tables.rs"));
}
use tables::LANGS;

fn lookup(table: &'static [(&'static str, &'static [u16])], key: &str) -> Vec<String> {
    table
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .map(|i| {
            table[i]
                .1
                .iter()
                .map(|&l| LANGS[l as usize].to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn alias(key: &str) -> Option<&'static str> {
    let t = tables::BY_ALIAS;
    t.binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| LANGS[t[i].1 as usize])
}

/// Heuristic patterns, compiled on first use only.
fn pattern(i: u16) -> Option<&'static Regex> {
    static CACHE: OnceLock<Vec<OnceLock<Option<Regex>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| tables::PATTERNS.iter().map(|_| OnceLock::new()).collect());
    let i = i as usize;
    if tables::BAD_PATTERNS[i] {
        return None;
    }
    cache[i]
        .get_or_init(|| Regex::new(tables::PATTERNS[i]).ok())
        .as_ref()
}

fn modeline_res() -> &'static [Regex; 2] {
    static RES: OnceLock<[Regex; 2]> = OnceLock::new();
    RES.get_or_init(|| {
        [
            Regex::new(r"(?i)-\*-(?:\s*(?:mode:\s*)?)([\w+#.-]+)(?:\s*;.*?)?\s*-\*-").unwrap(),
            Regex::new(
                r"(?i)(?:vim?|ex)(?:[<=>]?\d+)?:.*?\b(?:ft|filetype|syntax)\s*=\s*([\w+#.-]+)",
            )
            .unwrap(),
        ]
    })
}

#[derive(Debug, Default)]
pub struct Classified {
    pub language: Option<String>,
    pub strategy: Option<&'static str>,
    pub candidates: Vec<String>,
    pub generated: bool,
}

/// Languages a portal adds (profiles.yaml `registry`): extension -> language, checked first.
#[derive(Default)]
pub struct Registry {
    pub by_ext: HashMap<String, String>,
}

impl Registry {
    fn by_ext(&self, e: &str) -> Option<Vec<String>> {
        self.by_ext.get(e).map(|l| vec![l.clone()])
    }
}

/// Linguist's `FileBlob#extensions`: `a.d.ts` gives `.d.ts` then `.ts`.
fn extensions(name: &str) -> Vec<String> {
    let lower = name.to_lowercase();
    let segs: Vec<&str> = lower.split('.').skip(1).collect();
    (0..segs.len())
        .map(|i| format!(".{}", segs[i..].join(".")))
        .collect()
}

pub fn by_extension(reg: &Registry, name: &str) -> Vec<String> {
    for e in extensions(name) {
        if let Some(l) = reg.by_ext(&e) {
            return l;
        }
        let got = lookup(tables::BY_EXT, &e);
        if !got.is_empty() {
            return got;
        }
    }
    vec![]
}

pub fn by_name(name: &str) -> Vec<String> {
    lookup(tables::BY_NAME, name)
}

fn shebang(data: &str) -> Vec<String> {
    let Some(rest) = data.strip_prefix("#!") else {
        return vec![];
    };
    let first = rest.split('\n').next().unwrap_or("");
    let words: Vec<&str> = first.split_whitespace().collect();
    let Some(w0) = words.first() else {
        return vec![];
    };
    let mut script = w0.rsplit('/').next().unwrap_or("").to_owned();
    if script == "env" {
        let Some(w) = words[1..]
            .iter()
            .find(|w| !w.starts_with('-') && !w.contains('='))
        else {
            return vec![];
        };
        script = w.rsplit('/').next().unwrap_or("").to_owned();
    }
    // Python: re.sub(r"(\.\d+)$", "", script)
    if let Some(dot) = script.rfind('.') {
        let tail = &script[dot + 1..];
        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
            script.truncate(dot);
        }
    }
    lookup(tables::BY_INTERP, &script)
}

fn modeline(data: &str) -> Vec<String> {
    let lines: Vec<&str> = data.split('\n').collect();
    let n = lines.len();
    let mut window: Vec<&str> = lines[..n.min(5)].to_vec();
    window.extend_from_slice(&lines[n.saturating_sub(5)..]);
    let window = window.join("\n");
    for rx in modeline_res() {
        if let Some(m) = rx.captures(&window)
            && let Some(l) = alias(&m[1].to_lowercase())
        {
            return vec![l.to_owned()];
        }
    }
    vec![]
}

fn cond_matches(c: &Cond, data: &str) -> bool {
    let hit = |ids: &[u16]| {
        ids.iter()
            .any(|&i| pattern(i).is_some_and(|rx| rx.is_match(data)))
    };
    let bad = |ids: &[u16]| ids.iter().any(|&i| tables::BAD_PATTERNS[i as usize]);
    if c.pos.iter().any(|g| bad(g)) || bad(c.neg) {
        return false;
    }
    c.pos.iter().all(|g| hit(g)) && !hit(c.neg)
}

fn heuristic(name: &str, data: &str, candidates: &[String]) -> Vec<String> {
    let exts = extensions(name);
    for d in tables::DISAMBIGUATIONS {
        if !d.exts.iter().any(|e| exts.iter().any(|x| x == e)) {
            continue;
        }
        for rule in d.rules {
            if rule.conds.iter().all(|c| cond_matches(c, data)) {
                let langs = rule.langs.iter().map(|s| (*s).to_owned());
                return if candidates.is_empty() {
                    langs.collect()
                } else {
                    langs.filter(|l| candidates.contains(l)).collect()
                };
            }
        }
        return vec![];
    }
    vec![]
}

fn flag(v: Option<&String>) -> bool {
    !matches!(
        v.map(String::as_str),
        None | Some("unspecified" | "unset" | "false")
    )
}

/// Classify a file whose bytes are `raw`, given its `git check-attr` linguist attributes.
pub fn classify(
    reg: &Registry,
    name: &str,
    raw: &[u8],
    attrs: &HashMap<String, String>,
) -> Classified {
    let mut r = Classified {
        generated: flag(attrs.get("linguist-generated")),
        ..Default::default()
    };
    let over = attrs
        .get("linguist-language")
        .map(String::as_str)
        .unwrap_or("unspecified");
    if !matches!(over, "unspecified" | "set" | "unset") {
        r.language = alias(&over.to_lowercase()).map(str::to_owned);
        r.strategy = Some("override");
        return r;
    }
    if raw[..raw.len().min(8000)].contains(&0) {
        return r;
    }
    let data = String::from_utf8_lossy(raw);
    let mut candidates: Vec<String> = vec![];
    for strategy in ["modeline", "filename", "shebang", "extension", "heuristics"] {
        let mut got = match strategy {
            "modeline" => modeline(&data),
            "filename" => by_name(name),
            "shebang" => shebang(&data),
            "extension" => by_extension(reg, name),
            _ => heuristic(name, &data, &candidates),
        };
        if !candidates.is_empty() && strategy != "heuristics" {
            got.retain(|l| candidates.contains(l));
        }
        if got.len() == 1 {
            r.language = got.pop();
            r.strategy = Some(strategy);
            return r;
        }
        if got.len() > 1 {
            candidates = got;
        }
    }
    if candidates.len() > 1 {
        candidates.sort();
        r.strategy = Some("ambiguous");
        r.candidates = candidates;
    }
    r
}
