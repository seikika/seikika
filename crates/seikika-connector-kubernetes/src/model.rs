//! What a `kubernetes-workload` record says, worked out from the objects one read listed. No I/O:
//! the API client lives in `client.rs`.
//!
//! A record is built field by field from the objects, so what is not named here never leaves the
//! connector: environment values, commands, volumes, annotations and what a container printed.

use crate::problems;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The record kind: one per workload, with its pods.
pub const WORKLOAD: &str = "kubernetes-workload";
/// Pods listed on one record; the rest are only counted.
const MAX_PODS: usize = 100;
/// Finished runs listed for a cron job.
const RECENT_JOBS: usize = 3;

/// The objects of one read, by Kubernetes kind.
#[derive(Default)]
pub struct Objects {
    pub by_kind: BTreeMap<&'static str, Vec<Value>>,
    /// Resources the token may not list, such as `ingresses`. A record names them, so a reader
    /// can tell "none" from "not allowed to look".
    pub unread: BTreeSet<&'static str>,
}

/// Kinds that own pods, directly or through another object, and get a record of their own.
const WORKLOAD_KINDS: [&str; 7] = [
    "Deployment",
    "StatefulSet",
    "DaemonSet",
    "CronJob",
    "Job",
    "ReplicaSet",
    "Pod",
];

pub(crate) fn text<'a>(v: &'a Value, pointer: &str) -> &'a str {
    v.pointer(pointer).and_then(Value::as_str).unwrap_or("")
}

fn count(v: &Value, pointer: &str) -> u64 {
    v.pointer(pointer).and_then(Value::as_u64).unwrap_or(0)
}

pub(crate) fn list<'a>(v: &'a Value, pointer: &str) -> &'a [Value] {
    v.pointer(pointer)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn labels(v: &Value, pointer: &str) -> Map<String, Value> {
    v.pointer(pointer)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

pub(crate) fn or_null(s: &str) -> Value {
    if s.is_empty() { Value::Null } else { json!(s) }
}

/// The object's controller, as `(kind, name)`.
pub(crate) fn controller(o: &Value) -> Option<(&str, &str)> {
    list(o, "/metadata/ownerReferences")
        .iter()
        .find(|r| r["controller"] == true)
        .map(|r| (text(r, "/kind"), text(r, "/name")))
}

/// Whether condition `kind` has `status` on this object.
pub(crate) fn condition<'a>(o: &'a Value, kind: &str, status: &str) -> Option<&'a Value> {
    list(o, "/status/conditions")
        .iter()
        .find(|c| c["type"] == kind && c["status"] == status)
}

/// `kubernetes:<cluster>/<namespace>/<kind>/<name>`, the kind in lower case.
pub fn external_id(cluster: &str, namespace: &str, kind: &str, name: &str) -> String {
    format!(
        "kubernetes:{cluster}/{namespace}/{}/{name}",
        kind.to_ascii_lowercase()
    )
}

/// The namespace an id of this cluster names, or `None` when it is not one of its workloads.
pub fn namespace_of<'a>(cluster: &str, id: &'a str) -> Option<&'a str> {
    named(cluster, id).map(|(namespace, _, _)| namespace)
}

/// The workload an id of this cluster names, or `None` when it is not one.
pub fn named<'a>(cluster: &str, id: &'a str) -> Option<(&'a str, &'static str, &'a str)> {
    let rest = id
        .strip_prefix("kubernetes:")?
        .strip_prefix(cluster)?
        .strip_prefix('/')?;
    let mut parts = rest.split('/');
    let (namespace, kind, name) = (parts.next()?, parts.next()?, parts.next()?);
    let kind = WORKLOAD_KINDS
        .into_iter()
        .find(|k| k.eq_ignore_ascii_case(kind))?;
    (parts.next().is_none() && dns_name(namespace) && dns_name(name))
        .then_some((namespace, kind, name))
}

/// Kubernetes' own rule for the names used here, so an id cannot change the path of a request.
pub fn dns_name(s: &str) -> bool {
    (1..=253).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'))
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
}

