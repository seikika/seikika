//! `resolve-spike CHECKOUT PROFILES PATH [--json] [--units full|ancestors]`
//!
//! Experiment E5: E4's policy-only preflight in Rust, with Linguist's rules compiled in. A port
//! of `../resolve.py` for the keys the S4S profile uses; the answer has the same JSON shape for
//! that profile. E6's profile keys (`everyFile`, `prefer`, `exclude[].except`,
//! `review.checklists`, registry filenames and interpreters) are not ported, and a checkout
//! with no `.seikika/results.json` is an error. With
//! `RESOLVE_SPIKE_TIMINGS=1` it prints the time of each phase, in ms, as JSON on stderr.

mod linguist;
mod units;

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use regex::Regex;
use serde_json::{Map, Value as J, json};
use serde_norway::Value as Y;

use linguist::Registry;
use units::{Strategy, Unit};

const ATTRS: [&str; 5] = [
    "linguist-language",
    "linguist-generated",
    "linguist-vendored",
    "linguist-documentation",
    "linguist-detectable",
];

fn y<'a>(v: &'a Y, key: &str) -> Option<&'a Y> {
    v.get(key).filter(|x| !x.is_null())
}

fn ystr(v: &Y, key: &str) -> Option<String> {
    y(v, key).and_then(Y::as_str).map(str::to_owned)
}

fn ylist<'a>(v: &'a Y, key: &str) -> &'a [Y] {
    y(v, key)
        .and_then(Y::as_sequence)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn ystrings(v: &Y, key: &str) -> Vec<String> {
    ylist(v, key)
        .iter()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

/// `e3_profiles.glob_re`: `**/` is any directories, `**` anything, `*` one segment's characters.
fn glob_re(glob: &str) -> Regex {
    let mut out = String::from("^");
    let mut rest = glob;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("**/") {
            out.push_str("(?:.*/)?");
            rest = r;
        } else if let Some(r) = rest.strip_prefix("**") {
            out.push_str(".*");
            rest = r;
        } else if let Some(r) = rest.strip_prefix('*') {
            out.push_str("[^/]*");
            rest = r;
        } else {
            let c = rest.chars().next().unwrap();
            out.push_str(&regex::escape(&c.to_string()));
            rest = &rest[c.len_utf8()..];
        }
    }
    out.push('$');
    Regex::new(&format!("(?s){out}")).unwrap()
}

fn any_match(path: &str, globs: &[String]) -> bool {
    globs.iter().any(|g| glob_re(g).is_match(path))
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("git");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

struct Context<'a> {
    root: &'a Path,
    prof: Y,
    registry: Registry,
    units: Vec<Unit>,
    results: Map<String, J>,
    baseline_date: String,
}

fn ms(t: Instant) -> f64 {
    (t.elapsed().as_secs_f64() * 1e6).round() / 1e3
}

impl<'a> Context<'a> {
    fn load(
        root: &'a Path,
        profiles: &Path,
        path: &str,
        strategy: Strategy,
        t: &mut Vec<(&str, f64)>,
    ) -> Self {
        let s = Instant::now();
        let prof: Y = serde_norway::from_str(&std::fs::read_to_string(profiles).expect("profiles"))
            .expect("profiles.yaml");
        let mut registry = Registry::default();
        if let Some(reg) = y(&prof, "registry").and_then(Y::as_mapping) {
            for (name, lang) in reg {
                for e in ystrings(lang, "extensions") {
                    registry.by_ext.insert(e, name.as_str().unwrap().to_owned());
                }
            }
        }
        t.push(("registry", ms(s)));

        let s = Instant::now();
        let att = y(&prof, "attach").expect("attach");
        let extra: Vec<(String, String)> = y(att, "extra")
            .and_then(Y::as_mapping)
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.as_str().unwrap().into(), v.as_str().unwrap().into()))
                    .collect()
            })
            .unwrap_or_default();
        let exclude = ystrings(att, "exclude");
        let units = units::discover(root, path, &extra, strategy)
            .into_iter()
            .filter(|u| !any_match(&u.manifest, &exclude))
            .collect();
        t.push(("units", ms(s)));

        let s = Instant::now();
        let raw = std::fs::read(root.join(".seikika/results.json")).expect("baseline");
        let mut doc: Map<String, J> = serde_json::from_slice(&raw).expect("results.json");
        let results = match doc.remove("results") {
            Some(J::Object(m)) => m,
            _ => Map::new(),
        };
        let baseline_date = git(
            root,
            &["log", "-1", "--format=%cI", "--", ".seikika/results.json"],
        )
        .trim()
        .to_owned();
        t.push(("baseline", ms(s)));
        Context {
            root,
            prof,
            registry,
            units,
            results,
            baseline_date,
        }
    }

    fn attrs(&self, path: &str) -> HashMap<String, String> {
        let mut args = vec!["check-attr"];
        args.extend(ATTRS);
        args.extend(["--", path]);
        git(self.root, &args)
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split(": ").collect();
                (f.len() >= 3).then(|| (f[1].to_owned(), f[2].to_owned()))
            })
            .collect()
    }

    fn standing(&self, subject: &str) -> Vec<(String, Map<String, J>)> {
        let mut found = vec![];
        for (card, entities) in &self.results {
            if let Some(e) = entities.get(subject) {
                let mut s = Map::new();
                s.insert("level".into(), e.get("level").cloned().unwrap_or(J::Null));
                s.insert(
                    "failing".into(),
                    e.get("failing").cloned().unwrap_or(json!({})),
                );
                s.insert(
                    "unknown".into(),
                    e.get("unknown").cloned().unwrap_or(json!([])),
                );
                found.push((card.clone(), s));
            }
        }
        found
    }
}

