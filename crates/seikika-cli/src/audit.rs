//! `seikika audit`: read a portal's audit log, or copy it to another system.

use crate::client::Target;
use serde_json::Value;
use std::io::Write as _;
use std::process::ExitCode;

/// Which events to read.
#[derive(clap::Args)]
pub struct Select {
    /// Print every event after this `seq`, the oldest first. A job that copies the log starts at 0
    /// and goes on from the last `seq` that it printed. Without this, print the newest events.
    #[arg(long)]
    after: Option<i64>,
    /// Only this kind of event, such as `sign-in`, `read` or `action.run`.
    #[arg(long)]
    event: Option<String>,
    /// Only what ended this way: success, refused, failed or unknown.
    #[arg(long)]
    outcome: Option<String>,
    /// Only what this person did, such as `user:ana`.
    #[arg(long)]
    actor: Option<String>,
    /// Only what was done to this, such as an entity, a run or `token:3f1c0a9b2d4e`.
    #[arg(long)]
    target: Option<String>,
    /// Only events from this time on, such as 2027-01-31T09:00:00Z.
    #[arg(long)]
    since: Option<String>,
    /// Only events before this time.
    #[arg(long)]
    until: Option<String>,
    /// How many of the newest events to print, up to 1000. With --after, how many to ask for at
    /// once.
    #[arg(long)]
    limit: Option<u32>,
}

impl Select {
    fn query(&self, after: Option<i64>) -> Vec<(&'static str, String)> {
        let limit = self.limit.or(after.map(|_| 1000));
        let named = [
            ("after", after.map(|at| at.to_string())),
            ("event", self.event.clone()),
            ("outcome", self.outcome.clone()),
            ("actor", self.actor.clone()),
            ("target", self.target.clone()),
            ("since", self.since.clone()),
            ("until", self.until.clone()),
            ("limit", limit.map(|limit| limit.to_string())),
        ];
        let given = named.into_iter();
        given.filter_map(|(k, v)| Some((k, v?))).collect()
    }
}

/// Print the events, as text or as one JSON document on each line.
pub fn run(target: &Target, select: &Select, output: &str) -> ExitCode {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    match rt.block_on(read(target, select, output == "json")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

async fn read(target: &Target, select: &Select, json: bool) -> Result<(), String> {
    let client = reqwest::Client::new();
    let url = format!("{}/v1/audit", target.url);
    let mut after = select.after;
    loop {
        let request = client.get(&url).query(&select.query(after));
        let page = target.answer(request).await?;
        let events = page["events"].as_array();
        let events = events.ok_or("the portal's answer is no audit log")?;
        let mut out = std::io::stdout().lock();
        for event in events {
            let line = if json { event.to_string() } else { text(event) };
            // Whoever read this has seen enough.
            if writeln!(out, "{line}").is_err() {
                return Ok(());
            }
        }
        let (Some(_), Some(next), false) = (after, page["next"].as_i64(), events.is_empty()) else {
            return Ok(());
        };
        after = Some(next);
    }
}

/// An event in one line for a person.
fn text(event: &Value) -> String {
    let actor = &event["actor"];
    let named = |name: &str| actor[name].as_str().map(str::to_owned);
    // As `--actor` takes it: a name from elsewhere may look like a catalog user's.
    let subject = || named("subject").map(|subject| format!("subject:{subject}"));
    let who = named("user")
        .or_else(subject)
        .or_else(|| named("credential"));
    let word = |name: &str| event[name].as_str().unwrap_or("-").to_owned();
    let mut line = vec![
        word("at"),
        word("outcome"),
        word("event"),
        who.unwrap_or_else(|| "-".into()),
        word("target"),
    ];
    line.extend(event["reason"].as_str().map(str::to_owned));
    let count = event["count"].as_u64().filter(|count| *count > 1);
    line.extend(count.map(|count| format!("{count} times")));
    line.join("\t")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_line_names_whoever_is_known() {
        let mut event = json!({"at": "2027-01-31T09:00:00.000Z", "event": "read", "count": 3,
            "outcome": "refused", "reason": "invalid-credentials", "target": "service:a",
            "actor": {"method": "pat", "credential": "3f1c0a9b2d4e"}});
        assert_eq!(
            text(&event),
            "2027-01-31T09:00:00.000Z\trefused\tread\t3f1c0a9b2d4e\tservice:a\tinvalid-credentials\t3 times"
        );
        event["actor"] = json!({"method": "oidc", "subject": "user:dave"});
        assert!(text(&event).contains("\tread\tsubject:user:dave\t"));
        event["actor"] = Value::Null;
        assert!(text(&event).contains("\tread\t-\tservice:a"));
    }
}