/// `(namespace, kind, name)` of an object.
type Name<'a> = (&'a str, &'a str, &'a str);

/// Objects, looked up by name and by controller.
struct Index<'a> {
    objects: &'a Objects,
    /// Every listed object.
    known: BTreeSet<Name<'a>>,
    /// A controller to what it controls.
    controlled: BTreeMap<Name<'a>, Vec<(&'static str, &'a Value)>>,
}

impl<'a> Index<'a> {
    fn new(objects: &'a Objects) -> Self {
        let mut index = Index {
            objects,
            known: BTreeSet::new(),
            controlled: BTreeMap::new(),
        };
        for (kind, items) in &objects.by_kind {
            for o in items {
                let namespace = text(o, "/metadata/namespace");
                index
                    .known
                    .insert((namespace, kind, text(o, "/metadata/name")));
                if let Some((owner, name)) = controller(o) {
                    index
                        .controlled
                        .entry((namespace, owner, name))
                        .or_default()
                        .push((kind, o));
                }
            }
        }
        index
    }

    fn all(&self, kind: &str) -> &'a [Value] {
        self.objects.by_kind.get(kind).map_or(&[], Vec::as_slice)
    }

    fn controlled(
        &self,
        namespace: &'a str,
        kind: &'a str,
        name: &'a str,
    ) -> &[(&'static str, &'a Value)] {
        self.controlled
            .get(&(namespace, kind, name))
            .map_or(&[], Vec::as_slice)
    }

    /// The pods of a workload: its own, and those of the replica sets and jobs it controls.
    fn pods(&self, namespace: &'a str, kind: &'a str, name: &'a str) -> Vec<&'a Value> {
        self.controlled(namespace, kind, name)
            .iter()
            .flat_map(|(k, o)| match *k {
                "Pod" => vec![*o],
                _ => self.pods(namespace, k, text(o, "/metadata/name")),
            })
            .collect()
    }

    /// Whether `o` gets a record: nothing Kubernetes built in controls it. An object of a custom
    /// controller, such as an Argo Rollout's replica set, stands for that controller.
    fn is_top(&self, kind: &str, o: &'a Value) -> bool {
        let Some((owner, name)) = controller(o) else {
            return true;
        };
        let namespace = text(o, "/metadata/namespace");
        if self.known.contains(&(namespace, owner, name)) || WORKLOAD_KINDS.contains(&owner) {
            // A built-in controller missing from the read is being deleted, or began after it.
            return false;
        }
        // A custom controller keeps its old replica sets at zero.
        kind != "ReplicaSet" || count(o, "/spec/replicas") > 0
    }
}

/// A record for every workload in `objects`, by external id. `url` is the operator's template
/// for a workload's page in another tool.
pub fn workloads(objects: &Objects, cluster: &str, url: Option<&str>) -> BTreeMap<String, Value> {
    let index = Index::new(objects);
    let mut out = BTreeMap::new();
    for kind in WORKLOAD_KINDS {
        for o in index.all(kind).iter().filter(|o| index.is_top(kind, o)) {
            let namespace = text(o, "/metadata/namespace");
            let name = text(o, "/metadata/name");
            let mut record = workload(&index, kind, o);
            record["cluster"] = json!(cluster);
            record["url"] = url.map_or(Value::Null, |t| {
                json!(
                    t.replace("{namespace}", namespace)
                        .replace("{kind}", &kind.to_ascii_lowercase())
                        .replace("{name}", name)
                )
            });
            out.insert(external_id(cluster, namespace, kind, name), record);
        }
    }
    out
}

/// One workload in a read, with what a live answer is about.
pub(crate) struct Found<'a> {
    pub pods: Vec<&'a Value>,
    /// The workload, what it controls and its autoscaler, as `(kind, name)`: whose events are its.
    pub objects: BTreeSet<(&'a str, &'a str)>,
}

