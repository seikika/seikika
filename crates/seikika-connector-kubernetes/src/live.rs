//! What one workload is doing now, read when someone asks and stored nowhere: its containers and
//! what they use, its events, and the end of a container's log.
//!
//! A log can hold anything a program prints, so it is read only for `read: logs`, which a portal
//! sends for a reader its operator lets see logs.

use crate::client::{Cluster, Failure, Log, LogQuery};
use crate::model::{self, WORKLOAD, list, or_null, text};
use crate::problems;
use seikika_connect::sdk::Out;
use serde_json::{Value, json};

/// The reads this connector answers, as its registration lists them.
pub const READS: [&str; 2] = ["activity", "logs"];
/// Pods and events in one answer; `total` counts the rest.
const MAX_PODS: usize = 100;
const MAX_EVENTS: usize = 50;
/// Lines of a log, unless the reader asks for another number, and the most they can ask for.
const LINES: u64 = 200;
const MAX_LINES: u64 = 2000;
/// A pod's controllers, up to its workload: a job, then a cron job.
const MAX_OWNERS: usize = 3;

/// The workload a read is about.
struct Target<'a> {
    id: &'a str,
    namespace: &'a str,
    kind: &'static str,
    name: &'a str,
}

/// Answers the `read` in `command`.
pub async fn read(
    cluster: &Cluster,
    name: &str,
    command: &Value,
    out: &mut Out,
) -> Result<(), String> {
    let id = text(command, "/external_ids/0");
    let target = model::named(name, id).filter(|(namespace, _, _)| cluster.reads(namespace));
    let Some((namespace, kind, name)) = target else {
        out.not_found(WORKLOAD, id);
        return Ok(());
    };
    let target = Target {
        id,
        namespace,
        kind,
        name,
    };
    let inputs = &command["inputs"];
    match command["read"].as_str() {
        Some("activity") => activity(cluster, &target, inputs, out).await,
        Some("logs") => logs(cluster, &target, inputs, out).await,
        _ => Err("unsupported read".into()),
    }
}

/// A list the answer can do without: what it holds, or why it is missing.
fn part(found: Result<Vec<Value>, Failure>, missing: &str, out: &mut Out) -> (Vec<Value>, Value) {
    let failure = match found {
        Ok(items) => return (items, Value::Null),
        Err(f) => f,
    };
    let why = match failure.status.map(|s| s.as_u16()) {
        Some(403) => "The connector's token may not read them.",
        // 503: the metrics API is registered and its server is down.
        Some(404 | 503) => missing,
        _ => "The cluster did not answer.",
    };
    out.log("warn", &failure.message);
    (Vec::new(), json!(why))
}

async fn activity(
    cluster: &Cluster,
    target: &Target<'_>,
    inputs: &Value,
    out: &mut Out,
) -> Result<(), String> {
    let (objects, events, usage) = tokio::join!(
        cluster.namespace(target.namespace),
        cluster.events(target.namespace),
        cluster.usage(target.namespace),
    );
    let objects = objects?;
    let Some(found) = model::find(&objects, target.namespace, target.kind, target.name) else {
        out.not_found(WORKLOAD, target.id);
        return Ok(());
    };
    let (events, no_events) = part(events, "This cluster serves no events.", out);
    let (usage, no_usage) = part(usage, "This cluster has no metrics server.", out);
    let mut pods: Vec<Value> = found.pods.iter().map(|p| pod(p, &usage)).collect();
    pods.sort_by_key(|p| {
        let settled = p["ready"] == true || p["phase"] == "Succeeded";
        (settled, text(p, "/name").to_owned())
    });
    out.output("podCount", json!(pods.len()));
    pods.truncate(MAX_PODS);
    out.output("pods", json!(pods));
    let quoted = inputs["messages"] == "all";
    let mut events: Vec<Value> = events
        .iter()
        .filter(|e| {
            let about = |field| text(e, field);
            found
                .objects
                .contains(&(about("/involvedObject/kind"), about("/involvedObject/name")))
        })
        .map(|e| event(e, quoted))
        .collect();
    events.sort_by(|a, b| text(b, "/lastAt").cmp(text(a, "/lastAt")));
    out.output("eventCount", json!(events.len()));
    events.truncate(MAX_EVENTS);
    out.output("events", json!(events));
    out.output("missing", json!({"events": no_events, "usage": no_usage}));
    Ok(())
}

