//! What the connector reads from an Argo CD `Application`: external ids, record data, the state of
//! a sync a run started, and the preview of a sync. No I/O: the HTTP client lives in `main.rs`.

use serde_json::{Value, json};

/// The application kind: one record per Argo CD `Application`.
pub const APPLICATION: &str = "argocd-application";
/// The sync kind: one record per sync a run started, tracked until it ends.
pub const SYNC: &str = "argocd-sync";
/// The operation `info` entry that names the Seikika run that started a sync.
pub const RUN_INFO: &str = "seikika-run-id";
/// The operation `info` entry that names the command that delivered the run, which a `cancel`
/// names as its `target`.
pub const COMMAND_INFO: &str = "seikika-command-id";
/// How Argo CD ends an operation it was told to terminate.
const TERMINATED: &str = "Operation terminated";

/// An application's namespace and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppRef {
    pub namespace: String,
    pub name: String,
}

impl AppRef {
    /// `argocd:<namespace>/<name>`.
    pub fn external_id(&self) -> String {
        format!("argocd:{}/{}", self.namespace, self.name)
    }

    /// Parses `argocd:<namespace>/<name>`; `None` for anything else.
    pub fn parse(id: &str) -> Option<Self> {
        let (namespace, name) = id.strip_prefix("argocd:")?.split_once('/')?;
        (dns_label(namespace) && dns_subdomain(name)).then(|| Self {
            namespace: namespace.into(),
            name: name.into(),
        })
    }

    /// The application `app` describes, from its metadata.
    pub fn of(app: &Value) -> Option<Self> {
        let m = &app["metadata"];
        let name = m["name"].as_str()?;
        let namespace = m["namespace"].as_str()?;
        (dns_label(namespace) && dns_subdomain(name)).then(|| Self {
            namespace: namespace.into(),
            name: name.into(),
        })
    }
}

/// `argocd:<namespace>/<name>/sync/<run_id>`.
pub fn sync_id(app: &AppRef, run_id: &str) -> String {
    format!("{}/sync/{run_id}", app.external_id())
}

/// Parses a sync's external id into its application and run id.
pub fn parse_sync_id(id: &str) -> Option<(AppRef, String)> {
    let (app, run) = id.split_once("/sync/")?;
    let app = AppRef::parse(app)?;
    valid_run_id(run).then(|| (app, run.to_owned()))
}

/// A run id the connector puts in an external id and an operation's `info`.
pub fn valid_run_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// A Kubernetes namespace: an RFC 1123 label.
fn dns_label(s: &str) -> bool {
    (1..=63).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

/// A Kubernetes object name: an RFC 1123 subdomain.
fn dns_subdomain(s: &str) -> bool {
    (1..=253).contains(&s.len()) && s.split('.').all(dns_label)
}

fn text(v: &Value) -> Value {
    v.as_str().map_or(Value::Null, |s| json!(s))
}

/// Whether Argo CD syncs the application on its own. Argo CD 3 can keep the policy and turn it
/// off with `enabled: false`; Argo CD 2 has no `enabled`.
fn automated(app: &Value) -> Option<&Value> {
    let a = &app["spec"]["syncPolicy"]["automated"];
    (a.is_object() && a["enabled"] != false).then_some(a)
}

/// The value of `info` entry `name` in an operation.
pub fn info<'a>(operation: &'a Value, name: &str) -> Option<&'a str> {
    operation["info"]
        .as_array()?
        .iter()
        .find(|i| i["name"] == name)?["value"]
        .as_str()
}

fn count(resources: &Value, keep: impl Fn(&Value) -> bool) -> usize {
    resources
        .as_array()
        .map_or(0, |r| r.iter().filter(|x| keep(x)).count())
}