/// The workload `kind`/`name` of a read of its namespace, or `None` when it is gone.
pub(crate) fn find<'a>(
    objects: &'a Objects,
    namespace: &str,
    kind: &'static str,
    name: &str,
) -> Option<Found<'a>> {
    let index = Index::new(objects);
    let o = index.all(kind).iter().find(|o| {
        text(o, "/metadata/namespace") == namespace
            && text(o, "/metadata/name") == name
            && index.is_top(kind, o)
    })?;
    let mut of: BTreeSet<(&str, &str)> = BTreeSet::from([(kind, text(o, "/metadata/name"))]);
    let mut next = vec![(kind, text(o, "/metadata/name"))];
    let namespace = text(o, "/metadata/namespace");
    while let Some((kind, name)) = next.pop() {
        for (kind, o) in index.controlled(namespace, kind, name) {
            let child = (*kind, text(o, "/metadata/name"));
            if of.insert(child) {
                next.push(child);
            }
        }
    }
    if let Some(hpa) = autoscaler(&index, namespace, kind, name) {
        of.insert(("HorizontalPodAutoscaler", text(hpa, "/metadata/name")));
    }
    Some(Found {
        pods: current_pods(&index, kind, o),
        objects: of,
    })
}

/// Where the pod template sits in each kind; a pod is its own template.
fn template(kind: &str) -> &'static str {
    match kind {
        "Pod" => "",
        "CronJob" => "/spec/jobTemplate/spec/template",
        _ => "/spec/template",
    }
}

/// A workload's pods. A finished or evicted pod is history, unless it is all the workload has.
fn current_pods<'a>(index: &Index<'a>, kind: &'static str, o: &'a Value) -> Vec<&'a Value> {
    let (namespace, name) = (text(o, "/metadata/namespace"), text(o, "/metadata/name"));
    let mut pods: Vec<&Value> = match kind {
        "Pod" => vec![o],
        _ => index.pods(namespace, kind, name),
    };
    if matches!(
        kind,
        "Deployment" | "ReplicaSet" | "StatefulSet" | "DaemonSet"
    ) {
        pods.retain(|p| !matches!(text(p, "/status/phase"), "Succeeded" | "Failed"));
    }
    pods
}

fn workload<'a>(index: &Index<'a>, kind: &'static str, o: &'a Value) -> Value {
    let namespace = text(o, "/metadata/namespace");
    let name = text(o, "/metadata/name");
    let template = template(kind);
    let pod_labels = labels(o, &format!("{template}/metadata/labels"));
    let pods = current_pods(index, kind, o);
    let services = services(index, namespace, &pod_labels);
    let ingresses = ingresses(index, namespace, &services);
    let autoscaler = autoscaler(index, namespace, kind, name);
    let replicas = replicas(kind, o);
    let mut found = problems::of_workload(kind, o);
    found.extend(pods.iter().flat_map(|p| problems::of_pod(p)));
    if let Some(hpa) = autoscaler {
        found.extend(problems::of_autoscaler(hpa));
    }
    let failing = found.iter().any(problems::Problem::is_failure);
    let mut rows: Vec<Value> = pods.iter().map(|p| pod(p)).collect();
    // The pods that need attention first, then by name, so an unchanged read is unchanged data.
    rows.sort_by_key(|p| {
        (
            p["ready"] == true || p["phase"] == "Succeeded",
            text(p, "/name").to_owned(),
        )
    });
    let total = rows.len();
    rows.truncate(MAX_PODS);
    let custom = controller(o).map(|(k, n)| format!("{k}/{n}"));
    json!({
        "namespace": namespace,
        "kind": kind,
        "name": name,
        "controller": custom,
        "labels": labels(o, "/metadata/labels"),
        "podLabels": pod_labels,
        "createdAt": or_null(text(o, "/metadata/creationTimestamp")),
        "images": images(o, &format!("{template}/spec/containers")),
        "status": status(kind, o, &replicas, failing, index),
        "replicas": replicas,
        "schedule": schedule(index, kind, o),
        "problems": found.iter().map(problems::Problem::to_json).collect::<Vec<_>>(),
        "pods": rows,
        "podCount": total,
        "services": services.iter().map(|s| service(s)).collect::<Vec<_>>(),
        "ingresses": ingresses,
        "autoscaler": autoscaler.map(|h| json!({
            "name": text(h, "/metadata/name"),
            "min": h.pointer("/spec/minReplicas").and_then(Value::as_u64).unwrap_or(1),
            "max": count(h, "/spec/maxReplicas"),
            "current": count(h, "/status/currentReplicas"),
            "desired": count(h, "/status/desiredReplicas"),
        })),
        "unread": index.objects.unread,
    })
}

