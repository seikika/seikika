//! Read Argo CD applications, and sync one as a previewed, verified action.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` carries `url` (the Argo CD API server, required), optional `token`
//! (an Argo CD account token sent as a bearer token; it never appears in a record or message),
//! optional `publicUrl` (the base for the application links in records, `url` if unset), and
//! optional `projects` (only applications in these Argo CD projects are read or synced).
//!
//! Record kinds:
//! - `argocd-application`: one per Argo CD `Application`, `argocd:<namespace>/<name>`. Its sync
//!   and health status, source, destination and last operation. Refresh by `external_ids`, or
//!   resync in full.
//! - `argocd-sync`: one per sync a Seikika run started, `argocd:<namespace>/<name>/sync/<run_id>`.
//!   Its `state` is `pending`, `running`, `succeeded`, `failed` or `cancelled`. Refresh by
//!   `external_ids`; a run tracks it.
//!
//! Action `sync` (preview and cancel supported). The application is `entity.argocdApplication` or
//! `inputs.application`, an `argocd-application` external id; optional inputs are `revision` and
//! `prune` (default `false`). The preview reports a `sync` effect, and a `prune` effect when asked,
//! blocks while another operation runs, and warns about automated sync, pruning and health. The
//! run starts the sync with the run id in the operation's `info`, so a run delivered twice starts
//! one sync, and tracks the `argocd-sync` record until Argo CD finishes. Cancel terminates the
//! sync if it has not ended, found by the command id the run left in the operation's `info`, so
//! it works from a process other than the one that ran it. The connector keeps no state.

mod model;

use model::{APPLICATION, AppRef, SYNC};
use reqwest::{Client, Method, RequestBuilder, StatusCode, Url};
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::time::Duration;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    url: String,
    token: Option<String>,
    public_url: Option<String>,
    #[serde(default)]
    projects: Vec<String>,
}

struct ArgoCd {
    http: Client,
    base: Url,
    public: String,
    token: Option<String>,
    projects: BTreeSet<String>,
}

/// An HTTP failure, with Argo CD's own message when it sent one.
struct Failure {
    status: Option<StatusCode>,
    /// The gRPC code in Argo CD's error body, if the body was one: a proxy's or a wrong path's
    /// 404 is not Argo CD saying an application does not exist.
    code: Option<i64>,
    message: String,
}

impl Failure {
    /// Argo CD's own NotFound: HTTP 404 with gRPC code 5.
    fn not_found(&self) -> bool {
        self.status == Some(StatusCode::NOT_FOUND) && self.code == Some(5)
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure {
            status: None,
            code: None,
            message,
        }
    }
}

impl From<Failure> for String {
    fn from(f: Failure) -> Self {
        f.message
    }
}

fn base_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "url is not a valid URL")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("url must be an http or https URL with a host".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("put credentials in token, not in url".into());
    }
    Ok(url)
}

