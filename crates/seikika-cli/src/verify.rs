//! `seikika verify`: whether a deployed portal runs this checkout's policy, and does its work.

use crate::client::Target;
use crate::{Format, fail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// The arguments of `seikika verify`.
#[derive(clap::Args)]
pub struct Options {
    /// The portal directory that was deployed.
    #[arg(default_value = ".")]
    path: PathBuf,
    /// The address of the deployed portal.
    #[arg(long, value_name = "URL")]
    url: String,
    /// Personal access token of an administrator.
    #[arg(long, env = "SEIKIKA_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// Dev servers only: act as this user.
    #[arg(long = "as", env = "SEIKIKA_AS")]
    as_user: Option<String>,
    /// Try again for up to this many seconds until every check passes. A new instance first reads
    /// its sources, and an old one may answer until it has stopped.
    #[arg(long, value_name = "SECONDS", default_value_t = 60)]
    timeout: u64,
    /// Output format: one line for each check, or JSON.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

/// What a check found: good, or the reason it failed.
type Found = Result<String, String>;

/// Check the portal at `--url`. Exits with 1 when a check fails, and with 2 when the checkout
/// itself cannot be read.
pub fn run(o: &Options) -> ExitCode {
    let policy = match Policy::of(&o.path) {
        Ok(policy) => policy,
        Err(e) => return fail(e),
    };
    let target = Target {
        url: o.url.trim_end_matches('/').to_owned(),
        token: o.token.clone(),
        as_user: o.as_user.clone(),
    };
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let checks = rt.block_on(settled(&target, &policy, Duration::from_secs(o.timeout)));
    let ok = checks.iter().all(|(_, found)| found.is_ok());
    match o.format {
        Format::Json => println!("{:#}", report(&target.url, ok, &checks)),
        Format::Text => print!("{}", text(&checks)),
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn report(url: &str, ok: bool, checks: &[(&str, Found)]) -> Value {
    let checks = checks.iter().map(|(name, found)| {
        let (Ok(detail) | Err(detail)) = found;
        json!({"name": name, "ok": found.is_ok(), "detail": detail})
    });
    json!({"url": url, "ok": ok, "checks": checks.collect::<Vec<_>>()})
}

fn text(checks: &[(&str, Found)]) -> String {
    let line = |(name, found): &(&str, Found)| match found {
        Ok(detail) => format!("ok    {name:<11} {detail}\n"),
        Err(why) => format!("FAIL  {name:<11} {why}\n"),
    };
    checks.iter().map(line).collect()
}

/// The digests by which a portal names the policy of this checkout.
struct Policy {
    /// The manifest and the access model.
    whole: String,
    /// The manifest alone, which a portal without OpenFGA serves.
    unguarded: Option<String>,
}

impl Policy {
    fn of(path: &Path) -> Result<Self, String> {
        let source = seikika_model::load::load(path).map_err(|e| e.to_string())?;
        let manifest = crate::portal::manifest_from(&source)?;
        let declared = source.declared();
        let digest = |model| seikika_api::state::policy_hash(&declared, model);
        let Some(authz) = &manifest.authz else {
            return Ok(Self {
                whole: digest(None),
                unguarded: None,
            });
        };
        let dsl = std::fs::read_to_string(source.root.join(&authz.model))
            .map_err(|e| format!("{}: {e}", authz.model))?;
        let model = seikika_authz::fga_dsl::to_json(&dsl)?;
        Ok(Self {
            whole: digest(Some(&model)),
            unguarded: Some(digest(None)),
        })
    }

    fn check(&self, snapshot: &Value) -> Found {
        let running = snapshot["manifest_hash"].as_str().unwrap_or("none");
        if running == self.whole {
            return Ok(format!("runs this manifest and access model ({running})"));
        }
        if self.unguarded.as_deref() == Some(running) {
            return Err("runs this manifest without its access model".into());
        }
        let wanted = &self.whole;
        Err(format!(
            "runs another manifest or access model ({running}, and this checkout is {wanted})"
        ))
    }
}

/// The checks once all pass, or as they were when the time was up.
async fn settled(target: &Target, policy: &Policy, limit: Duration) -> Vec<(&'static str, Found)> {
    let end = Instant::now() + limit;
    let mut said = false;
    loop {
        let checks = all(target, policy).await;
        let failed = checks.iter().find(|(_, found)| found.is_err());
        let Some((name, Err(why))) = failed.filter(|_| Instant::now() < end) else {
            return checks;
        };
        if !said {
            let seconds = limit.as_secs();
            eprintln!("{name}: {why}; trying again for up to {seconds} s");
            said = true;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn all(target: &Target, policy: &Policy) -> Vec<(&'static str, Found)> {
    let ready = get(target, "/readyz").await;
    let up = ready.is_ok();
    let mut checks = vec![("ready", ready.map(|_| "answers".into()))];
    // The rest would only say the same again.
    if !up {
        return checks;
    }
    if target.as_user.is_none() {
        checks.push(("strangers", strangers(target).await));
    }
    let snapshot = get(target, "/v1/snapshot").await;
    let with =
        |check: &dyn Fn(&Value) -> Found| snapshot.as_ref().map_err(Clone::clone).and_then(check);
    checks.push(("policy", with(&|s| policy.check(s))));
    checks.push(("catalog", with(&catalog)));
    let connectors = get(target, "/v1/connectors").await;
    checks.push(("connectors", connectors.and_then(|c| healthy(&c))));
    checks.push(("agents", agents(target).await));
    checks
}

/// A new connection each time, so that a load balancer can choose another instance.
fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("an HTTP client")
}

async fn get(target: &Target, path: &str) -> Result<Value, String> {
    let request = client().get(format!("{}{path}", target.url));
    target.answer(request).await
}

/// Nobody gets in by leaving out the credential, or by claiming a name.
async fn strangers(target: &Target) -> Found {
    let request = client().get(format!("{}/v1/connectors", target.url));
    let answer = request.header("x-seikika-user", "seikika-verify").send();
    let answer = answer.await.map_err(|e| e.to_string())?;
    let status = answer.status();
    let body: Value = answer.json().await.unwrap_or_default();
    if status.is_server_error() {
        return Err(format!("a request without a credential got {status}"));
    }
    // The portal's own 403 is about the person it took the caller for.
    if status.is_success() || (status == 403 && body["code"].is_string()) {
        return Err(
            "a caller without a credential is taken for the user it names; set SEIKIKA_AUTH_MODE"
                .into(),
        );
    }
    Ok(format!(
        "a request without a credential is refused ({status})"
    ))
}

fn catalog(snapshot: &Value) -> Found {
    // Only an administrator is told.
    let Some(entities) = snapshot["entities"].as_u64() else {
        return Err("the credential is not an administrator's".into());
    };
    let count = |name: &str| snapshot[name].as_u64().filter(|n| *n > 0);
    match (count("reading"), count("unreadable")) {
        (_, Some(n)) => Err(format!(
            "{n} connector(s) did not start or never read a source"
        )),
        (Some(n), _) => Err(format!(
            "{n} connector(s) have not finished their first read"
        )),
        _ if entities == 0 => Err("holds no entities".into()),
        _ => Ok(format!("{entities} entities")),
    }
}

/// No connector's latest read failed, lost records that the portal still holds, or was refused.
fn healthy(answer: &Value) -> Found {
    let connectors = answer["connectors"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let mut wrong = Vec::new();
    for c in connectors {
        let name = c["name"].as_str().unwrap_or("unnamed");
        for (kind, read) in c["failed_reads"].as_object().into_iter().flatten() {
            let error = read["error"].as_str().or(read["status"].as_str());
            let error = error.unwrap_or("no reason given");
            wrong.push(format!("{name} could not read {kind}: {error}"));
        }
        for (kind, held) in c["held_removals"].as_object().into_iter().flatten() {
            let missing = &held["missing"];
            wrong.push(format!(
                "{name} no longer reports {missing} {kind} records, which are kept"
            ));
        }
    }
    let refused = answer["confinement"]["refused"].as_array();
    for name in refused.into_iter().flatten().filter_map(Value::as_str) {
        wrong.push(format!(
            "{name} did not start, because it cannot be confined here"
        ));
    }
    if wrong.is_empty() {
        Ok("the latest reads succeeded".into())
    } else {
        Err(wrong.join("; "))
    }
}

async fn agents(target: &Target) -> Found {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let request = client().post(format!("{}/mcp", target.url)).json(&body);
    let answer = target.answer(request).await?;
    match answer["result"]["tools"].as_array().map(Vec::len) {
        Some(n) if n > 0 => Ok(format!("{n} MCP tools")),
        _ => Err("/mcp lists no tools".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalog_is_good_once_it_is_read_and_not_empty() {
        let found = |entities: u64, reading: u64, unreadable: u64| {
            catalog(&json!({"entities": entities, "reading": reading, "unreadable": unreadable}))
        };
        assert_eq!(found(3, 0, 0), Ok("3 entities".into()));
        assert!(found(0, 0, 0).unwrap_err().contains("no entities"));
        assert!(found(3, 1, 0).unwrap_err().contains("first read"));
        assert!(found(3, 0, 1).unwrap_err().contains("did not start"));
        let reader = catalog(&json!({"manifest_hash": "a", "reading": 0}));
        assert!(reader.unwrap_err().contains("not an administrator"));
    }

    #[test]
    fn a_connector_with_a_failed_read_kept_records_or_no_start_is_named() {
        let one = |more: Value| {
            let mut connector = json!({"name": "catalog", "failed_reads": {}, "held_removals": {}});
            connector
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            healthy(&json!({"connectors": [connector], "confinement": {"refused": []}}))
        };
        assert!(one(json!({})).is_ok());
        let failed = one(json!({"failed_reads": {"team": {"error": "no such file"}}}));
        assert_eq!(
            failed.unwrap_err(),
            "catalog could not read team: no such file"
        );
        let failed = one(json!({"failed_reads": {"team": {"error": null, "status": "partial"}}}));
        assert_eq!(failed.unwrap_err(), "catalog could not read team: partial");
        let held = one(json!({"held_removals": {"team": {"missing": 9}}}));
        assert!(
            held.unwrap_err()
                .contains("no longer reports 9 team records")
        );
        let refused = json!({"connectors": [], "confinement": {"refused": ["catalog"]}});
        assert!(
            healthy(&refused)
                .unwrap_err()
                .contains("catalog did not start")
        );
    }

    /// A proxy in front of the portal sends strangers to a page where they sign in.
    #[test]
    fn a_redirect_to_a_sign_in_page_is_a_refusal() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (mut stream, mut asked) = (stream.unwrap(), [0; 2048]);
                let read = stream.read(&mut asked).unwrap();
                let page = asked[..read].starts_with(b"GET /sign-in");
                let head = if page {
                    "200 OK"
                } else {
                    "302 Found\r\nlocation: /sign-in"
                };
                let end = "content-length: 0\r\nconnection: close\r\n\r\n";
                write!(stream, "HTTP/1.1 {head}\r\n{end}").unwrap();
            }
        });
        let target = Target {
            url,
            token: None,
            as_user: None,
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        let found = rt.block_on(strangers(&target));
        assert!(
            found.clone().is_ok_and(|said| said.contains("302")),
            "{found:?}"
        );
    }

    /// A portal that errors on the stranger's request has not shown that it refuses one. The
    /// check must fail, not read the error as a refusal.
    #[test]
    fn a_server_error_to_a_stranger_is_not_a_refusal() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (mut stream, mut asked) = (stream.unwrap(), [0; 2048]);
                let _ = stream.read(&mut asked).unwrap();
                let end = "content-length: 0\r\nconnection: close\r\n\r\n";
                write!(stream, "HTTP/1.1 500 Internal Server Error\r\n{end}").unwrap();
            }
        });
        let target = Target {
            url,
            token: None,
            as_user: None,
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        let found = rt.block_on(strangers(&target));
        assert!(
            found.clone().is_err_and(|why| why.contains("500")),
            "{found:?}"
        );
    }
}
