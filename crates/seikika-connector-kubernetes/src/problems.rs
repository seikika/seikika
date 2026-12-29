//! What is wrong with a workload, in words an owner can act on.
//!
//! Kubernetes' own messages can quote what a container was told to run or what it printed as it
//! died. So a message is passed on only for the reasons in [`QUOTED`] and for the conditions the
//! controllers write; every other reason gets an explanation from here.

use crate::model::{condition, list, text};
use serde_json::{Value, json};

/// Longest message passed on, in characters.
const MAX_MESSAGE: usize = 300;

/// Waiting reasons whose message names an image, a Secret or a ConfigMap key, never a value.
const QUOTED: [&str; 4] = [
    "ErrImagePull",
    "ImagePullBackOff",
    "InvalidImageName",
    "CreateContainerConfigError",
];

/// Event reasons whose message Kubernetes writes itself, from names, counts and images.
const TOLD: [&str; 32] = [
    "BackOff",
    "BackoffLimitExceeded",
    "Completed",
    "Created",
    "DeadlineExceeded",
    "Evicted",
    "FailedAttachVolume",
    "FailedComputeMetricsReplicas",
    "FailedCreate",
    "FailedDelete",
    "FailedGetResourceMetric",
    "FailedScheduling",
    "JobAlreadyActive",
    "Killing",
    "NetworkNotReady",
    "NodeNotReady",
    "Preempted",
    "Pulled",
    "Pulling",
    "SandboxChanged",
    "SawCompletedJob",
    "ScalingReplicaSet",
    "Scheduled",
    "Started",
    "SuccessfulAttachVolume",
    "SuccessfulCreate",
    "SuccessfulDelete",
    "SuccessfulRescale",
    "Suspended",
    "TaintManagerEviction",
    "TooManyMissedTimes",
    "TriggeredScaleUp",
];

/// How the message of a `Failed` event starts when it names an image, a Secret or a ConfigMap.
/// The others can quote the command that did not start.
const TOLD_FAILURES: [&str; 6] = [
    "Failed to pull image ",
    "Error: ErrImagePull",
    "Error: ImagePullBackOff",
    "Error: secret \"",
    "Error: configmap \"",
    "Error: couldn't find key ",
];

/// What to say of an event's message: all of it to a reader who may see logs, and otherwise only
/// what cannot quote a container's command or output. `None` withholds it.
pub fn event_message(reason: &str, message: &str, quoted: bool) -> Option<String> {
    let told = match reason {
        _ if quoted => Some(message),
        // `Readiness probe failed: ` and then whatever the probe printed.
        "Unhealthy" => match message.split_once(": ") {
            Some((_, said)) if said.starts_with("HTTP probe failed with statuscode: ") => {
                Some(message)
            }
            Some((probe, _)) if probe.ends_with(" probe failed") => Some(probe),
            _ => None,
        },
        "Failed" => TOLD_FAILURES
            .iter()
            .any(|start| message.starts_with(start))
            .then_some(message),
        // A driver's own message can quote its mount options.
        "FailedMount" => message.ends_with(" not found").then_some(message),
        _ => TOLD.contains(&reason).then_some(message),
    };
    told.and_then(cut)
}

/// One thing wrong with a workload.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// Kubernetes' reason, such as `CrashLoopBackOff`.
    pub reason: String,
    /// The object it was seen on, such as `Pod/api-1-x`.
    object: String,
    container: Option<String>,
    message: String,
    /// What Kubernetes said, for reasons that cannot quote a value.
    detail: Option<String>,
    /// Whether it keeps the workload from running, or is only worth knowing.
    failure: bool,
}

impl Problem {
    pub fn is_failure(&self) -> bool {
        self.failure
    }

    pub fn to_json(&self) -> Value {
        json!({"reason": self.reason, "object": self.object, "container": self.container,
               "message": self.message, "detail": self.detail,
               "severity": if self.failure { "failure" } else { "warning" }})
    }
}

fn cut(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.chars().take(MAX_MESSAGE).collect())
}

fn object(kind: &str, o: &Value) -> String {
    format!("{kind}/{}", text(o, "/metadata/name"))
}

/// A condition a controller reports, with the controller's own message.
fn from_condition(kind: &str, o: &Value, c: &Value, message: &str, failure: bool) -> Problem {
    Problem {
        reason: text(c, "/reason").to_owned(),
        object: object(kind, o),
        container: None,
        message: message.to_owned(),
        detail: cut(text(c, "/message")),
        failure,
    }
}