/// The record data for an application. It leaves out times Argo CD changes on every reconcile,
/// such as `reconciledAt`, so reading an unchanged application twice gives the same data.
pub fn application(app: &Value, ui: Option<&str>) -> Value {
    let spec = &app["spec"];
    let status = &app["status"];
    let source = if spec["source"].is_object() {
        &spec["source"]
    } else {
        &spec["sources"][0]
    };
    let auto = automated(app);
    let op = &status["operationState"];
    let operation = if op.is_object() {
        json!({
            "phase": text(&op["phase"]),
            "message": text(&op["message"]),
            "startedAt": text(&op["startedAt"]),
            "finishedAt": text(&op["finishedAt"]),
            "revision": text(&op["syncResult"]["revision"]),
            "initiatedBy": text(&op["operation"]["initiatedBy"]["username"]),
            "automated": op["operation"]["initiatedBy"]["automated"] == true,
            "runId": info(&op["operation"], RUN_INFO),
        })
    } else {
        Value::Null
    };
    let resources = &status["resources"];
    let r = AppRef::of(app);
    json!({
        "name": app["metadata"]["name"],
        "namespace": app["metadata"]["namespace"],
        "project": text(&spec["project"]),
        "url": match (ui, &r) {
            (Some(base), Some(r)) => json!(format!("{}/applications/{}/{}", base.trim_end_matches('/'), r.namespace, r.name)),
            _ => Value::Null,
        },
        "labels": app["metadata"]["labels"].as_object().map_or(json!({}), |l| json!(l)),
        "source": {
            "repoURL": text(&source["repoURL"]),
            "path": text(&source["path"]),
            "chart": text(&source["chart"]),
            "targetRevision": text(&source["targetRevision"]),
        },
        "sources": spec["sources"].as_array().map_or(usize::from(spec["source"].is_object()), Vec::len),
        "destination": {
            "server": text(&spec["destination"]["server"]),
            "name": text(&spec["destination"]["name"]),
            "namespace": text(&spec["destination"]["namespace"]),
        },
        "syncStatus": text(&status["sync"]["status"]),
        "syncRevision": text(&status["sync"]["revision"]),
        "healthStatus": text(&status["health"]["status"]),
        "healthMessage": text(&status["health"]["message"]),
        "autoSync": auto.is_some(),
        "autoPrune": auto.is_some_and(|a| a["prune"] == true),
        "selfHeal": auto.is_some_and(|a| a["selfHeal"] == true),
        "operationPending": app["operation"].is_object(),
        "operation": operation,
        "outOfSyncResources": count(resources, |x| x["status"] == "OutOfSync"),
        "unhealthyResources": count(resources, |x| {
            x["health"]["status"].as_str().is_some_and(|h| h != "Healthy")
        }),
        "prunableResources": count(resources, |x| x["requiresPruning"] == true),
    })
}

/// Whether `app`'s current or waiting operation was delivered by command `command_id`.
pub fn started_by(app: &Value, command_id: &str) -> bool {
    info(&app["operation"], COMMAND_INFO) == Some(command_id)
        || info(&app["status"]["operationState"]["operation"], COMMAND_INFO) == Some(command_id)
}

/// Whether an operation is running or waiting to start, whoever started it.
pub fn busy(app: &Value) -> Option<String> {
    if app["operation"].is_object() {
        return Some("an operation is waiting to start".into());
    }
    match app["status"]["operationState"]["phase"].as_str() {
        Some(p @ ("Running" | "Terminating")) => {
            Some(format!("an operation is {}", p.to_lowercase()))
        }
        _ => None,
    }
}

/// Where a sync started by `run_id` stands: `None` if `app` shows no trace of it, because it has
/// not been asked for or a later operation replaced it. A terminated sync is `cancelled`.
pub fn sync_state(app: &Value, run_id: &str) -> Option<Value> {
    let r = AppRef::of(app)?;
    let base = json!({"application": r.external_id(), "runId": run_id});
    let op = &app["status"]["operationState"];
    let mut data = if info(&op["operation"], RUN_INFO) == Some(run_id) {
        let phase = op["phase"].as_str().unwrap_or("");
        let terminated = op["message"]
            .as_str()
            .is_some_and(|m| m.starts_with(TERMINATED));
        let state = match phase {
            "Succeeded" => "succeeded",
            "Failed" | "Error" if terminated => "cancelled",
            "Failed" | "Error" => "failed",
            _ => "running",
        };
        let mut d = json!({
            "state": state, "phase": phase, "message": text(&op["message"]),
            "revision": text(&op["syncResult"]["revision"]),
            "startedAt": text(&op["startedAt"]), "finishedAt": text(&op["finishedAt"]),
        });
        match state {
            "succeeded" => d["outputs"] = json!({"revision": text(&op["syncResult"]["revision"])}),
            "failed" | "cancelled" => d["error"] = text(&op["message"]),
            _ => {}
        }
        d
    } else if info(&app["operation"], RUN_INFO) == Some(run_id) {
        json!({"state": "pending", "phase": Value::Null, "message": Value::Null, "revision": Value::Null,
               "startedAt": Value::Null, "finishedAt": Value::Null})
    } else {
        return None;
    };
    data.as_object_mut()?.extend(base.as_object()?.clone());
    Some(data)
}