fn images(o: &Value, pointer: &str) -> Vec<String> {
    let images: BTreeSet<String> = list(o, pointer)
        .iter()
        .map(|c| text(c, "/image").to_owned())
        .collect();
    images.into_iter().collect()
}

/// Replica counts of the kinds that keep pods running; null for the others.
fn replicas(kind: &str, o: &Value) -> Value {
    let status = |field: &str| count(o, &format!("/status/{field}"));
    match kind {
        "Deployment" | "StatefulSet" | "ReplicaSet" => {
            let desired = o
                .pointer("/spec/replicas")
                .and_then(Value::as_u64)
                .unwrap_or(1);
            // A replica set has no rollout of its own, so all its replicas are current.
            let updated = match kind {
                "ReplicaSet" => status("replicas"),
                _ => status("updatedReplicas"),
            };
            json!({"desired": desired, "ready": status("readyReplicas"), "updated": updated,
                   "available": status("availableReplicas")})
        }
        "DaemonSet" => json!({
            "desired": status("desiredNumberScheduled"), "ready": status("numberReady"),
            "updated": status("updatedNumberScheduled"), "available": status("numberAvailable"),
        }),
        _ => Value::Null,
    }
}

/// One word for the workload. A rollout that waits is `progressing` until something is known to
/// be wrong with it.
fn status<'a>(
    kind: &str,
    o: &'a Value,
    replicas: &Value,
    failing: bool,
    index: &Index<'a>,
) -> &'static str {
    let unfinished = if failing { "degraded" } else { "progressing" };
    match kind {
        "Job" => match () {
            () if condition(o, "Complete", "True").is_some() => "completed",
            () if condition(o, "Failed", "True").is_some() => "failed",
            () if o.pointer("/spec/suspend") == Some(&json!(true)) => "stopped",
            () => unfinished,
        },
        "CronJob" if o.pointer("/spec/suspend") == Some(&json!(true)) => "stopped",
        "CronJob" => match finished_jobs(index, o).first() {
            Some(last) if condition(last, "Failed", "True").is_some() => "degraded",
            _ => "healthy",
        },
        "Pod" => match text(o, "/status/phase") {
            "Succeeded" => "completed",
            "Failed" => "failed",
            _ if condition(o, "Ready", "True").is_some() => "healthy",
            _ => unfinished,
        },
        _ => {
            let n = |field: &str| replicas[field].as_u64().unwrap_or(0);
            // Until the controller has seen the newest spec, its counts describe an older one.
            let current =
                count(o, "/status/observedGeneration") >= count(o, "/metadata/generation");
            match n("desired") {
                0 if current => "stopped",
                d if current && n("available") >= d && n("updated") >= updated_goal(o, d) => {
                    "healthy"
                }
                _ => unfinished,
            }
        }
    }
}

/// How many replicas a finished rollout updates: all of them, except where the stateful set
/// holds some back or leaves updates to whoever deletes the pods.
fn updated_goal(o: &Value, desired: u64) -> u64 {
    if text(o, "/spec/updateStrategy/type") == "OnDelete" {
        return 0;
    }
    desired.saturating_sub(count(o, "/spec/updateStrategy/rollingUpdate/partition"))
}

