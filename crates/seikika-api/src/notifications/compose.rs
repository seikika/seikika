//! What a notification says: from an action run's record, and from a connector's message.

use reqwest::Url;
use seikika_exec::run::Run;
use seikika_store::notifications::{Change, Notification, OWNER};
use serde_json::{Value, json};

/// `event` of a run that waits for the reader's approval.
pub(super) const APPROVAL: &str = "approval";
/// `event` of the reader's own run, once it ended.
pub(super) const RUN_FINISHED: &str = "run-finished";
/// Where this portal's own notifications come from.
pub(super) const PORTAL: &str = "portal";

/// The notifications an action run's record calls for. A pure function of the record, so writing
/// them again with the same record changes nothing:
///
/// - while the run waits for approval, one for whoever can still give it, withdrawn as soon as
///   the run moves on;
/// - once it ends, one for the requester, unless they ended it themselves.
///
/// The approval names the action and entity only, as a reader without the entity's details may
/// see no more of a run (`actions::run_summary`).
pub(crate) fn run_changes(run: &Run) -> Vec<Change> {
    let mut changes = Vec::new();
    let approval = format!("{}:approval", run.id);
    if run.state == "awaiting_approval" {
        let recipients: Vec<String> = run
            .pending_approvers()
            .iter()
            .flat_map(|a| a.split('|').map(|p| p.trim().to_owned()))
            .collect();
        let mut excluded = run.approval.approved_by.clone();
        excluded.push(run.requested_by.clone());
        changes.push(Change::Put(Notification {
            source: PORTAL.into(),
            key: approval,
            recipients,
            excluded,
            entity: run.entity.clone(),
            message: json!({
                "event": APPROVAL, "run": run.id, "severity": "high",
                "title": format!("{} on {} needs your approval", run.action, run.entity),
            }),
            kept: true,
        }));
    } else if run.events.iter().any(|e| e.state == "awaiting_approval") {
        changes.push(Change::Withdraw {
            source: PORTAL.into(),
            key: approval,
        });
    }
    if let Some(message) = finished(run) {
        changes.push(Change::Put(Notification {
            source: PORTAL.into(),
            key: format!("{}:finished", run.id),
            recipients: vec![run.requested_by.clone()],
            excluded: vec![],
            entity: run.entity.clone(),
            message,
            kept: false,
        }));
    }
    changes
}

/// What the requester is told when their run ends; `None` while it goes on, or when they
/// cancelled it.
fn finished(run: &Run) -> Option<Value> {
    if !run.is_terminal() {
        return None;
    }
    let (action, entity) = (&run.action, &run.entity);
    let last = run.events.last();
    let by = last.and_then(|e| e.by.as_deref());
    let note = last.and_then(|e| e.note.as_deref());
    let (severity, title, body) = match run.state.as_str() {
        "succeeded" => ("normal", format!("{action} on {entity} succeeded"), None),
        "unverified" => (
            "normal",
            format!("{action} on {entity} finished, but its effect was not verified"),
            None,
        ),
        "cancelled" if by.is_some_and(|b| b.eq_ignore_ascii_case(&run.requested_by)) => {
            return None;
        }
        "cancelled" => (
            "normal",
            format!("{action} on {entity} was cancelled"),
            note,
        ),
        "rejected" => ("high", format!("{action} on {entity} was rejected"), note),
        "timed_out" => (
            "high",
            format!("{action} on {entity} timed out"),
            run.error.as_deref(),
        ),
        _ => (
            "high",
            format!("{action} on {entity} failed"),
            run.error.as_deref(),
        ),
    };
    let mut message = json!({
        "event": RUN_FINISHED, "run": run.id, "state": run.state, "severity": severity,
        "title": title,
    });
    if let Some(body) = body.map(|b| text(b, 500)).filter(|b| !b.is_empty()) {
        message["body"] = json!(body);
    }
    Some(message)
}

/// The changes a connector's batch asks for, checked before anything in the batch is stored.
/// `allowed` is the connector's `notify` in the manifest.
///
/// # Errors
///
/// The first message that may not be sent, worded for the connector's author.
pub(crate) fn from_messages(
    connector: &str,
    allowed: bool,
    messages: &[Value],
) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    for (index, m) in messages.iter().enumerate() {
        if m["type"] != "notification" {
            continue;
        }
        if !allowed {
            return Err(format!(
                "message {index}: connector {connector} may not send notifications: set `notify: true` on it in the portal's manifest"
            ));
        }
        changes.push(from_message(connector, m).map_err(|e| format!("message {index}{e}"))?);
    }
    Ok(changes)
}

fn from_message(connector: &str, m: &Value) -> Result<Change, String> {
    let get = |k: &str| m[k].as_str().unwrap_or_default();
    let source = format!("connector:{connector}");
    let key = get("id").to_owned();
    if m["withdrawn"] == true {
        return Ok(Change::Withdraw { source, key });
    }
    let title = text(get("title"), usize::MAX).replace('\n', " ");
    if title.is_empty() {
        return Err("/title: a notification needs a title a person can read".into());
    }
    let mut message = json!({"title": title});
    let body = text(get("body"), usize::MAX);
    if !body.is_empty() {
        message["body"] = json!(body);
    }
    message["severity"] = json!(m["severity"].as_str().unwrap_or("normal"));
    if let Some(topic) = m["topic"].as_str() {
        message["topic"] = json!(topic);
    }
    if let Some(link) = m["link"].as_str() {
        message["link"] = json!(web_link(link)?);
    }
    let recipients = match m["to"].as_array() {
        Some(to) => to
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        None => vec![OWNER.to_owned()],
    };
    Ok(Change::Put(Notification {
        source,
        key,
        recipients,
        excluded: vec![],
        entity: get("entity").to_owned(),
        message,
        kept: false,
    }))
}