fn pod(p: &Value, usage: &[Value]) -> Value {
    let name = text(p, "/metadata/name");
    let measured = usage.iter().find(|u| text(u, "/metadata/name") == name);
    let containers: Vec<Value> = [
        ("/spec/initContainers", "/status/initContainerStatuses"),
        ("/spec/containers", "/status/containerStatuses"),
    ]
    .iter()
    .flat_map(|(spec, status)| {
        let statuses = list(p, status);
        list(p, spec)
            .iter()
            .map(move |c| container(c, statuses, measured, spec.contains("init")))
    })
    .collect();
    json!({
        "name": name,
        "phase": text(p, "/status/phase"),
        "ready": model::condition(p, "Ready", "True").is_some(),
        "containers": containers,
        "measuredAt": measured.map_or(Value::Null, |u| or_null(text(u, "/timestamp"))),
    })
}

fn container(c: &Value, statuses: &[Value], measured: Option<&Value>, init: bool) -> Value {
    let name = &c["name"];
    let status = statuses.iter().find(|s| s["name"] == *name);
    let state = status.and_then(|s| s["state"].as_object()?.iter().next());
    let usage = measured
        .and_then(|u| list(u, "/containers").iter().find(|m| m["name"] == *name))
        .map_or(&Value::Null, |m| &m["usage"]);
    let amounts = |resource: &str, unit: f64| {
        let of = |v: &Value| {
            let given = v[resource].as_str().and_then(quantity);
            given.map_or(Value::Null, |n| json!((n * unit).ceil() as u64))
        };
        json!({"used": of(usage), "request": of(&c["resources"]["requests"]),
               "limit": of(&c["resources"]["limits"])})
    };
    json!({
        "name": name,
        "init": init,
        "state": state.map(|(state, _)| state),
        "reason": state.map_or(Value::Null, |(_, s)| or_null(text(s, "/reason"))),
        "restarts": status.map_or(0, |s| s["restartCount"].as_u64().unwrap_or(0)),
        // Whether the run before the last restart left a log.
        "previous": status.is_some_and(|s| s.pointer("/lastState/terminated").is_some()),
        "cpuMillicores": amounts("cpu", 1000.0),
        "memoryBytes": amounts("memory", 1.0),
    })
}

/// What each suffix of a Kubernetes quantity multiplies by.
const SCALES: [(&str, f64); 16] = [
    ("", 1.0),
    ("n", 1e-9),
    ("u", 1e-6),
    ("m", 1e-3),
    ("k", 1e3),
    ("M", 1e6),
    ("G", 1e9),
    ("T", 1e12),
    ("P", 1e15),
    ("E", 1e18),
    ("Ki", 1024.0),
    ("Mi", 1048576.0),
    ("Gi", 1073741824.0),
    ("Ti", 1099511627776.0),
    ("Pi", 1125899906842624.0),
    ("Ei", 1152921504606846976.0),
];

/// A Kubernetes quantity, such as `250m`, `4284Ki` or `1e3`, as a number.
fn quantity(s: &str) -> Option<f64> {
    let digits = s
        .char_indices()
        .find(|(i, c)| {
            let exponent = matches!(c, 'e' | 'E')
                && s[i + 1..].starts_with(|n: char| n.is_ascii_digit() || n == '-' || n == '+');
            !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+') || exponent)
        })
        .map_or(s.len(), |(i, _)| i);
    let (number, suffix) = s.split_at(digits);
    let (_, scale) = SCALES.iter().find(|(name, _)| *name == suffix)?;
    number.parse::<f64>().ok().map(|n| n * scale)
}

/// The first of these times that the event has: controllers differ in which they set.
fn time(e: &Value, fields: &[&str]) -> Value {
    let given = fields.iter().map(|f| text(e, f)).find(|t| !t.is_empty());
    given.map_or(Value::Null, |t| json!(t))
}

fn event(e: &Value, quoted: bool) -> Value {
    let reason = text(e, "/reason");
    let said = text(e, "/message");
    let message = problems::event_message(reason, said, quoted);
    let count = e["count"].as_u64().or(e["series"]["count"].as_u64());
    json!({
        "type": text(e, "/type"),
        "reason": reason,
        "object": format!("{}/{}", text(e, "/involvedObject/kind"), text(e, "/involvedObject/name")),
        "withheld": message != problems::event_message(reason, said, true),
        "message": message,
        "count": count.unwrap_or(1),
        "firstAt": time(e, &["/firstTimestamp", "/eventTime", "/metadata/creationTimestamp"]),
        "lastAt": time(e, &["/series/lastObservedTime", "/lastTimestamp", "/eventTime",
                            "/metadata/creationTimestamp"]),
    })
}

/// What went wrong with a request that a log depends on. The reader gets a sentence; the
/// portal's own log gets what Kubernetes said.
fn explained(failure: &Failure, out: &mut Out) -> String {
    out.log("warn", &failure.message);
    match failure.status.map(|s| s.as_u16()) {
        Some(403) => "the connector's token may not read pod logs in this namespace".into(),
        _ => "the cluster did not answer the request for the log".into(),
    }
}

