//! Reminders of a campaign (docs/design/campaigns.md §3.5): on the days its `reminders` name, each
//! owner with something that falls short is told.
//!
//! What is stored says only which campaign, which owner and which day. It is the same on every
//! instance and at every hour, so sending it again changes nothing. What the owner still has to do
//! is worked out when the reminder is read or emailed: one that is done, or whose campaign is over,
//! is not there.

use super::compose::{PORTAL, text};
use super::{owner_of, send};
use crate::access::{Caller, Visibility};
use crate::reads::reads_campaign;
use crate::state::{AppState, Published};
use axum::response::Response;
use seikika_connect::hub::{parse_rfc3339, rfc3339};
use seikika_derive::{campaign_status, utc_ymd_today};
use seikika_model::manifest::Campaign;
use seikika_store::notifications::{Change, Entry, Notification};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// `event` of a reminder.
pub(super) const CAMPAIGN: &str = "campaign";
/// How often each instance looks for reminders that are due.
const EVERY: Duration = Duration::from_secs(300);
/// Days after its day on which a reminder still goes to an owner who was not told. Shorter than
/// the inbox's retention, so one that expired is not sent again.
const LATE: u64 = 14;
/// A reminder is of high severity from this many days before the end.
const URGENT: u64 = 7;
/// How many of the owner's entities a reminder names.
const NAMED: usize = 5;
const DAY: u64 = 86_400;

/// Days since the epoch of a `YYYY-MM-DD` date.
fn day(date: &str) -> Option<u64> {
    parse_rfc3339(&format!("{date}T00:00:00Z")).map(|at| at / DAY)
}

fn date(day: u64) -> String {
    rfc3339(day * DAY)[..10].to_owned()
}

/// The newest day on which `c` reminds, up to `today`, if it is recent enough to send.
fn due(c: &Campaign, today: u64) -> Option<u64> {
    let reminders = c.reminders.as_ref()?;
    let start = c.start.as_deref().and_then(day);
    let end = c.end.as_deref().and_then(day);
    let before = |days: &u16| end?.checked_sub(u64::from(*days));
    reminders
        .days_before
        .iter()
        .filter_map(before)
        .chain(start.filter(|_| reminders.start))
        .filter(|day| *day <= today && *day + LATE > today)
        .max()
}

/// Whether owners may learn how their entities stand in `c`. A campaign over a scorecard that is
/// kept from them reminds nobody.
fn owners_may_know(s: &AppState, c: &Campaign) -> bool {
    let owner = Visibility {
        view: true,
        details: true,
    };
    reads_campaign(&s.manifest, c, owner, false)
}

/// What the reminder of `c` for `owner` says on its day `day`.
fn reminder(c: &Campaign, owner: &str, day_sent: u64) -> Notification {
    let title = c.title.as_deref().unwrap_or(&c.name);
    let end = c.end.as_deref().and_then(day);
    let (title, severity) = match end {
        Some(end) => (
            format!("{title}: due by {}", date(end)),
            if end.saturating_sub(day_sent) <= URGENT {
                "high"
            } else {
                "normal"
            },
        ),
        None => (format!("{title} has started"), "normal"),
    };
    let day_sent = date(day_sent);
    Notification {
        source: PORTAL.into(),
        key: format!("{CAMPAIGN}:{}:{day_sent}:{owner}", c.name),
        recipients: vec![owner.to_owned()],
        excluded: vec![],
        entity: owner.to_owned(),
        message: json!({"event": CAMPAIGN, "campaign": c.name, "day": day_sent,
            "title": title, "severity": severity}),
        kept: false,
    }
}

/// The reminders due `today`: one for each owner of something that falls short.
fn reminders(s: &AppState, p: &Published, today: &str) -> Vec<Change> {
    let mut changes = Vec::new();
    for c in &s.manifest.campaigns {
        let Some(on) = day(today).and_then(|today| due(c, today)) else {
            continue;
        };
        if campaign_status(c, today) != "active" || !owners_may_know(s, c) {
            continue;
        }
        let Some(progress) = p.derived.campaigns.get(&c.name) else {
            continue;
        };
        let owners: BTreeSet<&str> = progress
            .entities
            .iter()
            .filter(|(_, standing)| !standing.meeting)
            .filter_map(|(id, _)| owner_of(p, id))
            .collect();
        changes.extend(
            owners
                .into_iter()
                .map(|owner| Change::Put(reminder(c, owner, on))),
        );
    }
    changes
}

/// Send what is due, on every instance: the same reminder twice is one.
pub(crate) async fn reminder_loop(s: Arc<AppState>) {
    if s.manifest.campaigns.iter().all(|c| c.reminders.is_none()) {
        return;
    }
    loop {
        // Until every source was read once, an entity can fall short only because of what is missing.
        let read = s
            .snapshot()
            .filter(|p| crate::connectors::reading(&s, p.input_version) == 0);
        let wait = match read {
            Some(p) => {
                let changes = reminders(&s, &p, &utc_ymd_today());
                if let Err(e) = send(&s, None, changes).await {
                    tracing::warn!(error = %e, "could not send campaign reminders");
                }
                EVERY
            }
            None => Duration::from_secs(5),
        };
        tokio::time::sleep(wait).await;
    }
}