impl ArgoCd {
    fn new(config: Config) -> Result<Self, String> {
        let base = base_url(&config.url)?;
        let public = match &config.public_url {
            Some(p) => base_url(p)?,
            None => base.clone(),
        };
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "could not initialize HTTP client")?;
        Ok(Self {
            http,
            base,
            public: public.as_str().trim_end_matches('/').to_owned(),
            token: config.token.filter(|t| !t.is_empty()),
            projects: config.projects.into_iter().collect(),
        })
    }

    fn request(&self, method: Method, path: &[&str]) -> Result<RequestBuilder, String> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|_| "invalid Argo CD URL path")?
            .pop_if_empty()
            .extend(path);
        let request = self.http.request(method, url);
        Ok(match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request,
        })
    }

    async fn send(&self, request: RequestBuilder, what: &str) -> Result<Value, Failure> {
        let response = request.send().await.map_err(|e| Failure {
            status: None,
            code: None,
            message: format!(
                "Argo CD {what} request failed: {}",
                if e.is_timeout() {
                    "timed out"
                } else {
                    "could not connect"
                }
            ),
        })?;
        let status = response.status();
        let bytes = response.bytes().await.unwrap_or_default();
        let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if status.is_success() {
            // A proxy or Argo CD's UI answers paths outside the API with a 200 HTML page. Read
            // as no applications, it would close a snapshot and remove every record.
            return if body.is_object() {
                Ok(body)
            } else {
                Err(Failure {
                    status: None,
                    code: None,
                    message: format!(
                        "Argo CD {what} returned HTTP {} without a JSON object; check that url is the Argo CD API server",
                        status.as_u16()
                    ),
                })
            };
        }
        // Argo CD answers with a gRPC-gateway error: {"error", "code", "message"}.
        let said: String = body["message"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(300)
            .collect();
        Err(Failure {
            status: Some(status),
            code: body["code"].as_i64(),
            message: if said.is_empty() {
                format!("Argo CD {what} returned HTTP {}", status.as_u16())
            } else {
                format!("Argo CD {what} returned HTTP {}: {said}", status.as_u16())
            },
        })
    }

    fn in_scope(&self, app: &Value) -> bool {
        self.projects.is_empty()
            || app["spec"]["project"]
                .as_str()
                .is_some_and(|p| self.projects.contains(p))
    }

    /// One application, `None` if Argo CD has no such application or it is outside `projects`.
    async fn get(&self, r: &AppRef) -> Result<Option<Value>, Failure> {
        let request = self
            .request(Method::GET, &["api", "v1", "applications", &r.name])?
            .query(&[("appNamespace", r.namespace.as_str())]);
        match self.send(request, "application").await {
            Ok(app) if AppRef::of(&app).as_ref() == Some(r) => {
                Ok(self.in_scope(&app).then_some(app))
            }
            Ok(_) => Err(Failure {
                status: None,
                code: None,
                message: "Argo CD returned a different application".into(),
            }),
            Err(f) if f.not_found() => Ok(None),
            // Argo CD answers `permission denied` for an application that does not exist, so that
            // a token cannot learn which names exist. A list filtered by name tells them apart.
            Err(f) if f.status == Some(StatusCode::FORBIDDEN) => self.exists(r, f).await,
            Err(f) => Err(f),
        }
    }

    /// After a `permission denied` for `r`: `None` if the list does not have it either, as a
    /// resync would not; `denied` if the token may list it but not read it. Argo CD's list hides
    /// what the token may not `get`, so a revoked permission also reads as `None`, as it would in a
    /// resync.
    async fn exists(&self, r: &AppRef, denied: Failure) -> Result<Option<Value>, Failure> {
        let request = self
            .request(Method::GET, &["api", "v1", "applications"])?
            .query(&[
                ("name", r.name.as_str()),
                ("appNamespace", r.namespace.as_str()),
            ]);
        match self.send(request, "application list").await {
            Err(f) if f.not_found() => Ok(None),
            Ok(body) => {
                let listed = items(&body)?
                    .iter()
                    .any(|a| AppRef::of(a).as_ref() == Some(r));
                if listed { Err(denied) } else { Ok(None) }
            }
            Err(f) => Err(f),
        }
    }

    async fn list(&self) -> Result<Vec<Value>, String> {
        let mut request = self.request(Method::GET, &["api", "v1", "applications"])?;
        for p in &self.projects {
            request = request.query(&[("projects", p)]);
        }
        let body = self.send(request, "application list").await?;
        Ok(items(&body)?
            .iter()
            .filter(|a| self.in_scope(a))
            .cloned()
            .collect())
    }

    /// The application, read again after Argo CD refused a sync or a terminate.
    async fn reread(&self, r: &AppRef) -> Result<Value, String> {
        self.get(r)
            .await?
            .ok_or_else(|| format!("Argo CD has no application {}", r.external_id()))
    }

    async fn refresh(&self, kind: &str, ids: &[Value], out: &mut Out) -> Result<(), String> {
        for id in ids {
            let id = id.as_str().ok_or("external_ids must be strings")?;
            let (r, run) = match kind {
                APPLICATION => match AppRef::parse(id) {
                    Some(r) => (r, None),
                    None => {
                        out.not_found(kind, id);
                        continue;
                    }
                },
                _ => match model::parse_sync_id(id) {
                    Some((r, run)) => (r, Some(run)),
                    None => {
                        out.not_found(kind, id);
                        continue;
                    }
                },
            };
            match self.get(&r).await {
                Ok(Some(app)) => match run {
                    None => out.record(kind, id, model::application(&app, Some(&self.public))),
                    Some(run) => match model::sync_state(&app, &run) {
                        Some(data) => out.record(kind, id, data),
                        None => out.not_found(kind, id),
                    },
                },
                Ok(None) => out.not_found(kind, id),
                Err(f) => out.error("source", &f.message, Some(id)),
            }
        }
        Ok(())
    }

    async fn resync(&self, out: &mut Out) -> Result<(), String> {
        let apps = self.list().await?;
        for app in &apps {
            if let Some(r) = AppRef::of(app) {
                out.record(
                    APPLICATION,
                    &r.external_id(),
                    model::application(app, Some(&self.public)),
                );
            } else {
                out.error(
                    "source",
                    "Argo CD listed an application without a valid name and namespace",
                    None,
                );
            }
        }
        // Only a whole list closes the snapshot: a skipped application would be deleted.
        if apps.iter().all(|a| AppRef::of(a).is_some()) {
            out.snapshot_complete(APPLICATION);
        }
        Ok(())
    }

    /// The application an action names, and why it cannot be found.
    fn target(command: &Value) -> Result<AppRef, String> {
        let from_entity = command["entity"]["argocdApplication"].as_str();
        let from_inputs = command["inputs"]["application"].as_str();
        let id = match (from_entity, from_inputs) {
            (Some(e), Some(i)) if e != i => {
                return Err(format!(
                    "inputs.application {i} is not this entity's application {e}"
                ));
            }
            (Some(id), _) | (None, Some(id)) => id,
            (None, None) => {
                return Err(
                    "no application: map entity.argocdApplication or pass inputs.application"
                        .into(),
                );
            }
        };
        AppRef::parse(id).ok_or_else(|| format!("{id} is not an argocd-application id"))
    }

    async fn preview(&self, command: &Value, out: &mut Out) -> Result<(), String> {
        let r = match Self::target(command) {
            Ok(r) => r,
            Err(why) => {
                out.blocker(&why);
                return Ok(());
            }
        };
        let revision = command["inputs"]["revision"]
            .as_str()
            .filter(|s| !s.is_empty());
        let prune = command["inputs"]["prune"] == true;
        let Some(app) = self.get(&r).await? else {
            out.blocker(&format!("Argo CD has no application {}", r.external_id()));
            return Ok(());
        };
        let p = model::preview(&app, revision, prune);
        for e in p.effects {
            out.effect(e);
        }
        for w in &p.warnings {
            out.warning(w);
        }
        for b in &p.blockers {
            out.blocker(b);
        }
        out.plan(p.plan);
        Ok(())
    }

    async fn run(&self, command: &Value, out: &mut Out) -> Result<(), String> {
        let run_id = command["run_id"].as_str().unwrap_or("");
        if !model::valid_run_id(run_id) {
            return Err(format!(
                "run_id {run_id:?} is not 1–128 letters, digits, `_`, `-` or `.`"
            ));
        }
        // The run does what was previewed: the plan, which Seikika bound to the confirmation.
        let plan = &command["plan"];
        let (r, revision, prune) = if plan.is_object() {
            let r = plan["application"]
                .as_str()
                .and_then(AppRef::parse)
                .ok_or("the plan names no application")?;
            (
                r,
                plan["revision"].as_str().map(str::to_owned),
                plan["prune"] == true,
            )
        } else {
            (
                Self::target(command)?,
                command["inputs"]["revision"].as_str().map(str::to_owned),
                command["inputs"]["prune"] == true,
            )
        };
        let needed = model::effects(&r, prune);
        let confirmed = command["confirmed_effects"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        model::confirmed(&needed, &confirmed)?;
        let app = self
            .get(&r)
            .await?
            .ok_or_else(|| format!("Argo CD has no application {}", r.external_id()))?;
        let tracked = model::sync_id(&r, run_id);
        // A run delivered again finds its own sync and starts no second one.
        let data = match model::sync_state(&app, run_id) {
            Some(data) => data,
            None => {
                if let Some(why) = model::busy(&app) {
                    return Err(format!("{why}; the sync was not started"));
                }
                let mut infos = vec![json!({"name": model::RUN_INFO, "value": run_id})];
                // Seikika cancels a tracked run by this command's id, perhaps from another
                // process: Argo CD keeps it with the operation.
                if let Some(c) = command["command_id"].as_str() {
                    infos.push(json!({"name": model::COMMAND_INFO, "value": c}));
                }
                if let Some(p) = command["identity"]["principal"].as_str() {
                    infos.push(json!({"name": "seikika-principal", "value": p}));
                }
                let mut body = json!({"name": r.name, "appNamespace": r.namespace,
                                      "prune": prune, "infos": infos});
                if let Some(rev) = &revision {
                    body["revision"] = json!(rev);
                }
                let request = self
                    .request(
                        Method::POST,
                        &["api", "v1", "applications", &r.name, "sync"],
                    )?
                    .json(&body);
                let started = match self.send(request, "sync").await {
                    Ok(started) => started,
                    // Another delivery of this run may have started the sync since the read:
                    // Argo CD then refuses this one as "another operation is already in progress".
                    Err(f) if f.status == Some(StatusCode::BAD_REQUEST) => {
                        let again = self.reread(&r).await?;
                        if model::sync_state(&again, run_id).is_none() {
                            return Err(f.into());
                        }
                        again
                    }
                    Err(f) => return Err(f.into()),
                };
                model::sync_state(&started, run_id)
                    .ok_or("Argo CD accepted the sync but its operation does not name this run")?
            }
        };
        for e in needed {
            out.effect(e);
        }
        out.external(
            &r.external_id(),
            Some(&format!(
                "{}/applications/{}/{}",
                self.public, r.namespace, r.name
            )),
        );
        out.output("application", json!(r.external_id()));
        out.record(SYNC, &tracked, data);
        out.tracks(SYNC, &tracked);
        Ok(())
    }

    /// Terminates the sync that the run delivered as command `target` started, if it has not
    /// ended. It finds the application by the command id Argo CD kept with the operation, so it
    /// needs no memory of the run.
    async fn cancel(&self, command: &Value, out: &mut Out) -> Result<(), String> {
        let target = command["target"].as_str().unwrap_or("");
        let apps = self.list().await?;
        let Some(app) = apps.iter().find(|a| model::started_by(a, target)) else {
            out.log(
                "info",
                &format!("no sync started by {target} is waiting or running"),
            );
            return Ok(());
        };
        let r = AppRef::of(app).ok_or("Argo CD listed an application without a name")?;
        // The run id of the operation this command started, not of an earlier one Argo CD still
        // reports while this one waits.
        let op = if model::info(&app["operation"], model::COMMAND_INFO) == Some(target) {
            &app["operation"]
        } else {
            &app["status"]["operationState"]["operation"]
        };
        let run_id = model::info(op, model::RUN_INFO).unwrap_or("").to_owned();
        let state = |app: &Value| {
            model::sync_state(app, &run_id)
                .and_then(|s| s["state"].as_str().map(str::to_owned))
                .unwrap_or_default()
        };
        let mut app = app.clone();
        // Argo CD terminates by marking the current operation state: before the controller starts
        // this sync, that is the previous operation's. Wait for this one to start.
        for _ in 0..PENDING_POLLS {
            if state(&app) != "pending" {
                break;
            }
            tokio::time::sleep(PENDING_POLL).await;
            app = self.reread(&r).await?;
        }
        match state(&app).as_str() {
            "pending" => {
                return Err(format!(
                    "the sync of {} has not started yet; cancel again",
                    r.external_id()
                ));
            }
            "running" => {}
            _ => {
                out.log("info", "the sync had already ended");
                return Ok(());
            }
        }
        // Argo CD has no conditional terminate: if this sync ends and another operation starts
        // between the read above and this call, Argo CD terminates that one instead.
        let request = self
            .request(
                Method::DELETE,
                &["api", "v1", "applications", &r.name, "operation"],
            )?
            .query(&[("appNamespace", r.namespace.as_str())]);
        match self.send(request, "terminate").await {
            Ok(_) => out.log(
                "info",
                &format!("terminated the sync of {}", r.external_id()),
            ),
            // It ended between the read and the terminate: "No operation is in progress".
            Err(f) if f.status == Some(StatusCode::BAD_REQUEST) => {
                if matches!(
                    state(&self.reread(&r).await?).as_str(),
                    "pending" | "running"
                ) {
                    return Err(f.into());
                }
                out.log("info", "the sync had already ended");
            }
            Err(f) => return Err(f.into()),
        }
        Ok(())
    }
}

/// How often, and how many times, `cancel` reads an application whose sync has not started.
const PENDING_POLL: std::time::Duration = std::time::Duration::from_millis(500);
const PENDING_POLLS: usize = 20;

/// The `items` of an application list. Argo CD sends an empty list as `"items": null`; a body
/// without the key is not a list.
fn items(body: &Value) -> Result<Vec<Value>, Failure> {
    match body.get("items") {
        Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(items)) => Ok(items.clone()),
        _ => Err(Failure {
            status: None,
            code: None,
            message: "Argo CD application list has no items".into(),
        }),
    }
}