/// Whether the pod is the target's, by the controllers the cluster names now. A record may be a
/// minute old, and a pod's name says nothing.
async fn belongs(cluster: &Cluster, target: &Target<'_>, pod: &Value) -> Result<bool, Failure> {
    let (mut kind, mut object) = ("Pod".to_owned(), pod.clone());
    for _ in 0..MAX_OWNERS {
        if (kind.as_str(), text(&object, "/metadata/name")) == (target.kind, target.name) {
            return Ok(true);
        }
        let Some((owner, name)) = model::controller(&object) else {
            return Ok(false);
        };
        if (owner, name) == (target.kind, target.name) {
            return Ok(true);
        }
        let (owner, name) = (owner.to_owned(), name.to_owned());
        if !model::dns_name(&name) {
            return Ok(false);
        }
        match cluster.object(target.namespace, &owner, &name).await? {
            Some(o) => (kind, object) = (owner, o),
            None => return Ok(false),
        }
    }
    Ok(false)
}

async fn logs(
    cluster: &Cluster,
    target: &Target<'_>,
    inputs: &Value,
    out: &mut Out,
) -> Result<(), String> {
    let name = text(inputs, "/pod");
    let found = match model::dns_name(name) {
        true => cluster.object(target.namespace, "Pod", name).await,
        false => Ok(None),
    };
    let pod = match found {
        Ok(Some(pod)) => pod,
        Ok(None) => {
            out.not_found(WORKLOAD, target.id);
            return Ok(());
        }
        Err(f) => return Err(explained(&f, out)),
    };
    if !belongs(cluster, target, &pod)
        .await
        .map_err(|f| explained(&f, out))?
    {
        out.not_found(WORKLOAD, target.id);
        return Ok(());
    }
    let containers: Vec<&str> = ["/spec/containers", "/spec/initContainers"]
        .iter()
        .flat_map(|field| list(&pod, field))
        .map(|c| text(c, "/name"))
        .collect();
    let container = match text(inputs, "/container") {
        "" => containers.first().copied(),
        asked => containers.into_iter().find(|c| *c == asked),
    };
    let Some(container) = container else {
        out.not_found(WORKLOAD, target.id);
        return Ok(());
    };
    let query = LogQuery {
        pod: name,
        container,
        previous: inputs["previous"] == true,
        lines: inputs["lines"]
            .as_u64()
            .unwrap_or(LINES)
            .clamp(1, MAX_LINES),
    };
    let (log, problem) = match cluster.log(target.namespace, &query).await {
        Ok(log) => (log, Value::Null),
        // Kubernetes has no log to give: the container has not started, or has no earlier run.
        Err(f) if f.status.is_some_and(|s| s.as_u16() == 400) => {
            out.log("info", &f.message);
            let why = if query.previous {
                "This container has no earlier run to show."
            } else {
                "This container has not started, so it has no log yet."
            };
            let none = Log {
                text: Vec::new(),
                cut: false,
            };
            (none, json!(why))
        }
        Err(f) => return Err(explained(&f, out)),
    };
    out.output("pod", json!(name));
    out.output("container", json!(container));
    out.output("previous", json!(query.previous));
    out.output("lines", json!(query.lines));
    out.output("text", json!(plain(&log.text)));
    out.output("cut", json!(log.cut));
    out.output("problem", problem);
    Ok(())
}

/// A log as plain text: without the colors and other terminal commands a program may print, which
/// a terminal or an agent that shows the answer would otherwise follow.
fn plain(log: &[u8]) -> String {
    let text = String::from_utf8_lossy(log);
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' if chars.peek() == Some(&'[') => {
                chars.next();
                // Parameters, then one final character from `@` to `~`.
                while chars.next_if(|c| (' '..='?').contains(c)).is_some() {}
                chars.next_if(|c| ('@'..='~').contains(c));
            }
            '\n' | '\t' => plain.push(c),
            c if c.is_control() => {}
            c => plain.push(c),
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantities_are_read_as_kubernetes_writes_them() {
        for (given, want) in [
            ("0", 0.0),
            ("250m", 0.25),
            ("1", 1.0),
            ("1.5", 1.5),
            ("4284Ki", 4_386_816.0),
            ("128974848", 128_974_848.0),
            ("129e6", 129e6),
            ("129M", 129e6),
            ("2E", 2e18),
        ] {
            assert_eq!(quantity(given), Some(want), "{given}");
        }
        assert!((quantity("1234567n").unwrap() - 0.001_234_567).abs() < 1e-12);
        for bad in ["", "Mi", "12Q", "1 Mi"] {
            assert_eq!(quantity(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_log_keeps_its_text_and_loses_terminal_commands() {
        let log = b"\x1b[31;1mred\x1b[0m\tcaf\xc3\xa9\r\n\x1b]0;title\x07\xff next\n";
        assert_eq!(plain(log), "red\tcafé\n]0;title\u{fffd} next\n");
    }
}
