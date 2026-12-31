//! Load only planned relations. A failed or inconsistent child page invalidates
//! the whole scan so incomplete listings cannot make a negative query pass.
use super::{
    Options, Result, Tables,
    live::{Reads, endpoint},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn collect(
    o: &Options,
    plan: &BTreeSet<String>,
    client: &mut Reads,
    tables: &mut Tables,
) -> Result<()> {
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
            .args(["ls-files", "-z", "--cached", "--deduplicate"])
            .output()?;
        if !files.status.success() {
            return Err("git ls-files failed".into());
        }
        for file in std::str::from_utf8(&files.stdout)?.split_terminator('\0') {
            rows.push(vec![json!(file)])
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

fn local(o: &Options, tables: &mut Tables, client: &mut Reads) -> Result<()> {
    let path = o.portal.as_ref().ok_or("set --portal to a local portal")?;
    let (root, manifest, inputs) =
        crate::report::live_inputs(path, !o.live, &[]).map_err(|e| e.message)?;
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
    Ok(())
}

fn children(o: &Options, client: &Reads, tables: &mut Tables) -> Result<()> {
    if o.child.is_empty() {
        return Err("supply --child NAME=URL".into());
    }
    let mut names = BTreeSet::new();
    for pair in &o.child {
        let (name, base) = pair.split_once('=').ok_or("expected NAME=URL")?;
        let alias = name.to_ascii_uppercase();
        if name.is_empty()
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || !names.insert(alias.clone())
        {
            return Err("use distinct child names with letters, digits and underscores".into());
        }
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
            if let Some(rows) = tables.get_mut("federation.assessments") {
                let items = data["entities"]
                    .as_array()
                    .ok_or("missing child assessments")?;
                if data["count"].as_u64() != Some(items.len() as u64) {
                    return Err("incomplete child assessments".into());
                }
                for item in items {
                    rows.push(vec![
                        json!(name),
                        json!(version),
                        json!(card),
                        json!(item["id"].as_str().ok_or("missing subject")?),
                        item["level"].clone(),
                        item["failing"].clone(),
                    ]);
                }
            }
            if let Some(rows) = tables.get_mut("federation.levels") {
                let levels = data["by_level"]
                    .as_object()
                    .ok_or("missing child aggregate")?;
                for (level, total) in levels {
                    rows.push(vec![
                        json!(name),
                        json!(version),
                        json!(card),
                        json!(level),
                        json!(total.as_u64().ok_or("invalid level count")?),
                    ]);
                }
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
    let mut version = None;
    loop {
        let data = client.get(page, token)?;
        let snapshot = data["snapshot"].as_str().ok_or("missing child snapshot")?;
        if version
            .replace(snapshot.to_owned())
            .is_some_and(|s| s != snapshot)
        {
            return Err("child snapshot changed during pagination".into());
        }
        for item in data["items"].as_array().ok_or("missing child entities")? {
            let id = item["id"].as_str().ok_or("missing child id")?;
            let kind = item["kind"].as_str().ok_or("missing child kind")?;
            if !item["fields"].is_object() {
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
            || sources.iter().any(|s| s["state"] != "read")
        {
            return Err("incomplete panel result".into());
        }
        for item in items {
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
