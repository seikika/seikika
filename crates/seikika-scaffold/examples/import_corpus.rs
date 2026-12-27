//! Import every template of a half of the corpus in `experiments/backstage-templates` as a Seikika
//! action, and check two things: the manifest is valid, and its form takes the answers that the
//! template's own form took (`cases/<id>.<set>.json` of the Backstage arm).
//!
//! `import_corpus --backstage DIR --src DIR --corpus FILE --half dev [--json FILE]`

use seikika_scaffold::run::{self, Import};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

fn read(src: &str, repository: &str, path: &str) -> Option<String> {
    let directory = Path::new(src).join(repository.replace('/', "__"));
    let out = Command::new("git")
        .args(["-c", "safe.directory=*", "-c", "protocol.allow=never", "-C"])
        .arg(directory)
        .args(["cat-file", "blob", &format!("HEAD:{path}")])
        .output()
        .ok()?;
    let ok = out.status.success();
    ok.then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What a person would type in Seikika's form to give the template this answer.
fn typed(name: &str, value: &Value, inputs: &Value) -> Option<Value> {
    let known = seikika_model::action_inputs::declared(inputs);
    if !known.contains(name) {
        return None;
    }
    let branches = inputs["allOf"].as_array().into_iter().flatten();
    let field = std::iter::once(inputs)
        .chain(branches.map(|rule| &rule["then"]))
        .map(|schema| &schema["properties"][name])
        .find(|field| !field.is_null())?;
    Some(match (field["type"].as_str(), value) {
        (Some("string"), Value::String(s)) => match s.split_once("repo=") {
            Some((_, rest)) if s.contains('?') => json!(rest.split('&').next()),
            _ => json!(s),
        },
        (Some("string"), Value::Array(_) | Value::Object(_)) => json!(value.to_string()),
        (Some("object"), Value::Object(inner)) => {
            let known = inner.iter();
            let kept = known.filter_map(|(k, v)| Some((k.clone(), typed(k, v, field)?)));
            Value::Object(kept.collect())
        }
        _ => value.clone(),
    })
}

/// Import one template and check the result, or nothing when its file is missing.
fn check(t: &Value, options: &BTreeMap<&str, &str>) -> Option<Value> {
    let text = |key: &str| t[key].as_str().unwrap_or_default();
    let (id, repository, path) = (text("id"), text("repo"), text("path"));
    let mut row = json!({"id": id, "repo": repository});
    let source = read(options["--src"], repository, path)?;
    let doc = t["doc"].as_u64().and_then(|n| usize::try_from(n).ok());
    let mut files = BTreeMap::new();
    for written in run::includes(&source, doc).unwrap_or_default() {
        let base = format!("https://github.com/{repository}/blob/HEAD/{path}");
        let at = seikika_scaffold::location::resolve(&written, &base).unwrap_or_default();
        let at = seikika_scaffold::location::Location::parse(&at);
        if let Some(found) = at
            .ok()
            .and_then(|at| read(options["--src"], &at.slug(), &at.path))
        {
            files.insert(written, found);
        }
    }
    // Also picks the document of a file that holds several.
    let source = run::include(&source, doc, &files).unwrap_or(source);
    let import = Import {
        repository: repository.to_owned(),
        reference: "main".into(),
        host: "github.com".into(),
        kind: "github".into(),
        org: repository.split('/').next().unwrap_or_default().to_owned(),
        connector: "github".into(),
        template_kind: "SoftwareTemplate".into(),
        kinds: vec![],
        portal: Value::Null,
    };
    match run::import(&[(path.to_owned(), source)], &import) {
        Err(e) => row["refused"] = json!(e),
        Ok(imported) if imported.templates.is_empty() => row["refused"] = json!(imported.refused),
        Ok(imported) => {
            row["status"] = json!(imported.templates[0].status);
            row["notes"] = json!(imported.templates[0].notes);
            let doc = serde_norway::from_str(&imported.manifest).expect("the manifest is YAML");
            let (_, problems) = seikika_model::validate::validate_manifest(&doc, "seikika.yaml");
            let problems: Vec<String> = problems.iter().map(|d| format!("{d:?}")).collect();
            if !problems.is_empty() {
                row["invalid"] = json!(problems);
            }
            let inputs = &doc["actions"][0]["inputs"];
            for set in ["minimal", "full"] {
                let case = format!("{}/cases/{id}.{set}.json", options["--backstage"]);
                let case = std::fs::read_to_string(case).unwrap_or_default();
                let case: Value = serde_json::from_str(&case).unwrap_or_default();
                let Some(answers) = case["inputs"].as_object() else {
                    continue;
                };
                let given: Map<String, Value> = answers
                    .iter()
                    .filter_map(|(k, v)| Some((k.clone(), typed(k, v, inputs)?)))
                    .collect();
                let given = json!(given);
                let refused = seikika_model::schema::input_errors(inputs, &given)
                    .unwrap_or_else(|e| vec![(String::new(), e)]);
                if !refused.is_empty() {
                    row[set] = json!(refused);
                }
            }
        }
    }
    Some(row)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options: BTreeMap<&str, &str> = args
        .chunks(2)
        .filter_map(|pair| Some((pair[0].as_str(), pair.get(1)?.as_str())))
        .collect();
    let corpus = std::fs::read_to_string(options["--corpus"]).expect("read the corpus");
    let corpus: Vec<Value> = serde_json::from_str(&corpus).expect("the corpus is a list");
    let wanted: Vec<&Value> = corpus
        .iter()
        .filter(|t| t["half"] == options["--half"])
        .collect();
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    let rows: Vec<Value> = std::thread::scope(|scope| {
        let (wanted, options) = (&wanted, &options);
        let threads: Vec<_> = (0..workers)
            .map(|worker| {
                let mine = wanted.iter().skip(worker).step_by(workers);
                scope.spawn(move || mine.filter_map(|t| check(t, options)).collect::<Vec<_>>())
            })
            .collect();
        let joined = threads
            .into_iter()
            .map(|t| t.join().expect("no thread panicked"));
        joined.flatten().collect()
    });
    let count = |test: &dyn Fn(&Value) -> bool| rows.iter().filter(|r| test(r)).count();
    println!("{} templates", rows.len());
    println!("  refused: {}", count(&|r| r.get("refused").is_some()));
    println!(
        "  invalid manifest: {}",
        count(&|r| r.get("invalid").is_some())
    );
    let turned = |r: &Value| r.get("minimal").is_some() || r.get("full").is_some();
    println!(
        "  form turns the template's answers down: {}",
        count(&turned)
    );
    for status in ["unchanged", "edit", "unsupported"] {
        println!("  {status}: {}", count(&|r| r["status"] == status));
    }
    if let Some(path) = options.get("--json") {
        std::fs::write(path, json!(rows).to_string()).expect("write the rows");
    }
}