/// What a sync of `app` would do, as the preview reports it.
#[derive(Debug, Default, PartialEq)]
pub struct Preview {
    pub effects: Vec<Value>,
    pub warnings: Vec<String>,
    pub blockers: Vec<String>,
    pub plan: Value,
}

/// The effects a sync with `prune` reports and a run requires confirmed: an `update` of the
/// application and, with `prune`, a `delete` of the resources it no longer manages. A run is
/// checked against them by resource and operation, so `before` and `after` only inform.
pub fn effects(app: &AppRef, prune: bool) -> Vec<Value> {
    let mut e = vec![json!({"resource": app.external_id(), "operation": "update",
                            "detail": "sync the live resources to the target revision"})];
    if prune {
        e.push(
            json!({"resource": format!("{}/pruned", app.external_id()), "operation": "delete",
                      "detail": "prune resources the application no longer manages"}),
        );
    }
    e
}

/// The preview of a sync of `app` to `revision` (the application's own target if `None`).
pub fn preview(app: &Value, revision: Option<&str>, prune: bool) -> Preview {
    let Some(r) = AppRef::of(app) else {
        return Preview {
            blockers: vec!["Argo CD returned an application without a name and namespace".into()],
            ..Preview::default()
        };
    };
    let data = application(app, None);
    let mut effects = effects(&r, prune);
    effects[0]["before"] =
        json!({"syncStatus": data["syncStatus"], "revision": data["syncRevision"]});
    effects[0]["after"] = json!({"syncStatus": "Synced",
                                 "revision": revision.map_or_else(|| data["source"]["targetRevision"].clone(), |r| json!(r))});
    if let Some(e) = effects.get_mut(1) {
        e["detail"] = json!(format!(
            "prune {} resource(s) the application no longer manages",
            data["prunableResources"]
        ));
    }
    let mut p = Preview {
        effects,
        plan: json!({"application": r.external_id(), "revision": revision, "prune": prune}),
        ..Preview::default()
    };
    if let Some(why) = busy(app) {
        p.blockers
            .push(format!("{why}; wait for it or terminate it in Argo CD"));
    }
    if data["autoSync"] == true {
        p.warnings
            .push("automated sync is on: Argo CD also syncs this application on its own".into());
    }
    if data["syncStatus"] == "Synced" && revision.is_none() {
        p.warnings.push(format!(
            "already Synced at {}: the sync applies the same manifests again",
            data["syncRevision"]
                .as_str()
                .unwrap_or("an unknown revision")
        ));
    }
    let prunable = data["prunableResources"].as_u64().unwrap_or(0);
    if prune && prunable > 0 {
        p.warnings.push(format!(
            "prune deletes {prunable} resource(s) Argo CD no longer manages"
        ));
    } else if !prune && prunable > 0 {
        p.warnings.push(format!(
            "{prunable} resource(s) need pruning; without prune they stay"
        ));
    }
    if let Some(h @ ("Degraded" | "Missing")) = data["healthStatus"].as_str() {
        p.warnings
            .push(format!("the application is {h} before the sync"));
    }
    p
}