/// Problems the workload's own controller reports.
pub fn of_workload(kind: &str, o: &Value) -> Vec<Problem> {
    let found = [
        (
            "Progressing",
            "False",
            "The rollout has stopped making progress.",
        ),
        (
            "ReplicaFailure",
            "True",
            "Kubernetes could not create the pods, for example because of a quota or an admission policy.",
        ),
        ("Failed", "True", "The job failed."),
    ];
    found
        .iter()
        .filter_map(|(name, status, message)| {
            condition(o, name, status).map(|c| from_condition(kind, o, c, message, true))
        })
        .collect()
}

/// An autoscaler that cannot scale, or has no room left to.
pub fn of_autoscaler(hpa: &Value) -> Vec<Problem> {
    let kind = "HorizontalPodAutoscaler";
    let cannot = ["ScalingActive", "AbleToScale"].iter().find_map(|name| {
        condition(hpa, name, "False")
            // Scaling is also inactive, by choice, while the target is at zero replicas.
            .filter(|c| c["reason"] != "ScalingDisabled")
    });
    let limited =
        condition(hpa, "ScalingLimited", "True").filter(|c| c["reason"] == "TooManyReplicas");
    let mut found = Vec::new();
    if let Some(c) = cannot {
        let message = "The autoscaler cannot work out how many replicas to run.";
        found.push(from_condition(kind, hpa, c, message, false));
    }
    if let Some(c) = limited {
        let message = "The autoscaler wants more replicas than its maximum allows.";
        found.push(from_condition(kind, hpa, c, message, false));
    }
    found
}

/// Problems of one pod: it has nowhere to run, or a container does not start or keeps stopping.
pub fn of_pod(p: &Value) -> Vec<Problem> {
    let mut found = Vec::new();
    if let Some(c) = condition(p, "PodScheduled", "False") {
        let message = "No node can run this pod.";
        found.push(from_condition("Pod", p, c, message, true));
    }
    for pointer in ["/status/initContainerStatuses", "/status/containerStatuses"] {
        for c in list(p, pointer) {
            found.extend(of_container(p, c));
        }
    }
    found
}

fn of_container(p: &Value, c: &Value) -> Option<Problem> {
    let problem = |reason: &str, message: String, detail: Option<String>, failure: bool| Problem {
        reason: reason.to_owned(),
        object: object("Pod", p),
        container: Some(text(c, "/name").to_owned()),
        message,
        detail,
        failure,
    };
    let last = c
        .pointer("/lastState/terminated")
        .or_else(|| c.pointer("/state/terminated"));
    let killed = last.is_some_and(|t| t["reason"] == "OOMKilled");
    let exit = last.and_then(|t| t["exitCode"].as_i64());
    let waiting = text(c, "/state/waiting/reason");
    // Ordinary steps of a pod that starts.
    if !matches!(waiting, "" | "ContainerCreating" | "PodInitializing") {
        let detail = QUOTED
            .contains(&waiting)
            .then(|| cut(text(c, "/state/waiting/message")))
            .flatten();
        // A crash loop's cause is how the container last ended.
        let message = match (killed, exit) {
            (true, _) => explain("OOMKilled").to_owned(),
            (false, Some(code)) if waiting == "CrashLoopBackOff" => {
                format!("{} It last exited with code {code}.", explain(waiting))
            }
            _ => explain(waiting).to_owned(),
        };
        return Some(problem(waiting, message, detail, true));
    }
    if killed {
        // It may run again now, and will be killed again.
        let failure = c["ready"] != true;
        return Some(problem(
            "OOMKilled",
            explain("OOMKilled").to_owned(),
            None,
            failure,
        ));
    }
    let ended = c.pointer("/state/terminated").or(last)?;
    // One that has recovered since is not a problem; the pod's restart count remembers it.
    let code = ended["exitCode"]
        .as_i64()
        .filter(|code| *code != 0 && c["ready"] != true)?;
    Some(problem(
        "Error",
        format!("The container exited with code {code} and is not ready."),
        None,
        true,
    ))
}