fn classify(ctx: &Context, path: &str) -> linguist::Classified {
    let full = ctx.root.join(path);
    let name = path.rsplit('/').next().unwrap_or(path);
    if full.is_file() {
        let raw = std::fs::read(&full).unwrap_or_default();
        return linguist::classify(&ctx.registry, name, &raw, &ctx.attrs(path));
    }
    // A prospective path: no content, so only filename and extension can decide.
    let mut got = linguist::by_name(name);
    if got.is_empty() {
        got = linguist::by_extension(&ctx.registry, name);
    }
    let mut r = linguist::Classified {
        strategy: Some("prospective"),
        ..Default::default()
    };
    if got.len() == 1 {
        r.language = got.pop();
    } else if got.len() > 1 {
        got.sort();
        r.candidates = got;
    }
    r
}

/// Python's `str.format(**unit.__dict__)` for the fields a template can name.
fn fill(template: &str, u: &Unit) -> String {
    template
        .replace("{ecosystem}", &u.ecosystem)
        .replace("{path}", &u.path)
        .replace("{manifest}", &u.manifest)
        .replace("{name}", u.name.as_deref().unwrap_or("None"))
        .replace("{root}", if u.root { "True" } else { "False" })
}

fn entry(pairs: Vec<(&str, J)>) -> J {
    J::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn resolve(ctx: &Context, path: &str) -> J {
    let r = classify(ctx, path);
    let empty = Y::Null;
    let profile = y(&ctx.prof, "languages")
        .and_then(|l| l.get(r.language.as_deref().unwrap_or("")))
        .unwrap_or(&empty);
    let (dialect_name, dialect) = y(profile, "dialects")
        .and_then(Y::as_mapping)
        .and_then(|m| {
            m.iter()
                .find(|(_, d)| any_match(path, &ystrings(d, "files")))
                .map(|(n, d)| (n.as_str().map(str::to_owned), d))
        })
        .unwrap_or((None, &empty));
    let excluded = ylist(&ctx.prof, "exclude")
        .iter()
        .find(|e| any_match(path, &ystrings(e, "files")))
        .and_then(|e| ystr(e, "reason"));
    let checks: Vec<J> = ylist(profile, "tools")
        .iter()
        .chain(ylist(dialect, "tools"))
        .map(|t| {
            let mode = ystr(t, "mode").unwrap_or_default();
            let data = if mode == "file" { "lab" } else { "field" };
            entry(vec![
                ("tool", json!(ystr(t, "tool"))),
                ("role", json!(ystr(t, "role"))),
                ("mode", json!(mode)),
                ("data", json!(data)),
            ])
        })
        .collect();
    let mut std: Vec<(String, Vec<String>)> = vec![];
    for src in [profile, dialect] {
        if let Some(m) = y(src, "standards").and_then(Y::as_mapping) {
            for (k, v) in m {
                let k = k.as_str().unwrap().to_owned();
                let vals: Vec<String> = v
                    .as_sequence()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect();
                match std.iter_mut().find(|(kk, _)| *kk == k) {
                    Some((_, list)) => list.extend(vals),
                    None => std.push((k, vals)),
                }
            }
        }
    }
    let std_of = |k: &str| {
        std.iter()
            .find(|(kk, _)| kk == k)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };

    let att = y(&ctx.prof, "attach").unwrap();
    let templates = y(att, "units");
    let (mut out_units, mut standards) = (vec![], vec![]);
    let mut innermost = true;
    for u in units::owners(path, &ctx.units) {
        let subject = templates
            .and_then(|t| ystr(t, &u.ecosystem))
            .map(|t| fill(&t, &u));
        out_units.push(entry(vec![
            ("ecosystem", json!(u.ecosystem)),
            ("path", json!(u.path)),
            ("subject", json!(subject)),
        ]));
        let Some(subject) = subject.filter(|s| !s.is_empty() && !u.root) else {
            continue;
        };
        let standing = ctx.standing(&subject);
        for (card, s) in &standing {
            let mut e = Map::new();
            e.insert("via".into(), json!(format!("unit {}", u.path)));
            e.insert("subject".into(), json!(subject));
            e.insert("scorecard".into(), json!(card));
            e.extend(s.clone());
            standards.push(J::Object(e));
        }
        if innermost && u.ecosystem != "repository" {
            // The profile's unit standards for this language, even where the baseline has no row.
            for card in std_of("viaUnit") {
                if !standing.iter().any(|(c, _)| *c == card) {
                    standards.push(entry(vec![
                        ("via", json!(format!("unit {}", u.path))),
                        ("subject", json!(subject)),
                        ("scorecard", json!(card)),
                        ("level", J::Null),
                    ]));
                }
            }
            innermost = false;
        }
    }
    if let Some(lang) = &r.language {
        let slug: String = lang
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        if let Some(t) = ystr(att, "language") {
            let subject = t.replace("{slug}", &slug);
            for (card, s) in ctx.standing(&subject) {
                let mut e = Map::new();
                e.insert("via".into(), json!(format!("language {lang}")));
                e.insert("subject".into(), json!(subject));
                e.insert("scorecard".into(), json!(card));
                e.extend(s);
                standards.push(J::Object(e));
            }
        }
    }
    for card in std_of("viaLanguage") {
        if !standards.iter().any(|s| s["scorecard"] == json!(card)) {
            let via = match &dialect_name {
                Some(d) => format!("dialect {d}"),
                None => "language".to_owned(),
            };
            standards.push(entry(vec![("via", json!(via)), ("scorecard", json!(card))]));
        }
    }
    let skill = [dialect, profile]
        .into_iter()
        .find_map(|v| y(v, "skill"))
        .and_then(|s| ystr(s, "name"));
    let review = y(profile, "review").and_then(|s| ystr(s, "checklist"));
    entry(vec![
        ("path", json!(path)),
        ("language", json!(r.language)),
        ("ambiguous", json!(r.candidates)),
        ("dialect", json!(dialect_name)),
        ("excluded", json!(excluded)),
        ("generated", json!(r.generated)),
        ("units", J::Array(out_units)),
        ("checks", J::Array(checks)),
        ("standards", J::Array(standards)),
        ("skill", json!(skill)),
        ("review", json!(review)),
        (
            "baseline",
            json!({"file": ".seikika/results.json", "committed": ctx.baseline_date}),
        ),
    ])
}

fn main() {
    let start = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut pos = vec![];
    let mut strategy = Strategy::Full;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => {}
            "--units" => {
                strategy = match it.next().map(String::as_str) {
                    Some("ancestors") => Strategy::Ancestors,
                    Some("full") => Strategy::Full,
                    other => {
                        eprintln!("--units takes full or ancestors, not {other:?}");
                        std::process::exit(2);
                    }
                }
            }
            _ => pos.push(a.clone()),
        }
    }
    let [checkout, profiles, path] = &pos[..] else {
        eprintln!("usage: resolve-spike CHECKOUT PROFILES PATH [--json] [--units full|ancestors]");
        std::process::exit(2);
    };
    let mut t = vec![];
    let ctx = Context::load(
        Path::new(checkout),
        Path::new(profiles),
        path,
        strategy,
        &mut t,
    );
    let s = Instant::now();
    let answer = resolve(&ctx, path);
    t.push(("resolve", ms(s)));
    println!("{}", serde_json::to_string_pretty(&answer).unwrap());
    if std::env::var_os("RESOLVE_SPIKE_TIMINGS").is_some() {
        t.push(("total", ms(start)));
        let m: Map<String, J> = t
            .into_iter()
            .map(|(k, v)| (k.to_owned(), json!(v)))
            .collect();
        eprintln!("{}", J::Object(m));
    }
}