/// Whether `confirmed` holds every effect in `needed`, by resource and operation.
pub fn confirmed(needed: &[Value], confirmed: &[Value]) -> Result<(), String> {
    let missing: Vec<String> = needed
        .iter()
        .filter(|n| {
            !confirmed
                .iter()
                .any(|c| c["resource"] == n["resource"] && c["operation"] == n["operation"])
        })
        .map(|n| {
            format!(
                "{} {}",
                n["operation"].as_str().unwrap_or(""),
                n["resource"].as_str().unwrap_or("")
            )
        })
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("not confirmed: {}", missing.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(status: Value) -> Value {
        json!({
            "metadata": {"name": "guestbook", "namespace": "argocd", "labels": {"team": "web"}},
            "spec": {"project": "default",
                     "source": {"repoURL": "https://git.example/apps.git", "path": "guestbook", "targetRevision": "HEAD"},
                     "destination": {"server": "https://kubernetes.default.svc", "namespace": "guestbook"}},
            "status": status,
        })
    }

    fn op(phase: &str, run: &str) -> Value {
        json!({"phase": phase, "message": "m", "startedAt": "2026-12-05T10:00:00Z",
               "syncResult": {"revision": "abc"},
               "operation": {"info": [{"name": RUN_INFO, "value": run}], "initiatedBy": {"username": "seikika"}}})
    }

    #[test]
    fn ids_round_trip_and_refuse_what_kubernetes_cannot_name() {
        let r = AppRef {
            namespace: "argocd".into(),
            name: "guestbook.v2".into(),
        };
        assert_eq!(AppRef::parse(&r.external_id()), Some(r.clone()));
        let s = sync_id(&r, "run_01-a.b");
        assert_eq!(parse_sync_id(&s), Some((r, "run_01-a.b".into())));
        for bad in [
            "argocd:Argocd/app",
            "argocd:ns/",
            "argocd:/app",
            "argocd:ns/a/b",
            "github:ns/app",
            "argocd:ns/-app",
            "argocd:ns/app/sync/",
            "argocd:ns/app/sync/a b",
        ] {
            assert!(
                AppRef::parse(bad).is_none() && parse_sync_id(bad).is_none(),
                "{bad}"
            );
        }
        assert!(!valid_run_id(&"a".repeat(129)));
    }

    #[test]
    fn application_data_ignores_reconcile_times() {
        let mut a = app(json!({"sync": {"status": "Synced", "revision": "abc"},
                               "health": {"status": "Healthy"}, "reconciledAt": "2026-12-05T10:00:00Z",
                               "resources": [{"status": "OutOfSync", "health": {"status": "Degraded"}},
                                             {"status": "Synced", "requiresPruning": true}]}));
        let first = application(&a, Some("https://cd.example/"));
        a["status"]["reconciledAt"] = json!("2026-12-05T10:03:00Z");
        assert_eq!(application(&a, Some("https://cd.example/")), first);
        assert_eq!(
            first["url"],
            "https://cd.example/applications/argocd/guestbook"
        );
        assert_eq!(first["outOfSyncResources"], 1);
        assert_eq!(first["unhealthyResources"], 1);
        assert_eq!(first["prunableResources"], 1);
        assert_eq!(first["operation"], Value::Null);
        assert_eq!(first["sources"], 1);
    }

    #[test]
    fn automated_sync_follows_argo_cd_2_and_3() {
        let mut a = app(json!({}));
        assert_eq!(application(&a, None)["autoSync"], false);
        a["spec"]["syncPolicy"] = json!({"automated": {"prune": true}});
        assert_eq!(application(&a, None)["autoPrune"], true);
        a["spec"]["syncPolicy"]["automated"]["enabled"] = json!(false);
        assert_eq!(
            application(&a, None)["autoSync"],
            false,
            "Argo CD 3 can keep a disabled policy"
        );
    }

    #[test]
    fn a_sync_is_pending_then_running_then_ends() {
        let mut a = app(json!({"operationState": op("Succeeded", "run_old")}));
        assert_eq!(sync_state(&a, "run_new"), None, "an older sync is not ours");
        a["operation"] = json!({"info": [{"name": RUN_INFO, "value": "run_new"}]});
        assert_eq!(sync_state(&a, "run_new").unwrap()["state"], "pending");
        a["status"]["operationState"] = op("Running", "run_new");
        assert_eq!(sync_state(&a, "run_new").unwrap()["state"], "running");
        a["status"]["operationState"] = op("Succeeded", "run_new");
        let done = sync_state(&a, "run_new").unwrap();
        assert_eq!(
            (done["state"].as_str(), done["outputs"]["revision"].as_str()),
            (Some("succeeded"), Some("abc"))
        );
        assert_eq!(done["application"], "argocd:argocd/guestbook");
        a["status"]["operationState"] = op("Failed", "run_new");
        assert_eq!(sync_state(&a, "run_new").unwrap()["state"], "failed");
        a["status"]["operationState"]["message"] = json!("Operation terminated");
        assert_eq!(sync_state(&a, "run_new").unwrap()["state"], "cancelled");
        a["status"]["operationState"] = op("Error", "run_new");
        assert!(!started_by(&a, "cmd_1"));
        a["status"]["operationState"]["operation"]["info"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": COMMAND_INFO, "value": "cmd_1"}));
        assert!(started_by(&a, "cmd_1") && !started_by(&a, "cmd_2"));
        assert_eq!(sync_state(&a, "run_new").unwrap()["error"], "m");
    }

    #[test]
    fn preview_blocks_a_busy_application_and_warns_what_a_sync_changes() {
        let mut a = app(json!({"sync": {"status": "Synced", "revision": "abc"},
                               "health": {"status": "Degraded"},
                               "resources": [{"requiresPruning": true}]}));
        a["spec"]["syncPolicy"] = json!({"automated": {}});
        let p = preview(&a, None, true);
        assert!(p.blockers.is_empty());
        assert_eq!(p.effects.len(), 2);
        assert_eq!(
            p.plan,
            json!({"application": "argocd:argocd/guestbook", "revision": null, "prune": true})
        );
        assert_eq!(p.warnings.len(), 4, "{:?}", p.warnings);
        a["status"]["operationState"] = op("Running", "someone");
        assert_eq!(preview(&a, None, false).blockers.len(), 1);
        a["status"]["operationState"] = op("Succeeded", "someone");
        a["operation"] = json!({"sync": {}});
        assert_eq!(preview(&a, Some("v2"), false).blockers.len(), 1);
    }

    /// An Application from a real Argo CD v2.6.15 after a pruning sync a Seikika run started
    /// (the 2026-12-05 Argo CD entry in docs/research-log/): the fields the mock imitates are
    /// where the mapping reads them.
    #[test]
    fn a_real_argo_cd_application_maps_as_the_mock_does() {
        let real: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/argocd-2.6.15-application.json"
        ))
        .unwrap();
        let data = application(&real, Some("https://cd.example"));
        let revision = "4285dd3ceb1fbdf6fc5106463a61f0291079ce79";
        assert_eq!(data["syncStatus"], "Synced");
        assert_eq!(data["syncRevision"], revision);
        assert_eq!(data["healthStatus"], "Healthy");
        assert_eq!(data["source"]["targetRevision"], "main");
        assert_eq!(data["destination"]["namespace"], "guestbook");
        assert_eq!(data["operation"]["phase"], "Succeeded");
        assert_eq!(data["operation"]["runId"], "run_2o61cgmv8r0a");
        assert_eq!(data["operationPending"], false);
        assert_eq!(
            (
                data["outOfSyncResources"].as_u64(),
                data["prunableResources"].as_u64()
            ),
            (Some(0), Some(0))
        );
        let sync = sync_state(&real, "run_2o61cgmv8r0a").unwrap();
        assert_eq!(
            (sync["state"].as_str(), sync["outputs"]["revision"].as_str()),
            (Some("succeeded"), Some(revision))
        );
        assert!(busy(&real).is_none());
    }

    #[test]
    fn a_run_needs_every_effect_confirmed() {
        let r = AppRef {
            namespace: "argocd".into(),
            name: "guestbook".into(),
        };
        let sync_only = effects(&r, false);
        assert!(confirmed(&sync_only, &sync_only).is_ok());
        assert!(
            confirmed(&effects(&r, true), &sync_only)
                .unwrap_err()
                .contains("delete argocd:argocd/guestbook/pruned")
        );
        assert!(confirmed(&sync_only, &[]).is_err());
    }
}
