//! Announcements: what a portal administrator tells everyone. One is a notification to everyone
//! that is not about an entity, so the inbox, its read marks and its webhooks carry it. The newest
//! one that a reader has not read is a banner on each page until its `until`.

use super::compose::{self, text, web_link};
use super::{private, send, unavailable};
use crate::access::Caller;
use crate::routes::problem;
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use seikika_connect::hub::{now, parse_rfc3339, rfc3339};
use seikika_store::notifications::{Change, EVERYONE, Entry, Notification};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

/// `event` of an announcement.
pub(super) const ANNOUNCEMENT: &str = "announcement";
const MAX_TITLE: usize = 200;
const MAX_BODY: usize = 2000;

/// Body of `POST /v1/announcements`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Announcement {
    title: String,
    #[serde(default)]
    body: String,
    link: Option<String>,
    /// When the banner goes, as an RFC 3339 time. The announcement stays in the inbox.
    until: Option<String>,
}

impl Announcement {
    fn message(&self, by: &str) -> Result<serde_json::Value, String> {
        let title = text(&self.title, MAX_TITLE).replace('\n', " ");
        if title.is_empty() {
            return Err("/title: an announcement needs a title a person can read".into());
        }
        let mut message =
            json!({"event": ANNOUNCEMENT, "title": title, "severity": "normal", "by": by});
        let body = text(&self.body, MAX_BODY);
        if !body.is_empty() {
            message["body"] = json!(body);
        }
        if let Some(link) = &self.link {
            message["link"] = json!(web_link(link)?);
        }
        if let Some(until) = &self.until {
            let at = parse_rfc3339(until).filter(|at| *at > now());
            let at = at.ok_or("/until: use an RFC 3339 time that is still to come")?;
            message["until"] = json!(rfc3339(at));
        }
        Ok(message)
    }
}

/// The key of the announcement with this id. The prefix keeps the routes below from reaching the
/// portal's other notifications, such as an approval request.
fn key(id: &str) -> String {
    format!("{ANNOUNCEMENT}:{id}")
}

async fn administrator(s: &AppState, headers: &HeaderMap) -> Result<Caller, Response> {
    let caller = s.caller(headers).await?;
    if caller.reader.admin {
        return Ok(caller);
    }
    let why = format!("{} is not a portal admin", caller.user);
    Err(problem(StatusCode::FORBIDDEN, "forbidden", why))
}

/// `POST /v1/announcements` — tell everyone who can sign in. Only a portal administrator may.
pub async fn announce(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Announcement>,
) -> Response {
    let caller = match administrator(&s, &headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let mut message = match body.message(&caller.user) {
        Ok(m) => m,
        Err(why) => {
            return problem(
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid-announcement",
                why,
            );
        }
    };
    let id = seikika_exec::run::new_id("ann");
    message["announcement"] = json!(id);
    crate::audit::note(|n| n.target = Some(id.clone()));
    let change = Change::Put(Notification {
        source: compose::PORTAL.into(),
        key: key(&id),
        recipients: vec![EVERYONE.into()],
        excluded: vec![],
        entity: s.manifest.portal.owner.clone(),
        message,
        kept: false,
    });
    match send(&s, None, vec![change]).await {
        Ok(()) => (StatusCode::CREATED, private(json!({"id": id}))).into_response(),
        Err(e) => unavailable(e),
    }
}

/// `DELETE /v1/announcements/{id}` — take an announcement back from every inbox.
pub async fn withdraw(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = administrator(&s, &headers).await {
        return r;
    }
    let change = Change::Withdraw {
        source: compose::PORTAL.into(),
        key: key(&id),
    };
    match send(&s, None, vec![change]).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => unavailable(e),
    }
}

pub(super) fn is(entry: &Entry) -> bool {
    entry.message["event"] == ANNOUNCEMENT
}

/// Whether it is still a banner at `now`.
pub(super) fn current(entry: &Entry, now: u64) -> bool {
    let until = entry.message["until"].as_str().and_then(parse_rfc3339);
    is(entry) && until.is_none_or(|until| until > now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(given: serde_json::Value) -> Result<serde_json::Value, String> {
        serde_json::from_value::<Announcement>(given)
            .unwrap()
            .message("user:ann")
    }

    #[test]
    fn an_announcement_is_checked_before_it_is_sent() {
        let sent = message(json!({"title": " Freeze\u{202e}\n now ", "body": "",
            "until": "2999-01-01T00:00:00Z"}))
        .unwrap();
        assert_eq!(sent["title"], "Freeze  now");
        assert_eq!(sent.get("body"), None);
        assert_eq!(sent["by"], "user:ann");
        for (field, value) in [
            ("title", "\u{7}"),
            ("link", "javascript:alert(1)"),
            ("until", "2001-01-01T00:00:00Z"),
            ("until", "tomorrow"),
        ] {
            let mut bad = json!({"title": "t"});
            bad[field] = json!(value);
            let why = message(bad).unwrap_err();
            assert!(why.starts_with(&format!("/{field}: ")), "{why}");
        }
    }

    #[test]
    fn a_banner_ends_and_only_an_announcement_is_one() {
        let entry = |message| Entry {
            id: "ntf_1".into(),
            source: "portal".into(),
            revision: 1,
            recipients: vec![],
            entity: "group:sre".into(),
            message,
            at: 0,
            read: false,
        };
        let until = entry(json!({"event": "announcement", "until": "2026-12-26T00:00:00Z"}));
        assert!(current(&until, 0));
        assert!(!current(&until, 4_000_000_000));
        assert!(current(
            &entry(json!({"event": "announcement"})),
            4_000_000_000
        ));
        assert!(!current(&entry(json!({"event": "approval"})), 0));
    }
}
