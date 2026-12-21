//! Local discovery is static unless the caller explicitly requests measurement.
mod scan;
#[cfg(test)]
mod tests;

use clap::{Args, ValueEnum};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const LIBRARY: &str = include_str!("library.json");

#[derive(Clone, Copy, ValueEnum, PartialEq)]
enum Mode {
    Root,
    Library,
    Annotated,
}

#[derive(Args)]
pub(crate) struct Options {
    /// Repository directory to inspect.
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Scan direct root tasks, add nested tasks, or also use local annotations.
    #[arg(long, value_enum, default_value = "annotated")]
    mode: Mode,
    /// Read scope and task hints from this file instead of .seikika/gradual.json.
    #[arg(long)]
    annotations: Option<PathBuf>,
    /// Print structured evidence, including individual file roles.
    #[arg(long)]
    json: bool,
    /// Run local Node tools and Cargo on enrolled scopes. Only use in a trusted checkout.
    #[arg(long)]
    measure: bool,
    /// Compare the measurement with a reviewed snapshot from --measure --json.
    #[arg(long, requires = "measure")]
    baseline: Option<PathBuf>,
    /// Require a gain in checked, linted or converted files at a milestone.
    #[arg(long, requires="baseline", value_parser=["checked","linted","converted"])]
    advance: Option<String>,
}

#[derive(Deserialize)]
struct Library {
    node: Node,
    standards: BTreeMap<String, Standard>,
}
#[derive(Deserialize)]
struct Node {
    extensions: Vec<String>,
    manifests: Vec<String>,
    tasks: Vec<String>,
    review: Vec<String>,
    skip: Vec<String>,
}
#[derive(Deserialize)]
struct Standard {
    name: String,
    command: String,
    configs: Vec<String>,
    next: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Annotations {
    tasks: Vec<String>,
    scopes: BTreeMap<String, Role>,
    node: Vec<String>,
    rust: Vec<String>,
}
#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum Role {
    Maintained,
    Review,
    Fixture,
}

#[derive(Default, Serialize)]
struct Finding {
    name: String,
    sites: Vec<String>,
    configs: Vec<String>,
    next: String,
}
#[derive(Default, Serialize)]
struct Inventory {
    standards: BTreeMap<String, Finding>,
    files: BTreeMap<String, Role>,
    gaps: Vec<String>,
}

fn annotations(opts: &Options) -> Result<Annotations, String> {
    if opts.mode != Mode::Annotated {
        if opts.annotations.is_some() || opts.measure {
            return Err("annotations and measurement require annotated mode".into());
        }
        return Ok(Annotations::default());
    }
    let path = opts
        .annotations
        .clone()
        .unwrap_or_else(|| opts.path.join(".seikika/gradual.json"));
    if opts.annotations.is_none() {
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Annotations::default());
        }
        if !path
            .canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(opts.path.canonicalize().map_err(|e| e.to_string())?)
        {
            return Err("annotations escape checkout".into());
        }
    }
    if !path.is_file() {
        return Err(format!("expected annotation file {}", path.display()));
    }
    let data = fs::read(&path).map_err(|e| e.to_string())?;
    serde_norway::from_slice(&data).map_err(|e| format!("{}: {e}", path.display()))
}

fn describe(inv: &Inventory, query: Option<&str>) -> Result<String, String> {
    let mut text = String::new();
    if let Some(q) = query
        && let Some(role) = inv.files.get(q)
    {
        text.push_str(&format!(
            "{q} · {role:?} (scope only, execution unverified)\n"
        ));
    }
    for (key, f) in &inv.standards {
        if let Some(q) = query
            && q != key
            && !inv.files.contains_key(q)
        {
            continue;
        }
        if query.is_some_and(|q| {
            inv.files.contains_key(q)
                && (q.ends_with(".rs") || q.ends_with("Cargo.toml")) != (key == "clippy")
        }) {
            continue;
        }
        let state = if f.sites.is_empty() {
            "unknown"
        } else {
            "declared"
        };
        text.push_str(&format!(
            "{} [{key}] {state} · {} task sites · {} configurations\n",
            f.name,
            f.sites.len(),
            f.configs.len()
        ));
        if query.is_some() {
            for site in f.sites.iter().chain(&f.configs) {
                text.push_str(&format!("  {site}\n"));
            }
            text.push_str(&format!("  {}\n", f.next));
        }
    }
    if text.is_empty() {
        return Err("unknown standard or file".into());
    }
    text.push_str(&format!("{} source paths · {} need scope review · {} gaps. Declarations do not establish execution.\n",inv.files.len(),inv.files.values().filter(|r|**r==Role::Review).count(),inv.gaps.len()));
    Ok(text)
}

fn inspect(opts: &Options, query: Option<&str>) -> Result<u8, String> {
    let config = annotations(opts)?;
    let lib: Library = serde_json::from_str(LIBRARY).map_err(|e| e.to_string())?;
    let inv = scan::inventory(&opts.path, &lib, &config, opts.mode)?;
    if opts.measure {
        return measure(opts, &config, &inv);
    }
    let report = describe(&inv, query)?;
    if opts.json {
        let mut out = serde_json::to_value(inv).map_err(|e| e.to_string())?;
        if query.is_some() {
            out["explanation"] = report.into();
        }
        println!("{out}");
    } else {
        print!("{report}");
    }
    Ok(0)
}

fn measure(opts: &Options, config: &Annotations, inv: &Inventory) -> Result<u8, String> {
    use std::process::Command;
    let mut node = Command::new("node");
    node.current_dir(&opts.path)
        .args(["--input-type=commonjs", "-e", include_str!("measure.cjs")])
        .env(
            "SEIKIKA_SCOPES",
            serde_json::to_string(config).map_err(|e| e.to_string())?,
        )
        .env("SEIKIKA_ADVANCE", opts.advance.as_deref().unwrap_or(""))
        .env("SEIKIKA_FORMAT", if opts.json { "json" } else { "text" });
    if let Some(path) = &opts.baseline {
        node.env(
            "SEIKIKA_BASE",
            path.canonicalize().map_err(|e| e.to_string())?,
        );
    } else {
        node.env_remove("SEIKIKA_BASE");
    }
    if !inv.gaps.is_empty() {
        return Err(format!("resolve discovery gaps first: {:?}", inv.gaps));
    }
    match node
        .status()
        .map_err(|e| format!("Node unavailable: {e}"))?
        .code()
    {
        Some(0) => Ok(0),
        Some(1) => Ok(1),
        _ => Ok(2),
    }
}

fn finish(opts: Options, query: Option<&str>) -> ExitCode {
    match inspect(&opts, query) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            if opts.json {
                println!("{}", serde_json::json!({"status":"unknown","reason":error}));
            } else {
                eprintln!("discovery unavailable: {error}");
            }
            ExitCode::from(2)
        }
    }
}
pub(crate) fn run(opts: Options) -> ExitCode {
    finish(opts, None)
}
pub(crate) fn explain(path: PathBuf, id: &str, output: &str) -> ExitCode {
    finish(
        Options {
            path,
            mode: Mode::Annotated,
            json: output == "json",
            annotations: None,
            measure: false,
            baseline: None,
            advance: None,
        },
        Some(id),
    )
}
