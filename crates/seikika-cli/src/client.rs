//! Read commands and the MCP stdio bridge (v1-spec §7.7). Every read command is a call to the
//! server's MCP tool of the same purpose, so CLI, agents and the API share one implementation:
//! `-o md` prints the tool's Markdown, `-o json`/`-o yaml` its structured result.

use serde_json::{Value, json};
use std::process::ExitCode;

/// A portal endpoint and the credentials used for CLI requests.
pub struct Target {
    pub url: String,
    pub token: Option<String>,
    /// Dev servers only: act as this user (`x-seikika-user`).
    pub as_user: Option<String>,
}

impl Target {
    pub(crate) fn request(&self, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let rb = match &self.token {
            Some(t) => rb.bearer_auth(t),
            None => rb,
        };
        match &self.as_user {
            Some(u) => rb.header("x-seikika-user", u),
            None => rb,
        }
    }

    /// The JSON answer to a request, or the portal's reason for refusing it.
    #[cfg(feature = "portal")]
    pub(crate) async fn answer(&self, request: reqwest::RequestBuilder) -> Result<Value, String> {
        let response = self.request(request).send().await;
        let response = response.map_err(|e| format!("{}: {e}", self.url))?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or_default();
        if status.is_success() {
            return Ok(body);
        }
        let detail = body["detail"].as_str().unwrap_or("no reason given");
        Err(format!("{status}: {detail}"))
    }
}

/// How often a read is tried while a changed configuration takes over. An instance that still has
/// the old one refuses, and the next request reaches another instance.
const HANDOVER_TRIES: u32 = 5;

/// Call an MCP tool that only reads, or a refresh, and print its result in the requested format.
pub fn tool(target: &Target, name: &str, args: Value, output: &str) -> ExitCode {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let r = match rt.block_on(result(target, name, &args)) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let text = match output {
        "json" => format!(
            "{}\n",
            serde_json::to_string_pretty(&r["structuredContent"]).unwrap_or_default()
        ),
        "yaml" => serde_norway::to_string(&r["structuredContent"]).unwrap_or_default(),
        _ => format!("{}\n", r["content"][0]["text"].as_str().unwrap_or_default()),
    };
    // A reader that stops early (`| head -1`) is not an error: println! would panic on the
    // broken pipe, racing the reader, and fail `set -o pipefail` scripts at random.
    use std::io::Write as _;
    let _ = std::io::stdout().lock().write_all(text.as_bytes());
    if r["isError"] == true {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// The tool's result, or the exit code after saying why there is none.
async fn result(target: &Target, name: &str, args: &Value) -> Result<Value, ExitCode> {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let mut tries = 1;
    loop {
        // A new connection each time, so that a load balancer can choose another instance.
        let request = reqwest::Client::new().post(format!("{}/mcp", target.url));
        let mut v: Value = match target.request(request.json(&body)).send().await {
            Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
            Ok(r) => {
                let status = r.status();
                eprintln!("error: {status} {}", r.text().await.unwrap_or_default());
                return Err(ExitCode::from(if status.as_u16() == 401 { 2 } else { 1 }));
            }
            Err(e) => {
                eprintln!("error: {}: {e}", target.url);
                return Err(ExitCode::from(2));
            }
        };
        let r = v["result"].take();
        let handover =
            r["isError"] == true && r["structuredContent"]["code"] == "snapshot-not-ready";
        if !handover || tries == HANDOVER_TRIES {
            return Ok(r);
        }
        tokio::time::sleep(std::time::Duration::from_millis(500 * u64::from(tries))).await;
        tries += 1;
    }
}

/// `seikika mcp`: a stdio MCP server that forwards each JSON-RPC message to the portal's `/mcp`,
/// for MCP clients that only speak stdio.
pub fn bridge(target: &Target) -> ExitCode {
    use std::io::{BufRead, Write};
    // An operator who explicitly requests an exporter must not silently lose traces.
    #[cfg(not(feature = "portal"))]
    if std::env::var_os("OTEL_EXPORTER_OTLP_ENDPOINT").is_some()
        || std::env::var("SEIKIKA_TELEMETRY").is_ok_and(|mode| {
            matches!(
                mode.to_ascii_lowercase().as_str(),
                "prod" | "production" | "ci"
            )
        })
    {
        return crate::fail(
            "MCP telemetry requires the default Seikika CLI. Install it or remove the explicit telemetry settings.",
        );
    }
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    #[cfg(feature = "portal")]
    let _telemetry = match seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
        mode: None,
        service_name: None,
        prometheus: Some(false),
        log_format: None,
    }) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: telemetry: {e}");
            return ExitCode::from(2);
        }
    };
    let client = reqwest::Client::new();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let resp = rt.block_on(async {
            let rb = target.request(client.post(format!("{}/mcp", target.url)).header("content-type", "application/json").body(line.clone()));
            match rb.send().await {
                Ok(r) if r.status() == 202 => None,
                Ok(r) => Some(r.text().await.unwrap_or_default()),
                Err(e) => {
                    let id = serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("id").cloned()).unwrap_or(Value::Null);
                    Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": e.to_string()}}).to_string())
                }
            }
        });
        if let Some(text) = resp {
            let _ = writeln!(stdout, "{}", text.trim());
            let _ = stdout.flush();
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};

    /// A portal that answers each request with the next of `answers`, and how many it answered.
    fn portal(answers: Vec<Value>) -> (Target, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let serving = std::thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                let _ = stream.read(&mut request).unwrap();
                let body = json!({"jsonrpc": "2.0", "id": 1, "result": answer}).to_string();
                let length = body.len();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}"
                )
                .unwrap();
            }
        });
        let target = Target {
            url,
            token: None,
            as_user: None,
        };
        (target, serving)
    }

    #[tokio::test]
    async fn a_read_waits_while_a_changed_configuration_takes_over() {
        let refused = |code| json!({"isError": true, "structuredContent": {"code": code}});
        let read = json!({"structuredContent": {"id": "service:web"}});
        let (target, serving) = portal(vec![refused("snapshot-not-ready"), read.clone()]);
        assert_eq!(result(&target, "get", &json!({})).await, Ok(read));
        serving.join().unwrap();

        // Any other refusal is final.
        let (target, serving) = portal(vec![refused("not-found")]);
        let answer = result(&target, "get", &json!({})).await;
        assert_eq!(answer, Ok(refused("not-found")));
        serving.join().unwrap();
    }
}
