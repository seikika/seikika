//! `seikika connector resync`: a full read of one kind in a running portal, and what it removed.

use crate::client::Target;
use serde_json::{Value, json};
use std::process::ExitCode;

/// Ask for the read, wait for it and say what happened. Exits with 1 when the read failed or its
/// removals are held.
pub fn run(
    target: &Target,
    name: &str,
    kind: &str,
    accept_removals: Option<usize>,
    output: &str,
) -> ExitCode {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let read = match rt.block_on(resync(target, name, kind, accept_removals)) {
        Ok(read) => read,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let ok = read["status"] == "succeeded" && read["held_removals"][kind].is_null();
    match output {
        "json" => println!("{read:#}"),
        "yaml" => print!("{}", serde_norway::to_string(&read).unwrap_or_default()),
        _ => print!("{}", text(name, kind, &read)),
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn text(name: &str, kind: &str, read: &Value) -> String {
    use std::fmt::Write as _;
    let status = read["status"].as_str().unwrap_or("unknown");
    let mut s = format!("read {kind} via {name}: {status}\n");
    for e in read["errors"].as_array().into_iter().flatten() {
        let _ = writeln!(s, "  - {}", e["message"].as_str().unwrap_or("no message"));
    }
    let held = &read["held_removals"][kind];
    if let Some(missing) = held["missing"].as_u64() {
        let _ = writeln!(
            s,
            "kept {missing} of {} records that this read did not report: {}",
            held["existing"],
            held["reason"].as_str().unwrap_or("no reason")
        );
        // A damaged read is held whatever anyone accepts.
        if status == "succeeded" {
            let _ = writeln!(
                s,
                "If they are gone from the source, remove them with \
                 `seikika connector resync {name} --kind {kind} --accept-removals {missing}`"
            );
        }
    }
    s
}

async fn resync(
    target: &Target,
    name: &str,
    kind: &str,
    accept_removals: Option<usize>,
) -> Result<Value, String> {
    let client = reqwest::Client::new();
    let url = format!("{}/v1/connectors/{name}/resync", target.url);
    let body = json!({"kind": kind, "accept_removals": accept_removals});
    let asked = answer(target, client.post(url).json(&body)).await?;
    let id = asked["command"]
        .as_str()
        .ok_or("the portal named no command")?;
    let url = format!("{}/v1/commands/{id}?wait=30", target.url);
    loop {
        let command = answer(target, client.get(&url)).await?;
        if !matches!(command["status"].as_str(), Some("pending" | "acked")) {
            return Ok(command);
        }
    }
}

/// The JSON answer to a request, or the portal's reason for refusing it.
async fn answer(target: &Target, request: reqwest::RequestBuilder) -> Result<Value, String> {
    let response = target.request(request).send().await;
    let response = response.map_err(|e| format!("{}: {e}", target.url))?;
    let status = response.status();
    let body: Value = response.json().await.unwrap_or_default();
    if status.is_success() {
        return Ok(body);
    }
    let detail = body["detail"].as_str().unwrap_or("no reason given");
    Err(format!("{status}: {detail}"))
}
