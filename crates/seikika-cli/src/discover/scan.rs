//! Extract candidate entry points without invoking Git, shell commands or project hooks.
use super::*;
use regex::Regex;
use std::collections::BTreeSet;

fn paths(root: &Path, lib: &Node) -> Result<BTreeSet<String>, String> {
    let mut queue = vec![root.to_path_buf()];
    let mut files = BTreeSet::new();
    while let Some(dir) = queue.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let item = entry.map_err(|e| e.to_string())?;
            let kind = item.file_type().map_err(|e| e.to_string())?;
            let path = item.path();
            if kind.is_dir() && !lib.skip.iter().any(|s| item.file_name() == s.as_str()) {
                queue.push(path);
            } else if kind.is_file() {
                let relative = path.strip_prefix(root).map_err(|e| e.to_string())?;
                let name = relative.to_str().ok_or("non-UTF-8 path")?;
                files.insert(name.replace(std::path::MAIN_SEPARATOR, "/"));
            }
        }
    }
    Ok(files)
}

fn role(file: &str, node: &Node, config: &Annotations) -> Role {
    if let Some((_, r)) = config
        .scopes
        .iter()
        .filter(|(p, _)| under(file, p))
        .max_by_key(|(p, _)| p.len())
    {
        return *r;
    }
    if file.split('/').any(|p| node.review.iter().any(|v| v == p)) {
        Role::Review
    } else {
        Role::Maintained
    }
}
fn under(file: &str, prefix: &str) -> bool {
    file == prefix
        || file
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn task(file: &str, name: &str, node: &Node, mode: Mode) -> bool {
    let cargo = file == ".cargo/config" || file == ".cargo/config.toml";
    let direct = node.manifests.iter().any(|p| p == name) && (!name.starts_with("config") || cargo);
    if mode == Mode::Root {
        return cargo || (!file.contains('/') && direct);
    }
    direct
        || node.tasks.iter().any(|p| p == name)
        || file.starts_with(".github/workflows/")
            && (name.ends_with(".yaml") || name.ends_with(".yml"))
        || file.starts_with("scripts/") && name.ends_with(".sh")
}

fn expressions(lib: &Library) -> Result<BTreeMap<String, Regex>, String> {
    lib.standards
        .iter()
        .map(|(id, def)| {
            let re = format!(
                r#"(?:^|[;&|(]\s*|\$\(\s*|\s+)(?:(?:\./)?node_modules/\.bin/)?{}(?:\s|$|[;&|)"])"#,
                def.command
            );
            Regex::new(&re)
                .map(|r| (id.clone(), r))
                .map_err(|e| e.to_string())
        })
        .collect()
}

fn json_tasks(name: &str, data: &str) -> Result<Vec<(usize, String)>, String> {
    let doc: serde_json::Value = serde_json::from_str(data).map_err(|e| e.to_string())?;
    let mut scripts = Vec::new();
    let field = if name == "package.json" {
        "scripts"
    } else {
        "tasks"
    };
    if let Some(map) = doc[field].as_object() {
        for (key, value) in map {
            if let Some(cmd) = value.as_str() {
                let literal = value.to_string();
                let line = data
                    .lines()
                    .position(|l| {
                        l.contains(&literal)
                            && l.contains(&serde_json::Value::String(key.clone()).to_string())
                    })
                    .or_else(|| data.lines().position(|l| l.contains(&literal)));
                if let Some(i) = line {
                    scripts.push((i + 1, cmd.to_owned()));
                }
            }
        }
    }
    scripts.sort();
    Ok(scripts)
}
fn commands(file: &str, name: &str, data: &str) -> Result<Vec<(usize, String)>, String> {
    if name == "package.json" || name == "deno.json" {
        return json_tasks(name, data);
    }
    let workflow = file.starts_with(".github/workflows/");
    let mut block = None;
    let mut lines = vec![];
    for (n, raw) in data.lines().enumerate() {
        let mut cmd = raw.trim();
        if cmd.is_empty() || cmd.starts_with(['#', '/']) {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        if workflow {
            if block.is_some_and(|i| indent <= i) {
                block = None;
            }
            if let Some(rest) = cmd.trim_start_matches("- ").strip_prefix("run:") {
                cmd = rest.trim();
                if cmd.starts_with(['|', '>']) {
                    block = Some(indent);
                    continue;
                }
            } else if block.is_none() {
                continue;
            }
        }
        if let Some((_, value)) = cmd.split_once('=')
            && name.ends_with(".toml")
        {
            cmd = value.trim();
        }
        cmd = cmd.trim_start_matches(['@', '-', ' ', '"', '\'']);
        if ["echo ", "printf ", "name:"]
            .iter()
            .any(|prefix| cmd.starts_with(prefix))
        {
            continue;
        }
        lines.push((
            n + 1,
            cmd.split(" #").next().unwrap_or_default().to_string(),
        ));
    }
    Ok(lines)
}

pub(super) fn inventory(
    root: &Path,
    lib: &Library,
    cfg: &Annotations,
    mode: Mode,
) -> Result<Inventory, String> {
    let all = paths(root, &lib.node)?;
    validate_hints(&all, cfg)?;
    let rules = expressions(lib)?;
    let mut out = Inventory::default();
    for (id, s) in &lib.standards {
        out.standards.insert(
            id.clone(),
            Finding {
                name: s.name.clone(),
                next: s.next.clone(),
                ..Default::default()
            },
        );
    }
    for file in &all {
        let name = file.rsplit('/').next().unwrap_or_default();
        let source = name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext == "rs" || lib.node.extensions.iter().any(|e| e == ext));
        let scope = role(file, &lib.node, cfg);
        if source || name == "Cargo.toml" {
            out.files.insert(file.clone(), scope);
        }
        if scope != Role::Maintained {
            continue;
        }
        for (id, s) in &lib.standards {
            if s.configs.iter().any(|c| name.starts_with(c))
                && let Some(f) = out.standards.get_mut(id)
            {
                f.configs.push(file.clone());
            }
        }
        if !cfg.tasks.contains(file) && !task(file, name, &lib.node, mode) {
            continue;
        }
        record_task(root, file, name, &rules, &mut out);
    }
    Ok(out)
}

fn record_task(
    root: &Path,
    file: &str,
    name: &str,
    rules: &BTreeMap<String, Regex>,
    out: &mut Inventory,
) {
    let path = root.join(file);
    let lines = fs::metadata(&path)
        .ok()
        .filter(|m| m.len() <= 1048576)
        .and_then(|_| fs::read_to_string(&path).ok())
        .and_then(|s| commands(file, name, &s).ok());
    let Some(lines) = lines else {
        out.gaps.push(file.to_owned());
        return;
    };
    for (line, cmd) in lines {
        if [
            "npm install ",
            "npm i ",
            "pnpm add ",
            "pnpm install ",
            "yarn add ",
            "rustup component ",
        ]
        .iter()
        .any(|prefix| cmd.starts_with(prefix))
        {
            continue;
        }
        for (id, re) in rules {
            if re.is_match(&cmd)
                && !cmd.contains("--version")
                && !cmd.contains("--help")
                && !(id == "types" && (cmd.contains("--noCheck") || cmd.contains("--showConfig")))
                && let Some(f) = out.standards.get_mut(id)
            {
                f.sites.push(format!("{file}:{line}"));
            }
        }
    }
}

fn validate_hints(all: &BTreeSet<String>, cfg: &Annotations) -> Result<(), String> {
    for hint in &cfg.tasks {
        if !all.contains(hint) {
            return Err(format!("unknown task file: {hint}"));
        }
    }
    for prefix in cfg.scopes.keys() {
        if !all.iter().any(|f| under(f, prefix)) {
            return Err(format!("unmatched scope: {prefix}"));
        }
    }
    Ok(())
}