fn explain(reason: &str) -> &'static str {
    match reason {
        "CrashLoopBackOff" => {
            "The container keeps exiting, so Kubernetes waits longer before each restart. Its log says why."
        }
        "ErrImagePull" | "ImagePullBackOff" => {
            "The image cannot be pulled. Check its name and tag, and that the cluster may pull it."
        }
        "InvalidImageName" => "The image name is not valid.",
        "CreateContainerConfigError" => {
            "The container needs a ConfigMap or Secret, or a key in one, that does not exist."
        }
        "OOMKilled" => {
            "The container was stopped for using more memory than its limit. Raise the limit or use less memory."
        }
        _ => "The container cannot start. `kubectl describe pod` says why.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pod(container: Value) -> Value {
        json!({"metadata": {"name": "api-1"}, "status": {"containerStatuses": [container]}})
    }

    #[test]
    fn a_pod_that_starts_or_runs_has_no_problem() {
        for state in [
            json!({"waiting": {"reason": "ContainerCreating"}}),
            json!({"running": {}}),
            json!({"terminated": {"exitCode": 0, "reason": "Completed"}}),
        ] {
            let c = json!({"name": "api", "restartCount": 4, "state": state});
            assert_eq!(of_pod(&pod(c)), []);
        }
    }

    #[test]
    fn what_a_container_ran_or_printed_is_never_passed_on() {
        let secret = "exec: \"serve --password=hunter2\": not found";
        for reason in [
            "CreateContainerError",
            "RunContainerError",
            "CrashLoopBackOff",
        ] {
            let c = json!({"name": "api",
                "state": {"waiting": {"reason": reason, "message": secret}},
                "lastState": {"terminated": {"exitCode": 127, "message": secret}}});
            let found = of_pod(&pod(c));
            assert_eq!(found[0].reason, reason);
            assert!(!found[0].to_json().to_string().contains("hunter2"));
        }
        let c = json!({"name": "api", "state": {"terminated": {"exitCode": 1, "message": secret}}});
        assert!(!of_pod(&pod(c))[0].to_json().to_string().contains("hunter2"));
    }

    #[test]
    fn a_restarted_container_is_a_problem_until_it_is_ready() {
        let c = |ready: bool| {
            json!({"name": "api", "ready": ready, "state": {"running": {}},
                   "lastState": {"terminated": {"exitCode": 1}}})
        };
        assert_eq!(of_pod(&pod(c(false)))[0].reason, "Error");
        assert_eq!(of_pod(&pod(c(true))), []);
    }

    #[test]
    fn a_missing_secret_is_named() {
        let c = json!({"name": "api", "state": {"waiting": {
            "reason": "CreateContainerConfigError", "message": "secret \"api\" not found"}}});
        let found = of_pod(&pod(c));
        assert_eq!(found[0].detail.as_deref(), Some("secret \"api\" not found"));
        assert!(found[0].is_failure());
    }

    #[test]
    fn a_crash_loop_from_memory_says_so_and_a_recovered_one_is_a_warning() {
        let killed = json!({"terminated": {"exitCode": 137, "reason": "OOMKilled"}});
        let looping = json!({"name": "api", "lastState": killed,
            "state": {"waiting": {"reason": "CrashLoopBackOff"}}});
        assert!(of_pod(&pod(looping))[0].message.contains("memory"));
        let back =
            json!({"name": "api", "ready": true, "lastState": killed, "state": {"running": {}}});
        let found = of_pod(&pod(back));
        assert_eq!(found[0].reason, "OOMKilled");
        assert!(!found[0].is_failure());
    }

    #[test]
    fn an_event_tells_what_a_container_ran_or_printed_only_to_who_may_see_logs() {
        let probe = "Readiness probe failed: password=hunter2: refused";
        let cases = [
            ("Unhealthy", probe, Some("Readiness probe failed")),
            (
                "Unhealthy",
                "Liveness probe failed: HTTP probe failed with statuscode: 500",
                Some("Liveness probe failed: HTTP probe failed with statuscode: 500"),
            ),
            (
                "Failed",
                "Error: exec: \"serve --key=hunter2\": not found",
                None,
            ),
            (
                "Failed",
                "Error: secret \"api\" not found",
                Some("Error: secret \"api\" not found"),
            ),
            ("FailedPostStartHook", "PostStartHook failed: hunter2", None),
            (
                "FailedMount",
                "mount failed: exit 32: -o password=hunter2",
                None,
            ),
            (
                "FailedMount",
                "MountVolume.SetUp failed for volume \"v\" : secret \"api\" not found",
                Some("MountVolume.SetUp failed for volume \"v\" : secret \"api\" not found"),
            ),
            ("SomeOperatorSays", "hunter2", None),
            (
                "Pulled",
                "Container image already present",
                Some("Container image already present"),
            ),
        ];
        for (reason, message, want) in cases {
            let told = event_message(reason, message, false);
            assert_eq!(told.as_deref(), want, "{reason}: {message}");
            assert_eq!(
                event_message(reason, message, true).as_deref(),
                Some(message)
            );
        }
    }

    #[test]
    fn an_autoscaler_switched_off_is_not_a_problem() {
        let hpa = |reason: &str| {
            json!({"metadata": {"name": "api"}, "status": {"conditions": [
                {"type": "ScalingActive", "status": "False", "reason": reason}]}})
        };
        assert_eq!(of_autoscaler(&hpa("ScalingDisabled")), []);
        assert!(!of_autoscaler(&hpa("FailedGetResourceMetric"))[0].is_failure());
    }
}