/// A link a reader can judge by its host: http or https, and no name or password in front of it.
pub(super) fn web_link(link: &str) -> Result<String, String> {
    Url::parse(link)
        .ok()
        .filter(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
        })
        .map(String::from)
        .ok_or_else(|| "/link: use an http or https URL without a user name or password".into())
}

/// Text as a person should see it: no control characters, nothing that reorders the characters
/// around it, at most `max` characters. Line breaks stay.
pub(super) fn text(raw: &str, max: usize) -> String {
    let clean: String = raw
        .chars()
        .filter_map(|c| match c {
            '\n' => Some('\n'),
            '\t' | '\u{2028}' | '\u{2029}' => Some(' '),
            '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => None,
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect();
    let clean = clean.trim();
    match clean.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", clean[..end].trim_end()),
        None => clean.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_exec::run::timestamp;

    fn run(approvers: &[&str]) -> Run {
        let mut run: Run = serde_json::from_value(json!({"id": "run_1", "action": "restart",
            "action_version": "v", "entity": "service:web", "inputs": {}, "requested_by": "user:ann",
            "via": "api", "portal": "org", "executor": "command", "snapshot": "", "effects": [],
            "approval": {"required": !approvers.is_empty(), "approvers": approvers},
            "state": "", "events": [], "outputs": {}}))
        .unwrap();
        run.confirm(&timestamp());
        run.admit(&timestamp(), false);
        run
    }

    fn put(change: &Change) -> &Notification {
        match change {
            Change::Put(n) => n,
            Change::Withdraw { key, .. } => panic!("{key} was withdrawn"),
        }
    }

    #[test]
    fn an_approval_waits_on_who_can_still_give_it_and_then_goes() {
        let mut run = run(&["group:sre|user:Bob", "group:security"]);
        let changes = run_changes(&run);
        let first = put(&changes[0]).clone();
        assert_eq!(changes.len(), 1);
        assert_eq!(
            first.recipients,
            ["group:sre", "user:Bob", "group:security"]
        );
        assert_eq!(first.excluded, ["user:ann"], "not the requester");
        assert_eq!(
            first.message["title"],
            "restart on service:web needs your approval"
        );

        run.approve("user:Bob", |_| false).unwrap();
        let second = put(&run_changes(&run)[0]).clone();
        assert_eq!(second.recipients, ["group:security"]);
        assert_eq!(second.excluded, ["user:Bob", "user:ann"]);
        assert_eq!(second.message, first.message, "nobody is told twice");

        run.approve("user:cat", |g| g == "group:security").unwrap();
        assert!(
            matches!(&run_changes(&run)[..], [Change::Withdraw { key, .. }] if *key == first.key)
        );
    }

    #[test]
    fn the_requester_hears_how_a_run_ended_unless_they_ended_it() {
        let mut failed = run(&[]);
        assert!(run_changes(&failed).is_empty(), "nothing to say yet");
        failed.fail("exit 1\u{202e}\u{7}\ncaf\u{e9}");
        let changes = run_changes(&failed);
        let n = put(&changes[0]);
        assert_eq!(n.recipients, ["user:ann"]);
        assert_eq!(n.message["title"], "restart on service:web failed");
        assert_eq!(n.message["body"], "exit 1\ncafé");
        assert_eq!(n.message["severity"], "high");
        assert_eq!(changes, run_changes(&failed));

        for (by, notified) in [("user:Ann", false), ("user:admin", true)] {
            let mut cancelled = run(&["group:sre"]);
            cancelled.cancel(&timestamp(), by);
            let changes = run_changes(&cancelled);
            assert!(matches!(changes[0], Change::Withdraw { .. }));
            assert_eq!(changes.len() == 2, notified, "{by}");
        }
    }

    #[test]
    fn a_connector_message_is_checked_before_it_is_sent() {
        let send = |m: Value| from_messages("pager", true, &[m]);
        let sent = send(
            json!({"type": "notification", "id": "inc-1", "entity": "service:web",
            "title": " Web is\tdown\u{202e} ", "link": "https://status.example/1"}),
        )
        .unwrap();
        let n = put(&sent[0]);
        assert_eq!(n.source, "connector:pager");
        assert_eq!(n.recipients, [OWNER]);
        assert_eq!(
            n.message,
            json!({"title": "Web is down", "severity": "normal", "link": "https://status.example/1"})
        );
        assert!(n.message.get("event").is_none(), "only the portal sets it");
        for (field, value) in [
            ("title", "\u{200f}\u{7}"),
            ("link", "javascript:alert(1)"),
            ("link", "https://portal.example@evil.example/"),
        ] {
            let mut bad =
                json!({"type": "notification", "id": "x", "entity": "service:web", "title": "t"});
            bad[field] = json!(value);
            let e = send(bad).unwrap_err();
            assert!(e.starts_with(&format!("message 0/{field}: ")), "{e}");
        }
        let gone = send(json!({"type": "notification", "id": "inc-1", "withdrawn": true})).unwrap();
        assert!(matches!(&gone[0], Change::Withdraw { key, .. } if key == "inc-1"));
        let e = from_messages(
            "pager",
            false,
            &[json!({"type": "log"}), json!({"type": "notification"})],
        )
        .unwrap_err();
        assert!(e.contains("message 1") && e.contains("notify: true"), "{e}");
    }

    #[test]
    fn long_text_is_cut_on_a_character() {
        assert_eq!(text("héllo wörld", 6), "héllo…");
        assert_eq!(text("short", 6), "short");
    }
}
