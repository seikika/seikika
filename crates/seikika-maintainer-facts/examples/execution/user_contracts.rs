//! Report direct MCP and CLI consumer checks only after the full suite passes.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use std::{env, fs};

type Error = Box<dyn std::error::Error>;

pub(super) fn run() -> Result<(), Error> {
    let cli = env::var_os("SEIKIKA_BIN").unwrap_or_else(|| "seikika".into());
    let cli = std::path::PathBuf::from(cli);
    let cli = if cli.components().count() > 1 {
        cli.canonicalize()?
    } else {
        cli
    };
    let description = Command::new(&cli).arg("describe").output()?;
    if !description.status.success() {
        return Err(format!(
            "seikika describe failed: {}",
            String::from_utf8_lossy(&description.stderr)
        )
        .into());
    }
    let expected = inventory(std::str::from_utf8(&description.stdout)?)?;
    let trace = tempfile::NamedTempFile::new()?;
    let suite = Command::new("cargo")
        .args([
            "test",
            "--quiet",
            "--locked",
            "-p",
            "seikika-serve",
            "--test",
            "mcp",
        ])
        .env("SEIKIKA_TEST_CLI", cli)
        .env("SEIKIKA_USER_CONTRACTS", trace.path())
        .stderr(std::process::Stdio::inherit())
        .output()?;
    eprint!("{}", String::from_utf8_lossy(&suite.stdout));
    if !suite.status.success() {
        return Err(format!("MCP suite failed: {}", suite.status).into());
    }
    for row in records(&expected, &fs::read_to_string(trace.path())?)? {
        println!("{row}");
    }
    Ok(())
}

fn inventory(description: &str) -> Result<BTreeSet<String>, Error> {
    let mut calls = BTreeSet::new();
    for line in description.lines() {
        let record: Value = serde_json::from_str(line)?;
        let data = &record["data"];
        let name = || data["name"].as_str().ok_or("missing name in CLI inventory");
        match record["kind"].as_str() {
            Some("mcp-tool") => {
                calls.insert(format!("mcp-calls {}", name()?));
            }
            Some("command") => {
                let tool = data["mcpTool"].as_str().filter(|s| !s.is_empty());
                if tool.is_some() || name()? == "mcp" {
                    calls.insert(format!("cli-calls {} {}", name()?, tool.unwrap_or("get")));
                }
            }
            Some(_) => (),
            None => return Err("missing kind in CLI inventory".into()),
        }
    }
    if calls.is_empty() {
        return Err("no consumer contracts in CLI inventory".into());
    }
    Ok(calls)
}

fn records(expected: &BTreeSet<String>, trace: &str) -> Result<Vec<Value>, Error> {
    let mut counts = BTreeMap::new();
    for line in trace.lines() {
        *counts.entry(line).or_insert(0usize) += 1;
    }
    let checked: BTreeSet<_> = counts.keys().map(|s| s.to_string()).collect();
    if expected != &checked {
        return Err(format!(
            "Missing checks: {:?}. Unexpected: {:?}",
            expected.difference(&checked),
            checked.difference(expected)
        )
        .into());
    }
    let mut rows = Vec::new();
    for (call, count) in counts {
        let mut parts = call.split_whitespace();
        let kind = parts.next().ok_or("missing kind")?;
        let name = parts.next().ok_or("missing name")?;
        let mut data = json!({"name":name, "checked":count});
        if let Some(tool) = parts.next() {
            data["tool"] = json!(tool);
        }
        rows.push(
            json!({"type":"record","kind":kind,"externalId":format!("{kind}:{name}"),"data":data}),
        );
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_inventory_counts_calls_and_maps_the_stdio_bridge() {
        let expected = inventory(
            r#"{"kind":"mcp-tool","data":{"name":"get"}}
{"kind":"command","data":{"name":"mcp","mcpTool":null}}
{"kind":"command","data":{"name":"read","mcpTool":"get"}}
{"kind":"command","data":{"name":"local","mcpTool":null}}"#,
        )
        .unwrap();
        let calls = "mcp-calls get\ncli-calls mcp get\ncli-calls read get\nmcp-calls get\n";
        let rows = records(&expected, calls).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0]["data"],
            json!({"name":"mcp","checked":1,"tool":"get"})
        );
        assert_eq!(rows[2]["data"], json!({"name":"get","checked":2}));
        assert!(records(&expected, "mcp-calls get\n").is_err());
        assert!(records(&expected, &format!("{calls}mcp-calls extra\n")).is_err());
        assert!(inventory("").is_err());
    }
}
