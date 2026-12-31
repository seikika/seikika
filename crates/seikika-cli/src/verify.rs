//! `seikika verify`: whether a deployed portal runs this checkout's policy, and does its work.

mod sources;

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
    #[arg(
        long,
        value_name = "URL",
        env = "SEIKIKA_URL",
        default_value = "http://127.0.0.1:8080"
    )]
    url: String,
    /// Personal access token of an administrator. With --sources, any token that reads the catalog.
    #[arg(long, env = "SEIKIKA_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// Also run the connectors here, once, and compare every entity and field they give with what
    /// the portal serves. This machine then needs the connectors, and access to their sources.
    #[arg(long)]
    sources: bool,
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

/// The checks in order. `None` for one that this credential may not ask.
type Checks = Vec<(&'static str, Option<Found>)>;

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
    // Before the runtime starts, because reading the sources starts one of its own.
    let declared = match o.sources.then(|| sources::Declared::read(&o.path)) {
        Some(Err(e)) => return fail(e),
        declared => declared.and_then(Result::ok),
    };
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let portal = Portal {
        target,
        policy,
        declared,
    };
    let checks = rt.block_on(settled(&portal, Duration::from_secs(o.timeout)));
    let ok = !checks.iter().any(|(_, found)| failed(found));
    let target = portal.target;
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

fn failed(found: &Option<Found>) -> bool {
    matches!(found, Some(Err(_)))
}

/// What a skipped check says.
const SKIPPED: &str = "not checked: needs the token of an administrator";

fn detail(found: &Option<Found>) -> &str {
    match found {
        Some(Ok(detail) | Err(detail)) => detail,
        None => SKIPPED,
    }
}

fn report(url: &str, ok: bool, checks: &Checks) -> Value {
    let checks = checks.iter().map(|(name, found)| {
        let good = found.as_ref().map(Result::is_ok);
        json!({"name": name, "ok": good, "detail": detail(found)})
    });
    json!({"url": url, "ok": ok, "checks": checks.collect::<Vec<_>>()})
}

fn text(checks: &Checks) -> String {
    let line = |(name, found): &(&str, Option<Found>)| {
        let word = match found {
            Some(Ok(_)) => "ok",
            Some(Err(_)) => "FAIL",
            None => "skip",
        };
        format!("{word:<5} {name:<11} {}\n", detail(found))
    };
    checks.iter().map(line).collect()
}

/// What to check, and against what.
struct Portal {
    target: Target,
    policy: Policy,
    declared: Option<sources::Declared>,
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
async fn settled(portal: &Portal, limit: Duration) -> Checks {
    let end = Instant::now() + limit;
    let mut said = false;
    loop {
        let checks = all(portal).await;
        let wrong = checks.iter().find(|(_, found)| failed(found));
        let Some((name, found)) = wrong.filter(|_| Instant::now() < end) else {
            return checks;
        };
        if !said {
            let (why, seconds) = (detail(found), limit.as_secs());
            eprintln!("{name}: {why}; trying again for up to {seconds} s");
            said = true;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn all(portal: &Portal) -> Checks {
    let target = &portal.target;
    let ready = get(target, "/readyz").await;
    let up = ready.is_ok();
    let mut checks = vec![("ready", Some(ready.map(|_| "answers".into())))];
    // The rest would only say the same again.
    if !up {
        return checks;
    }
    if target.as_user.is_none() {
        checks.push(("strangers", Some(strangers(target).await)));
    }
    let snapshot = get(target, "/v1/snapshot").await;
    let with =
        |check: &dyn Fn(&Value) -> Found| snapshot.as_ref().map_err(Clone::clone).and_then(check);
    checks.push(("policy", Some(with(&|s| portal.policy.check(s)))));
    // The sources say what a reader needs to know. Without them only an administrator can tell.
    let reader =
        portal.declared.is_some() && snapshot.as_ref().is_ok_and(|s| s.get("entities").is_none());
    if let Some(declared) = &portal.declared {
        checks.push(("sources", Some(declared.check(target).await)));
    }
    if reader {
        checks.extend([("catalog", None), ("connectors", None)]);
    } else {
        checks.push(("catalog", Some(with(&catalog))));
        let connectors = get(target, "/v1/connectors").await;
        checks.push(("connectors", Some(connectors.and_then(|c| healthy(&c)))));
    }
    // A token with a scope reads the catalog and not `/mcp`.
    let agents = agents(target).await;
    let limited = reader && agents.as_ref().is_err_and(|why| why.contains("limited to"));
    checks.push(("agents", (!limited).then_some(agents)));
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

/// How somebody without a credential might try to get in: the name of the attempt, and the header.
const ATTEMPTS: [(&str, &str, &str); 7] = [
    ("no token", "accept", "application/json"),
    ("a made-up token", "authorization", "Bearer seikika-verify"),
    ("the name in x-seikika-user", "x-seikika-user", NAME),
    ("the name in x-forwarded-user", "x-forwarded-user", NAME),
    ("the name in x-forwarded-email", "x-forwarded-email", NAME),
    (
        "the name Google's proxy would send",
        "x-goog-authenticated-user-email",
        "accounts.google.com:seikika-verify@example.com",
    ),
    (
        "the name Cloudflare's proxy would send",
        "cf-access-authenticated-user-email",
        NAME,
    ),
];
const NAME: &str = "seikika-verify@example.com";

/// Nobody gets in by leaving out the credential, by inventing one, or by claiming a name.
async fn strangers(target: &Target) -> Found {
    let named = ATTEMPTS.iter().map(|attempt| ("/v1/connectors", attempt));
    let open = ["/v1/entities?limit=1", "/v1/me"].map(|path| (path, &ATTEMPTS[0]));
    let mut published = "";
    for (path, (attempt, header, value)) in named.chain(open) {
        let request = client().get(format!("{}{path}", target.url));
        let answer = request.header(*header, *value).send().await;
        let answer = answer.map_err(|e| e.to_string())?;
        let status = answer.status();
        let body: Value = answer.json().await.unwrap_or_default();
        if status.is_server_error() {
            return Err(format!("{path} with {attempt} got {status}"));
        }
        // The operator chose what a guest may read.
        if status.is_success() && body["viewer"]["method"] == "guest" {
            published = ". Guests read the public catalog";
            continue;
        }
        // The portal's own 403 is about the person it took the caller for.
        if status.is_success() || (status == 403 && body["code"].is_string()) {
            return Err(format!(
                "{path} with {attempt} is answered, so a caller without a credential is taken for \
                 the user it names; set SEIKIKA_AUTH_MODE"
            ));
        }
    }
    let names: Vec<&str> = ATTEMPTS
        .iter()
        .skip(2)
        .map(|(_, header, _)| *header)
        .collect();
    Ok(format!(
        "refuses the API to no token, a made-up token, and a name in {}{published}",
        names.join(", ")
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

    /// What the check says about a portal that gives every request for `path` the answer that
    /// `answer` returns: a status with headers, and a body.
    fn asked(answer: fn(path: &str) -> (&'static str, &'static str)) -> Found {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (mut stream, mut asked) = (stream.unwrap(), [0; 2048]);
                let read = stream.read(&mut asked).unwrap();
                let request = String::from_utf8_lossy(&asked[..read]);
                let (head, body) = answer(request.split(' ').nth(1).unwrap());
                let length = body.len();
                let end = format!("content-length: {length}\r\nconnection: close\r\n\r\n{body}");
                write!(stream, "HTTP/1.1 {head}\r\n{end}").unwrap();
            }
        });
        let target = Target {
            url,
            token: None,
            as_user: None,
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(strangers(&target))
    }

    /// A proxy in front of the portal sends strangers to a page where they sign in.
    #[test]
    fn a_redirect_to_a_sign_in_page_is_a_refusal() {
        let found = asked(|path| match path {
            "/sign-in" => ("200 OK", ""),
            _ => ("302 Found\r\nlocation: /sign-in", ""),
        });
        assert!(found.is_ok(), "{found:?}");
    }

    /// A portal that errors on the stranger's request has not shown that it refuses one.
    #[test]
    fn a_server_error_to_a_stranger_is_not_a_refusal() {
        let found = asked(|_| ("500 Internal Server Error", ""));
        assert!(
            found.clone().is_err_and(|why| why.contains("500")),
            "{found:?}"
        );
    }

    #[test]
    fn a_public_catalog_is_open_to_guests_and_nothing_else_is() {
        let public = asked(|path| match path {
            "/v1/entities?limit=1" => ("200 OK", r#"{"viewer": {"method": "guest"}}"#),
            _ => ("401 Unauthorized", ""),
        });
        assert!(
            public.clone().is_ok_and(|said| said.contains("Guests")),
            "{public:?}"
        );
        let open = asked(|path| match path {
            "/v1/entities?limit=1" => ("200 OK", r#"{"items": []}"#),
            _ => ("401 Unauthorized", ""),
        });
        assert!(open.is_err(), "{open:?}");
    }
}
