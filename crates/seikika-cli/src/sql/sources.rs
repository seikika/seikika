//! Load only planned relations. A failed or inconsistent child page invalidates
//! the whole scan so incomplete listings cannot make a negative query pass.
use super::{
    Options, Result, Tables,
    live::{Reads, endpoint},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn collect(
    o: &Options,
    plan: &BTreeSet<String>,
    client: &mut Reads,
    snapshot: &mut super::Snapshot,
) -> Result<()> {
    let tables = &mut snapshot.tables;
    for name in plan {
        tables.insert(name.clone(), vec![]);
    }
    if plan
        .iter()
        .any(|s| s.starts_with("catalog.") || s.starts_with("standards."))
        || (o.github_org.is_some() && plan.contains("github.repo_keys"))
    {
        local(o, tables, client)?;
    }
    if let Some(rows) = tables.get_mut("workspace.files") {
        let path = o
            .workspace
            .as_ref()
            .ok_or("set --workspace to the Git checkout")?;
        let files = std::process::Command::new("git")
            .current_dir(path)
            // A Git hook can export its own repository and temporary index.
            // The caller selected this checkout, including its worktree index.
            .env_remove("GIT_DIR")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_PREFIX")
            .args(["ls-files", "-z", "--cached", "--deduplicate"])
            .output()?;
        if !files.status.success() {
            return Err("git ls-files failed".into());
        }
        let paths = String::from_utf8(files.stdout)?;
        match o.engine {
            super::options::Engine::Sqlite if o.capture.is_none() => {
                snapshot.checkout = Some(paths)
            }
            #[cfg(feature = "datafusion-engine")]
            super::options::Engine::Datafusion if o.capture.is_none() => {
                super::engine::bind_paths(&snapshot.paths, &paths)?
            }
            _ => rows.extend(paths.split_terminator('\0').map(|path| vec![json!(path)])),
        }
    }
    for (name, flag, keys) in [
        ("github.repo_keys", "--github", &client.github),
        ("argocd.app_keys", "--argocd", &client.argocd),
    ] {
        if let Some(rows) = tables.get_mut(name) {
            if keys.is_empty() {
                return Err(format!("supply at least one key with {flag}").into());
            }
            for key in keys {
                rows.push(vec![json!(key)])
            }
        }
    }
    if plan.iter().any(|s| s.starts_with("federation.")) {
        children(o, client, tables)?;
    }
    Ok(())
}

#[cfg(not(feature = "portal"))]
fn local(_: &Options, _: &mut Tables, _: &mut Reads) -> Result<()> {
    Err("local portal reads require the standard CLI".into())
}
#[cfg(feature = "portal")]
fn local(o: &Options, tables: &mut Tables, client: &mut Reads) -> Result<()> {
    let path = o.portal.as_ref().ok_or("set --portal to a local portal")?;
    let (root, manifest, inputs) =
        crate::report::live_inputs(path, !o.live, &[]).map_err(|e| e.message)?;
    if o.live && manifest.connectors.iter().any(|c| c.runtime != "in-image") {
        return Err(
            "live portal has remote inputs. Use --child against its served snapshot".into(),
        );
    }
    if let Some(rows) = tables.get_mut("catalog.records") {
        for record in &inputs.records {
            rows.push(vec![
                json!(record.connector),
                json!(record.kind),
                json!(record.external_id),
                record.data.clone(),
                json!(record.observed_at),
            ]);
        }
    }
    let derived = crate::portal::derive_fixtures(&root, &manifest, &inputs);
    for (id, entity) in &derived.entities {
        let mut repository = None;
        if let Some(org) = &o.github_org
            && entity.kind == "Repository"
            && let Some(slug) = id.strip_prefix("repository:")
        {
            repository = Some(client.map_repository(org, slug)?);
        }
        if let Some(rows) = tables.get_mut("catalog.entities") {
            rows.push(vec![
                json!(id),
                json!(entity.kind),
                json!(entity.fields),
                json!(entity.provenance),
                json!(derived.snapshot),
                json!(repository),
            ]);
        }
        if let Some(rows) = tables.get_mut("catalog.relations") {
            for (rel, sources) in &entity.inbound {
                for source in sources {
                    rows.push(vec![json!(source), json!(rel), json!(id)])
                }
            }
        }
    }
    if let Some(rows) = tables.get_mut("standards.assessments") {
        local_assessments(&derived, rows);
    }
    Ok(())
}

#[cfg(feature = "portal")]
fn local_assessments(derived: &seikika_derive::Derived, rows: &mut Vec<Vec<Value>>) {
    for (card, scores) in &derived.scores {
        for (id, score) in scores {
            let mut add = |rule: Value, outcome: Value| {
                rows.push(vec![
                    json!(card),
                    json!(id),
                    json!(score.level),
                    rule,
                    outcome,
                ])
            };
            if let Some(rules) = score.rules.as_ref().filter(|m| !m.is_empty()) {
                for (rule, outcome) in rules {
                    add(json!(rule), json!(outcome))
                }
            } else {
                add(Value::Null, Value::Null)
            }
        }
    }
}

fn children(o: &Options, client: &Reads, tables: &mut Tables) -> Result<()> {
    if o.child.is_empty() {
        return Err("supply --child NAME=URL".into());
    }
    validate_children(o)?;
    for pair in &o.child {
        let (name, base) = pair.split_once('=').ok_or("expected NAME=URL")?;
        let alias = name.to_ascii_uppercase();
        let token = format!("SEIKIKA_SQL_{alias}_TOKEN");
        if let Some(rows) = tables.get_mut("federation.panels") {
            panels(o, client, name, base, &token, rows)?;
        }
        let mut snapshot = None;
        if let Some(rows) = tables.get_mut("federation.entities") {
            snapshot = Some(entities(o, client, name, base, &token, rows)?);
        }
        if tables.contains_key("federation.assessments") || tables.contains_key("federation.levels")
        {
            let card = o
                .scorecard
                .as_deref()
                .ok_or("specify --scorecard for child results")?;
            let data = client.get(endpoint(base, &["v1", "scorecards", card])?, &token)?;
            let version = data["snapshot"]
                .as_str()
                .ok_or("missing scorecard snapshot")?;
            if snapshot.is_some_and(|s| s != version) || data["scorecard"] != card {
                return Err("inconsistent child scorecard".into());
            }
            scorecard(name, version, card, &data, tables)?;
        }
    }
    Ok(())
}

// Validate the complete routing map before disclosing a single credential.
pub(super) fn validate_children(o: &Options) -> Result<()> {
    let mut names = BTreeSet::new();
    for pair in &o.child {
        let (name, base) = pair.split_once('=').ok_or("expected NAME=URL")?;
        if name.is_empty()
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || !names.insert(name.to_ascii_uppercase())
        {
            return Err("use distinct child names with letters, digits and underscores".into());
        }
        let url = endpoint(base, &["v1"])?;
        if o.dev_user.is_some() && !matches!(url.host_str(), Some("127.0.0.1" | "[::1]")) {
            return Err("dev user only works with numeric loopback addresses".into());
        }
    }
    Ok(())
}

fn scorecard(
    name: &str,
    version: &str,
    card: &str,
    data: &Value,
    tables: &mut Tables,
) -> Result<()> {
    let count = data["count"].as_u64().ok_or("missing child count")?;
    let levels = data["by_level"]
        .as_object()
        .ok_or("missing child aggregate")?;
    let mut totals = BTreeMap::new();
    let mut total = 0u64;
    for (level, value) in levels {
        let n = value.as_u64().ok_or("invalid level count")?;
        total = total.checked_add(n).ok_or("invalid child total")?;
        totals.insert(level.as_str(), n);
        if let Some(rows) = tables.get_mut("federation.levels") {
            rows.push(vec![
                json!(name),
                json!(version),
                json!(card),
                json!(level),
                json!(n),
            ]);
        }
    }
    if total != count || version.is_empty() {
        return Err("inconsistent child totals or snapshot".into());
    }
    if tables.contains_key("federation.assessments") || data.get("entities").is_some() {
        let items = data["entities"]
            .as_array()
            .ok_or("missing child assessments")?;
        if count != items.len() as u64 {
            return Err("incomplete child assessments".into());
        }
        let mut subjects = BTreeSet::new();
        for item in items {
            let id = item["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("missing subject")?;
            if !subjects.insert(id) || !item["failing"].is_object() {
                return Err("duplicate or malformed child assessment".into());
            }
            let level = match item.get("level") {
                Some(Value::String(s)) => s.as_str(),
                Some(Value::Null) => "hidden",
                Some(v) if v["redacted"] == true => "hidden",
                _ => return Err("missing child level".into()),
            };
            let remaining = totals.get_mut(level).ok_or("unlisted child level")?;
            *remaining = remaining.checked_sub(1).ok_or("inconsistent level count")?;
            if let Some(rows) = tables.get_mut("federation.assessments") {
                rows.push(vec![
                    json!(name),
                    json!(version),
                    json!(card),
                    json!(id),
                    item["level"].clone(),
                    item["failing"].clone(),
                ]);
            }
        }
    }
    Ok(())
}

fn entities(
    o: &Options,
    client: &Reads,
    name: &str,
    base: &str,
    token: &str,
    rows: &mut Vec<Vec<Value>>,
) -> Result<String> {
    let mut url = endpoint(base, &["v1", "entities"])?;
    url.query_pairs_mut().append_pair("limit", "200");
    if let Some(kind) = &o.kind {
        url.query_pairs_mut().append_pair("kind", kind);
    }
    if let Some(filter) = &o.filter {
        url.query_pairs_mut().append_pair("filter", filter);
    }
    let mut page = url.clone();
    let mut cursors = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut version = None;
    loop {
        let data = client.get(page, token)?;
        let snapshot = data["snapshot"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("missing child snapshot")?;
        if version
            .replace(snapshot.to_owned())
            .is_some_and(|s| s != snapshot)
        {
            return Err("child snapshot changed during pagination".into());
        }
        for item in data["items"].as_array().ok_or("missing child entities")? {
            let id = item["id"].as_str().ok_or("missing child id")?;
            let kind = item["kind"].as_str().ok_or("missing child kind")?;
            if id.is_empty() || !ids.insert(id.to_owned()) {
                return Err("duplicate or empty child entity id".into());
            }
            if !item["fields"].is_object() || kind.is_empty() {
                return Err("missing child fields".into());
            }
            rows.push(vec![
                json!(name),
                json!(snapshot),
                json!(id),
                json!(kind),
                item["fields"].clone(),
            ]);
        }
        match data.get("next_cursor") {
            Some(Value::Null) => return Ok(snapshot.to_owned()),
            Some(Value::String(cursor)) if !cursor.is_empty() && cursors.insert(cursor.clone()) => {
                page = url.clone();
                page.query_pairs_mut().append_pair("cursor", cursor);
            }
            _ => return Err("invalid child cursor".into()),
        }
    }
}

fn panels(
    o: &Options,
    client: &Reads,
    name: &str,
    base: &str,
    token: &str,
    rows: &mut Vec<Vec<Value>>,
) -> Result<()> {
    if o.panel.is_empty() {
        return Err("use --panel ENTITY=NAME for federation.panels".into());
    }
    for pair in &o.panel {
        let (id, panel) = pair.split_once('=').ok_or("expected ENTITY=NAME")?;
        let data = client.get(
            endpoint(base, &["v1", "entities", id, "panels", panel])?,
            token,
        )?;
        let items = data["items"]
            .as_array()
            .ok_or("panel withheld or unreadable")?;
        let sources = data["sources"].as_array().ok_or("missing panel sources")?;
        if data["entity"] != id
            || data["name"] != panel
            || data.get("problem").is_some()
            || data["total"].as_u64() != Some(items.len() as u64)
            || !data["live"].is_boolean()
            || sources.iter().any(|s| s["state"] != "read")
        {
            return Err("incomplete panel result".into());
        }
        for item in items {
            if !item["title"].is_string() {
                return Err("missing panel title".into());
            }
            rows.push(vec![
                json!(name),
                json!(id),
                json!(panel),
                data["live"].clone(),
                item["title"].clone(),
                item["status"].clone(),
                item["url"].clone(),
                json!(sources),
            ]);
        }
    }
    Ok(())
}
