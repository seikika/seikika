//! Project shared invariants and direct suite links onto decision evidence.
//! Never check a name against the union of the files that might contain it.
use serde_json::{Value, json};

fn required<'a>(entry: &'a Value, key: &str) -> Result<&'a str, String> {
    entry[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing {key}"))
}

fn list<'a>(entry: &'a Value, key: &str) -> Result<&'a [Value], String> {
    entry[key]
        .as_array()
        .filter(|a| !a.is_empty())
        .map(Vec::as_slice)
        .ok_or_else(|| format!("empty {key}"))
}

pub(super) fn measure(entry: &Value, read: impl Fn(&Value) -> Value) -> Result<Vec<Value>, String> {
    if entry.get("suite").is_some() {
        let suite = required(entry, "suite")?;
        return list(entry, "cases")?
            .iter()
            .map(|case| {
                let decision = required(case, "decision")?;
                required(case, "name")?;
                let mut link = case.clone();
                link["decisionDoc"] = json!(format!("docs/decisions/{decision}.md"));
                link["check"] = json!(suite);
                link["basis"] = json!("suite");
                Ok(read(&link))
            })
            .collect();
    }
    if entry.get("decisions").is_none() && entry.get("evidence").is_none() {
        return Ok(vec![read(entry)]);
    }
    if entry["basis"] != "measured" {
        return Err("shared invariants require measured evidence".into());
    }
    let ids = list(entry, "decisions")?;
    let docs = ids
        .iter()
        .map(|id| {
            let key = id.as_str().ok_or("expected decision id")?;
            Ok::<_, String>(format!("docs/decisions/{key}.md"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut guard = entry.clone();
    guard["decisionDoc"] = json!(docs);
    let mut data = read(&guard);
    data["decision"] = ids[0].clone();
    data["decisionDocs"] = json!(docs);
    data["decisionDoc"] = json!(docs[0]);
    let mut selectors = Vec::new();
    let mut files = Vec::new();
    for selector in list(entry, "evidence")? {
        let file = required(selector, "check")?;
        let name = required(selector, "name")?;
        let mut check = selector.clone();
        check["basis"] = json!("measured");
        let result = read(&check);
        selectors.push(format!("{file}::{name}"));
        files.push(file);
        for field in ["missingPaths", "notInCi", "notNaming", "namedIn"] {
            if let Some(items) = result[field].as_array() {
                data[field]
                    .as_array_mut()
                    .ok_or_else(|| format!("missing {field}"))?
                    .extend(items.iter().cloned());
            }
        }
    }
    data["name"] = json!(selectors.join(", "));
    data["check"] = json!(files.join(", "));
    Ok(vec![data])
}
