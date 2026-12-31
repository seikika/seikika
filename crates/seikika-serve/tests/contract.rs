//! The public contract against the code and the last release (docs/design/api-contract.md §5).
//! That each answer looks as the contract says is checked in every other test, by
//! `seikika_api::contract::layer`.

use seikika_model::api;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const RELEASED: &str = include_str!("fixtures/released-api.json");

/// The contract and the tools as they are now.
fn current() -> Value {
    let tools = seikika_api::mcp::builtin_tools(&seikika_serve::server::capabilities());
    json!({"api": api::document(), "tools": tools})
}

fn released() -> Value {
    serde_json::from_str(RELEASED).unwrap()
}

/// The server's source, without its unit tests.
fn source(directory: &Path) -> String {
    let mut all = String::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all += &source(&path);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let file = std::fs::read_to_string(&path).unwrap();
            all += file.split("#[cfg(test)]\nmod").next().unwrap();
        }
    }
    all
}

fn server_source() -> String {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    source(&here.join("src")) + &source(&here.join("../seikika-api/src"))
}

#[test]
fn every_route_has_an_audience() {
    let code = server_source();
    // A route's path is written where it is added, or as a constant.
    let declared: BTreeSet<String> = [".route(", ": &str ="]
        .iter()
        .flat_map(|before| code.split(before).skip(1))
        .filter_map(|rest| rest.trim_start().strip_prefix('"')?.split('"').next())
        .filter(|path| path.starts_with("/v1/"))
        .map(|path| path.replace("{*", "{"))
        .collect();
    assert!(declared.len() > 55, "found only {declared:?}");
    let documented: BTreeSet<String> = api::routes().into_iter().map(|(_, path)| path).collect();
    let unnamed: Vec<_> = declared.difference(&documented).collect();
    assert!(
        unnamed.is_empty(),
        "name these in crates/seikika-model/api/openapi.json: {unnamed:?}"
    );
    let gone: Vec<_> = documented.difference(&declared).collect();
    assert!(gone.is_empty(), "documented and not served: {gone:?}");
}

/// The first quoted word after `text`, when nothing but space stands before it.
fn quoted(text: &str) -> Option<&str> {
    text.trim_start().strip_prefix('"')?.split('"').next()
}

#[test]
fn every_problem_code_is_listed() {
    let server = server_source();
    // A refused action carries a code from the crate that runs actions.
    let actions = source(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../seikika-exec/src"));
    let with_status = server.split("StatusCode::").skip(1);
    let with_status = with_status.filter_map(|rest| quoted(rest.split_once(',')?.1));
    let refusals = actions.split("Err((").skip(1).filter_map(quoted);
    let listed = &api::document()["x-seikika-problem-codes"];
    let word = |b: u8| b.is_ascii_lowercase() || b == b'-';
    let codes: BTreeSet<&str> = with_status
        .chain(refusals)
        .filter(|code| code.contains('-') && code.bytes().all(word))
        .collect();
    assert!(codes.contains("no-runner") && codes.contains("not-offered"));
    let missing: Vec<_> = codes.iter().filter(|c| listed.get(**c).is_none()).collect();
    assert!(missing.is_empty(), "list these problem codes: {missing:?}");
}

#[test]
fn every_tool_names_what_it_answers() {
    let now = current();
    let tools: BTreeSet<&str> = now["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    let listed = now["api"]["x-seikika-mcp-tools"].as_object().unwrap();
    assert_eq!(tools, listed.keys().map(String::as_str).collect());
}

#[test]
fn nothing_a_release_promised_is_taken_back() {
    let found = api::breaking(&released(), &current());
    assert!(
        found.is_empty(),
        "these break callers of {}: {found:#?}",
        released()["release"]
    );
}

/// Writes `fixtures/released-api.json`. Run at release with
/// `SEIKIKA_RELEASE=vX.Y.Z cargo test -p seikika-serve --test contract write_released -- --ignored`.
#[test]
#[ignore = "scripts/version-packages.sh runs this at release: rewrites fixtures/released-api.json"]
fn write_released() {
    let release = std::env::var("SEIKIKA_RELEASE").expect("SEIKIKA_RELEASE names the release");
    let mut doc = api::without_prose(&current());
    doc["release"] = json!(release);
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/released-api.json"
    );
    std::fs::write(path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
}