/// A cron job's finished jobs, newest first.
fn finished_jobs<'a>(index: &Index<'a>, o: &'a Value) -> Vec<&'a Value> {
    let name = text(o, "/metadata/name");
    let mut jobs: Vec<&Value> = index
        .controlled(text(o, "/metadata/namespace"), "CronJob", name)
        .iter()
        .map(|(_, j)| *j)
        .filter(|j| {
            condition(j, "Complete", "True").is_some() || condition(j, "Failed", "True").is_some()
        })
        .collect();
    jobs.sort_by_key(|j| std::cmp::Reverse(text(j, "/metadata/creationTimestamp")));
    jobs
}

fn schedule<'a>(index: &Index<'a>, kind: &str, o: &'a Value) -> Value {
    if kind != "CronJob" {
        return Value::Null;
    }
    let recent: Vec<Value> = finished_jobs(index, o)
        .into_iter()
        .take(RECENT_JOBS)
        .map(|j| {
            let done = condition(j, "Complete", "True");
            let ended = done.or_else(|| condition(j, "Failed", "True"));
            json!({
                "name": text(j, "/metadata/name"),
                "status": if done.is_some() { "completed" } else { "failed" },
                "startedAt": or_null(text(j, "/status/startTime")),
                "finishedAt": ended.map_or(Value::Null, |c| or_null(text(c, "/lastTransitionTime"))),
            })
        })
        .collect();
    json!({
        "cron": text(o, "/spec/schedule"),
        "timeZone": or_null(text(o, "/spec/timeZone")),
        "suspended": o.pointer("/spec/suspend") == Some(&json!(true)),
        "lastScheduledAt": or_null(text(o, "/status/lastScheduleTime")),
        "active": list(o, "/status/active").len(),
        "recent": recent,
    })
}

fn pod(p: &Value) -> Value {
    let statuses = list(p, "/status/containerStatuses");
    let restarts: u64 = statuses.iter().map(|c| count(c, "/restartCount")).sum();
    json!({
        "name": text(p, "/metadata/name"),
        "phase": text(p, "/status/phase"),
        "ready": condition(p, "Ready", "True").is_some(),
        "containers": list(p, "/spec/containers").len(),
        "readyContainers": statuses.iter().filter(|c| c["ready"] == true).count(),
        "restarts": restarts,
        "reason": problems::of_pod(p).first().map(|f| f.reason.clone()),
        "startedAt": or_null(text(p, "/status/startTime")),
    })
}

/// Services whose selector picks this workload's pods.
fn services<'a>(
    index: &Index<'a>,
    namespace: &str,
    pod_labels: &Map<String, Value>,
) -> Vec<&'a Value> {
    index
        .all("Service")
        .iter()
        .filter(|s| text(s, "/metadata/namespace") == namespace)
        .filter(|s| {
            s.pointer("/spec/selector")
                .and_then(Value::as_object)
                .is_some_and(|sel| {
                    !sel.is_empty() && sel.iter().all(|(k, v)| pod_labels.get(k) == Some(v))
                })
        })
        .collect()
}

fn service(s: &Value) -> Value {
    let ports: Vec<String> = list(s, "/spec/ports")
        .iter()
        .map(|p| {
            let protocol = text(p, "/protocol");
            let protocol = if protocol.is_empty() { "TCP" } else { protocol };
            format!("{}/{protocol}", count(p, "/port"))
        })
        .collect();
    json!({"name": text(s, "/metadata/name"), "type": text(s, "/spec/type"), "ports": ports})
}

/// Ingresses that send traffic to one of `services`, with the addresses they answer.
fn ingresses(index: &Index, namespace: &str, services: &[&Value]) -> Vec<Value> {
    let names: BTreeSet<&str> = services.iter().map(|s| text(s, "/metadata/name")).collect();
    let to_these =
        |backend: Option<&Value>| backend.is_some_and(|b| names.contains(text(b, "/service/name")));
    let mut out = Vec::new();
    for ingress in index.all("Ingress") {
        if text(ingress, "/metadata/namespace") != namespace {
            continue;
        }
        let tls: BTreeSet<&str> = list(ingress, "/spec/tls")
            .iter()
            .flat_map(|t| list(t, "/hosts"))
            .filter_map(Value::as_str)
            .collect();
        let mut addresses = BTreeSet::new();
        for rule in list(ingress, "/spec/rules") {
            let host = text(rule, "/host");
            for path in list(rule, "/http/paths") {
                if to_these(path.get("backend")) {
                    addresses.insert(address(host, text(path, "/path"), tls.contains(host)));
                }
            }
        }
        if !addresses.is_empty() || to_these(ingress.pointer("/spec/defaultBackend")) {
            out.push(json!({"name": text(ingress, "/metadata/name"), "addresses": addresses}));
        }
    }
    out
}