/// The reminder with what its owner still has to do and `caller` may see, or `None` when that is
/// nothing or the campaign is over.
pub(super) async fn current(
    s: &AppState,
    caller: &Caller,
    p: &Published,
    mut entry: Entry,
) -> Result<Option<Entry>, Response> {
    let named = entry.message["campaign"].as_str();
    let campaign = named.and_then(|n| s.manifest.campaigns.iter().find(|c| c.name == n));
    let progress = named.and_then(|n| p.derived.campaigns.get(n));
    let (Some(c), Some(progress)) = (campaign, progress) else {
        return Ok(None);
    };
    if campaign_status(c, &utc_ymd_today()) != "active" {
        return Ok(None);
    }
    let Some(owner) = entry.recipients.first() else {
        return Ok(None);
    };
    let theirs: Vec<(&str, bool)> = progress
        .entities
        .iter()
        .filter(|(id, _)| owner_of(p, id).is_some_and(|o| o.eq_ignore_ascii_case(owner)))
        .map(|(id, standing)| (id.as_str(), standing.meeting))
        .collect();
    let ids: Vec<&str> = theirs.iter().map(|(id, _)| *id).collect();
    let seen = s.visibility(caller, &ids).await?;
    let theirs: Vec<(&str, bool)> = theirs
        .into_iter()
        .zip(seen)
        .filter(|(_, v)| reads_campaign(&s.manifest, c, *v, caller.admin))
        .map(|(entity, _)| entity)
        .collect();
    let short: Vec<&str> = theirs
        .iter()
        .filter(|(_, meeting)| !meeting)
        .map(|(id, _)| *id)
        .collect();
    if short.is_empty() {
        return Ok(None);
    }
    let short: Vec<&str> = short.into_iter().map(|id| called(p, id)).collect();
    entry.message["body"] = json!(text(&still_to_do(&short, theirs.len()), 500));
    Ok(Some(entry))
}

/// What people call an entity: its title, or the last part of its id.
fn called<'a>(p: &'a Published, id: &'a str) -> &'a str {
    let titled = p.derived.entities.get(id).and_then(|e| {
        let title = e.fields.get("title")?.as_str()?;
        (!title.trim().is_empty()).then_some(title)
    });
    titled.unwrap_or_else(|| id.rsplit([':', '/']).next().unwrap_or(id))
}

fn still_to_do(short: &[&str], owned: usize) -> String {
    let named = short[..short.len().min(NAMED)].join(", ");
    let more = match short.len() - short.len().min(NAMED) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!("{} of {owned} still to do: {named}{more}", short.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn campaign(edit: serde_json::Value) -> Campaign {
        let mut c = json!({"name": "silver", "owner": "group:sre", "start": "2026-11-01",
            "end": "2026-12-31", "includes": [{"scorecard": "prod", "atLeast": "silver"}],
            "reminders": {"start": true, "daysBefore": [14, 3]}});
        for (key, value) in edit.as_object().unwrap() {
            c[key] = value.clone();
        }
        serde_json::from_value(c).unwrap()
    }

    fn on(c: &Campaign, today: &str) -> Option<String> {
        due(c, day(today).unwrap()).map(date)
    }

    #[test]
    fn the_newest_day_that_came_is_due_for_two_weeks() {
        let c = campaign(json!({}));
        for (today, expected) in [
            ("2026-10-31", None),
            ("2026-11-01", Some("2026-11-01")),
            ("2026-11-14", Some("2026-11-01")),
            ("2026-11-15", None),
            ("2026-12-17", Some("2026-12-17")),
            ("2026-12-27", Some("2026-12-17")),
            ("2026-12-28", Some("2026-12-28")),
        ] {
            assert_eq!(on(&c, today).as_deref(), expected, "{today}");
        }
        let quiet = campaign(json!({"reminders": null}));
        assert_eq!(on(&quiet, "2026-12-28"), None);
        let late = campaign(json!({"reminders": {"daysBefore": [3]}}));
        assert_eq!(on(&late, "2026-11-01"), None, "the start is not asked for");
    }

    #[test]
    fn a_reminder_is_the_same_until_the_next_day_it_names() {
        let c = campaign(json!({"title": "Services to silver"}));
        let first = reminder(&c, "group:pay", day("2026-12-17").unwrap());
        assert_eq!(first.recipients, ["group:pay"]);
        assert_eq!(
            first.message["title"],
            "Services to silver: due by 2026-12-31"
        );
        assert_eq!(first.message["severity"], "normal");
        assert_eq!(first, reminder(&c, "group:pay", day("2026-12-17").unwrap()));
        let last = reminder(&c, "group:pay", day("2026-12-28").unwrap());
        assert_ne!(last.key, first.key);
        assert_eq!(last.message["severity"], "high");
        let open = campaign(json!({"end": null, "reminders": {"start": true}}));
        let started = reminder(&open, "group:pay", day("2026-11-01").unwrap());
        assert_eq!(started.message["title"], "silver has started");
    }

    #[test]
    fn a_reminder_names_a_few_and_counts_the_rest() {
        assert_eq!(still_to_do(&["a", "b"], 9), "2 of 9 still to do: a, b");
        assert_eq!(
            still_to_do(&["a", "b", "c", "d", "e", "f", "g"], 7),
            "7 of 7 still to do: a, b, c, d, e and 2 more"
        );
    }
}
