//! Local measurements for Seikika's own standards. Each invocation prints one kind of
//! NDJSON record. The portal's runner handles snapshots and refresh by external ID.

mod agentsmd;
mod connectors;
mod conventions;
mod examples;
mod mise;
mod packages;
mod plugins;
mod site;
mod site_text;
mod skills;
mod specs;

use regex::Regex;
use seikika_connect::facts::{config, history};
use serde_json::{Value, json};
use std::path::PathBuf;

struct Input {
    root: PathBuf,
    options: Value,
    paths: Vec<String>,
    exclude: Vec<Regex>,
}

impl Input {
    fn new(options: Value) -> Result<Self, String> {
        if !options.is_object() {
            return Err("expected a JSON object".into());
        }
        let root = PathBuf::from(options["root"].as_str().unwrap_or("."));
        let exclude = config::globs(&options, "exclude", root.canonicalize().ok().as_deref())?;
        let paths = seikika_connect::files::walk(&root);
        Ok(Self {
            root,
            options,
            paths,
            exclude,
        })
    }

    fn selected(&self, key: &str) -> Result<impl Iterator<Item = &str>, String> {
        let include = config::globs(&self.options, key, self.root.canonicalize().ok().as_deref())?;
        Ok(self.paths.iter().map(String::as_str).filter(move |path| {
            config::matches(&include, path) && !config::matches(&self.exclude, path)
        }))
    }
}

fn emit(kind: &str, id: &str, data: &Value) {
    println!(
        "{}",
        json!({"type":"record","kind": kind, "externalId": format!("{kind}:{id}"), "data": data})
    );
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: seikika-maintainer-facts KIND JSON_OPTIONS";
    let kind = args.next().ok_or(usage)?;
    let options = args.next().ok_or(usage)?;
    if args.next().is_some() {
        return Err(usage.into());
    }
    let input = Input::new(serde_json::from_str(&options).map_err(|e| format!("options: {e}"))?)?;
    history::set_enabled(input.options["lastChange"].as_bool().unwrap_or(true));
    match kind.as_str() {
        "skill" => skills::measure(&input),
        "connector" => connectors::measure(&input),
        "agent-doc" => agentsmd::measure(&input),
        "plugin" => plugins::measure(&input),
        "standard-package" => packages::measure(&input),
        "json-schema" => specs::measure(&input),
        "example" => examples::measure(&input),
        "site-page" => site::measure(&input),
        "doc-conventions" => conventions::measure(&input),
        _ => Err(format!("unknown maintainer record kind {kind}")),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("seikika-maintainer-facts: {error}");
        std::process::exit(2);
    }
}