/// A web address, or `*/path` when the ingress answers any host, which is no address to open.
fn address(host: &str, path: &str, tls: bool) -> String {
    let path = if path == "/" { "" } else { path };
    match host {
        "" => format!("*{path}"),
        h if h.contains('*') => format!("{h}{path}"),
        h if tls => format!("https://{h}{path}"),
        h => format!("http://{h}{path}"),
    }
}

fn autoscaler<'a>(index: &Index<'a>, namespace: &str, kind: &str, name: &str) -> Option<&'a Value> {
    index.all("HorizontalPodAutoscaler").iter().find(|h| {
        text(h, "/metadata/namespace") == namespace
            && text(h, "/spec/scaleTargetRef/kind") == kind
            && text(h, "/spec/scaleTargetRef/name") == name
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn objects(kinds: &[(&'static str, Value)]) -> Objects {
        let mut o = Objects::default();
        for (kind, v) in kinds {
            o.by_kind.entry(kind).or_default().push(v.clone());
        }
        o
    }

    fn owned(kind: &str, name: &str) -> Value {
        json!([{"kind": kind, "name": name, "controller": true}])
    }

    fn deployment(desired: u64, available: u64, updated: u64) -> Value {
        json!({"metadata": {"name": "api", "namespace": "shop", "generation": 2},
               "spec": {"replicas": desired, "template": {"metadata": {"labels": {"app": "api"}}}},
               "status": {"observedGeneration": 2, "readyReplicas": available,
                          "availableReplicas": available, "updatedReplicas": updated}})
    }

    fn only(o: &Objects) -> Value {
        let all = workloads(o, "prod", None);
        assert_eq!(all.len(), 1, "{:?}", all.keys());
        all.into_values().next().unwrap()
    }

    #[test]
    fn a_rollout_is_healthy_only_when_every_replica_is_new_and_available() {
        for (desired, available, updated, want) in [
            (3, 3, 3, "healthy"),
            (3, 3, 1, "progressing"),
            (3, 2, 3, "progressing"),
            (0, 0, 0, "stopped"),
        ] {
            let record = only(&objects(&[(
                "Deployment",
                deployment(desired, available, updated),
            )]));
            assert_eq!(record["status"], want, "{desired} {available} {updated}");
        }
        let mut unseen = deployment(3, 3, 3);
        unseen["metadata"]["generation"] = json!(3);
        let record = only(&objects(&[("Deployment", unseen)]));
        assert_eq!(record["status"], "progressing", "the spec changed since");
    }

    #[test]
    fn pods_belong_to_the_workload_that_controls_them_through_replica_sets() {
        let set = json!({"metadata": {"name": "api-1", "namespace": "shop",
            "ownerReferences": owned("Deployment", "api")}, "spec": {"replicas": 1}});
        let pod = |namespace: &str| {
            json!({"metadata": {"name": "api-1-x", "namespace": namespace,
                "ownerReferences": owned("ReplicaSet", "api-1")},
                "status": {"phase": "Running"}})
        };
        let o = objects(&[
            ("Deployment", deployment(1, 1, 1)),
            ("ReplicaSet", set),
            ("Pod", pod("shop")),
            // The same names in another namespace are another workload's.
            ("Pod", pod("other")),
        ]);
        let record = only(&o);
        assert_eq!(record["podCount"], 1);
        assert_eq!(record["pods"][0]["name"], "api-1-x");
    }

    #[test]
    fn a_custom_controllers_replica_set_stands_for_it_unless_it_is_scaled_down() {
        let set = |name: &str, replicas: u64| {
            json!({"metadata": {"name": name, "namespace": "shop",
                "ownerReferences": owned("Rollout", "api")}, "spec": {"replicas": replicas}})
        };
        let record = only(&objects(&[
            ("ReplicaSet", set("api-new", 2)),
            ("ReplicaSet", set("api-old", 0)),
        ]));
        assert_eq!(record["name"], "api-new");
        assert_eq!(record["controller"], "Rollout/api");
    }

    #[test]
    fn a_held_back_stateful_set_update_is_finished() {
        let set = |strategy: Value, updated: u64| {
            json!({"metadata": {"name": "db", "namespace": "shop"},
                "spec": {"replicas": 3, "updateStrategy": strategy},
                "status": {"availableReplicas": 3, "updatedReplicas": updated}})
        };
        let status = |v: Value| only(&objects(&[("StatefulSet", v)]))["status"].clone();
        let partition = json!({"type": "RollingUpdate", "rollingUpdate": {"partition": 2}});
        assert_eq!(status(set(partition, 1)), "healthy");
        assert_eq!(status(set(json!({"type": "OnDelete"}), 0)), "healthy");
        assert_eq!(status(set(json!({}), 1)), "progressing");
    }

    #[test]
    fn a_cron_job_is_as_good_as_its_last_finished_run() {
        let cron = json!({"metadata": {"name": "settle", "namespace": "shop"},
            "spec": {"schedule": "0 * * * *"}});
        let job = |name: &str, created: &str, outcome: &str| {
            json!({"metadata": {"name": name, "namespace": "shop", "creationTimestamp": created,
                "ownerReferences": owned("CronJob", "settle")},
                "status": {"conditions": [{"type": outcome, "status": "True"}]}})
        };
        let o = objects(&[
            ("CronJob", cron),
            ("Job", job("settle-1", "2026-12-25T01:00:00Z", "Complete")),
            ("Job", job("settle-2", "2026-12-25T02:00:00Z", "Failed")),
        ]);
        let record = only(&o);
        assert_eq!(record["status"], "degraded");
        assert_eq!(record["schedule"]["recent"][0]["name"], "settle-2");
        assert_eq!(record["schedule"]["recent"][1]["status"], "completed");
    }

    #[test]
    fn a_service_without_a_selector_picks_no_workload() {
        let service = |name: &str, spec: Value| json!({"metadata": {"name": name, "namespace": "shop"}, "spec": spec});
        let o = objects(&[
            ("Deployment", deployment(1, 1, 1)),
            (
                "Service",
                service("outside", json!({"type": "ExternalName"})),
            ),
            (
                "Service",
                service("other", json!({"selector": {"app": "web"}})),
            ),
            (
                "Service",
                service(
                    "api",
                    json!({"selector": {"app": "api"}, "type": "ClusterIP",
                                      "ports": [{"port": 53, "protocol": "UDP"}]}),
                ),
            ),
        ]);
        assert_eq!(
            only(&o)["services"],
            json!([{"name": "api", "type": "ClusterIP", "ports": ["53/UDP"]}])
        );
    }

    #[test]
    fn an_id_names_a_workload_of_this_cluster_only() {
        let arn = "arn:aws:eks:eu-west-1:1:cluster/prod";
        let id = external_id(arn, "shop", "Deployment", "api");
        assert_eq!(namespace_of(arn, &id), Some("shop"));
        assert_eq!(namespace_of("prod", &id), None);
        for bad in [
            "kubernetes:prod/shop/secret/api",
            "kubernetes:prod/../pod/api",
            "kubernetes:prod/shop/pod/api/log",
            "kubernetes:prod/shop/pod/",
            "argocd:prod/shop/pod/api",
        ] {
            assert_eq!(namespace_of("prod", bad), None, "{bad}");
        }
    }
}