impl Source for ArgoCd {
    fn name(&self) -> &str {
        "argocd"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        json!({
            "refresh": {APPLICATION: ["external_ids"], SYNC: ["external_ids"]},
            "resync": [APPLICATION],
            "actions": {"sync": {"preview": true, "cancel": true}},
        })
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        match (command["command"].as_str(), command["kind"].as_str()) {
            (Some("refresh"), Some(kind @ (APPLICATION | SYNC))) => {
                let ids = command["external_ids"]
                    .as_array()
                    .ok_or("only external_ids refreshes are supported")?;
                self.refresh(kind, ids, out).await
            }
            (Some("resync"), _) => {
                let kinds = command["kinds"].as_array().ok_or("kinds required")?;
                if kinds.iter().any(|k| k != APPLICATION) {
                    return Err(format!("only {APPLICATION} can be resynced"));
                }
                self.resync(out).await
            }
            (Some(c @ ("preview" | "run")), _) if command["action"] != "sync" => Err(format!(
                "no action {} to {c}: argocd offers sync",
                command["action"]
            )),
            (Some("preview"), _) => self.preview(command, out).await,
            (Some("run"), _) => self.run(command, out).await,
            (Some("cancel"), _) => self.cancel(command, out).await,
            _ => Err("unsupported command or kind".into()),
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into());
    let result = serde_json::from_str(&config)
        .map_err(|e: serde_json::Error| {
            // Field errors name the field; type errors can quote a value, such as a token.
            let said = e.to_string();
            if said.starts_with("unknown field") || said.starts_with("missing field") {
                format!("invalid SEIKIKA_CONNECTOR_CONFIG for Argo CD: {said}")
            } else {
                format!(
                    "invalid SEIKIKA_CONNECTOR_CONFIG for Argo CD at line {} column {}",
                    e.line(),
                    e.column()
                )
            }
        })
        .and_then(ArgoCd::new);
    match result {
        Ok(source) => run_stdio(source).await,
        Err(error) => {
            eprintln!("seikika-connector-argocd: {error}");
            std::process::exit(2);
        }
    }
}
