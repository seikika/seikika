//! The portal's inbox (docs/design/notifications.md §8): what waits on the caller and what
//! happened to what they asked for, from this portal's action runs and from connectors.
//!
//! A notification is stored once and addressed; nothing is copied per person. Each read works out
//! which addresses reach the caller (their groups, the entities they own) from the current
//! snapshot, then drops what they may not view, so losing access also removes the notification.

use crate::access::Caller;
use crate::routes::{problem, synchronizing};
use crate::state::{AppState, Published};
use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use seikika_store::StoreError;
use seikika_store::notifications::{Addressed, Change, Entry, FileInbox, Query as Select};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

mod announce;
mod campaign;
mod compose;
mod email;
mod message;
mod outside;
pub(crate) mod settings;
mod webhook;
pub(crate) use campaign::reminder_loop;
pub(crate) use compose::{from_messages, run_changes};
pub(crate) use outside::{Outside, delivery_loop, status as delivery_status};
use settings::settings_of;
pub use webhook::{Internal, parse_internal};

/// Most notifications one read returns, and the default.
const PAGE_LIMIT: usize = 200;
const PAGE_DEFAULT: usize = 50;
/// The unread count stops here and says there are more.
const COUNT_LIMIT: usize = 100;
/// Rows read from storage at a time, and how many times one request asks for more because the
/// caller could not view what came back.
const SCAN: i64 = 200;
const SCANS: usize = 10;

/// The routes of the inbox: list, unread count, and what the caller has read.
pub fn routes() -> axum::Router<Arc<AppState>> {
    use axum::routing::{delete, get, post};
    axum::Router::new()
        .route("/v1/notifications", get(list))
        .route("/v1/notifications/unread", get(unread))
        .route("/v1/notifications/read", post(mark))
        .route(
            "/v1/notifications/settings",
            get(settings::show).post(settings::change),
        )
        .route("/v1/announcements", post(announce::announce))
        .route("/v1/announcements/{id}", delete(announce::withdraw))
}

fn files(s: &AppState) -> FileInbox {
    FileInbox::new(&crate::actions::served_dir(&s.manifest.portal.name))
}

/// Run a file operation off the async threads.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| StoreError::Io(e.to_string()))?
}

/// Write a connector's notifications, as the leader of `term` where instances share a database. The
/// same change twice, here or on another instance, is one notification.
pub(crate) async fn send(
    s: &AppState,
    term: Option<i64>,
    changes: Vec<Change>,
) -> Result<(), StoreError> {
    if changes.is_empty() {
        return Ok(());
    }
    let portal = s.manifest.portal.name.clone();
    if let Some(pg) = &s.pg {
        return match term {
            Some(term) => pg.notify_as_leader(&portal, term, &changes).await,
            None => pg.notify(&portal, &changes).await,
        };
    }
    let inbox = files(s);
    blocking(move || {
        crate::actions::private_directory(&crate::actions::served_dir(&portal))
            .map_err(StoreError::Io)?;
        inbox.notify(&portal, &changes)
    })
    .await
}

async fn addressed(s: &AppState) -> Result<Addressed, StoreError> {
    if let Some(pg) = &s.pg {
        return pg.notification_addresses(&s.manifest.portal.name).await;
    }
    let inbox = files(s);
    blocking(move || inbox.addresses()).await
}

async fn select(s: &AppState, q: &Select) -> Result<Vec<Entry>, StoreError> {
    if let Some(pg) = &s.pg {
        return pg.notifications(&s.manifest.portal.name, q).await;
    }
    let (inbox, q) = (files(s), q.clone());
    blocking(move || inbox.list(&q)).await
}

async fn record_read(
    s: &AppState,
    reader: &str,
    seen: Vec<(String, i64)>,
    read: bool,
) -> Result<(), StoreError> {
    if seen.is_empty() {
        return Ok(());
    }
    if let Some(pg) = &s.pg {
        return pg
            .mark_notifications(&s.manifest.portal.name, reader, &seen, read)
            .await;
    }
    let (inbox, reader) = (files(s), reader.to_owned());
    blocking(move || {
        // Nothing has been sent yet, so there is nothing to mark (and maybe no directory).
        if inbox.is_empty()? {
            return Ok(());
        }
        inbox.mark(&reader, &seen, read)
    })
    .await
}

/// Once an hour, drop notifications past their retention. Every instance may do it.
pub(crate) async fn expiry_loop(s: Arc<AppState>) {
    loop {
        let expired = if let Some(pg) = &s.pg {
            pg.expire_notifications(&s.manifest.portal.name)
                .await
                .map(drop)
        } else {
            let inbox = files(&s);
            blocking(move || {
                if inbox.is_empty()? {
                    return Ok(());
                }
                inbox.expire()
            })
            .await
        };
        if let Err(e) = expired {
            tracing::warn!(error = %e, "could not drop old notifications");
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}

fn unavailable(e: StoreError) -> Response {
    tracing::error!(error = %e, "notification storage unavailable");
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "notifications-unavailable",
        "the inbox is unavailable; try again",
    )
}

/// The group or user that hears about an entity: its `ownership`, or an `owner` field that holds
/// the id of a group or user, which is where a catalog imported from Backstage keeps it.
pub(crate) fn owner_of<'a>(p: &'a Published, entity: &str) -> Option<&'a str> {
    let fields = &p.derived.entities.get(entity)?.fields;
    match fields.get("ownership") {
        Some(ownership) => ownership["owner"].as_str(),
        None => fields
            .get("owner")?
            .as_str()
            .filter(|id| crate::view::principal(id)),
    }
}

/// The part of the inbox addressed to the caller: their own id, everyone, the groups they belong
/// to and the entities they or those groups own, all as of `p`.
async fn addressed_to(s: &AppState, caller: &Caller, p: &Published) -> Result<Select, Response> {
    let used = addressed(s).await.map_err(unavailable)?;
    let owners: BTreeMap<&str, &str> = used
        .owned
        .iter()
        .filter_map(|e| Some((e.as_str(), owner_of(p, e)?)))
        .collect();
    let groups: BTreeSet<String> = used
        .groups
        .iter()
        .map(String::as_str)
        .chain(owners.values().copied())
        .filter_map(|a| a.strip_prefix("group:"))
        .map(str::to_owned)
        .collect();
    let groups: Vec<String> = groups.into_iter().collect();
    let mine = s.member_groups(&caller.user, &groups).await?;
    let owned = owners
        .into_iter()
        .filter(|(_, owner)| {
            owner.eq_ignore_ascii_case(&caller.user)
                || owner
                    .strip_prefix("group:")
                    .is_some_and(|g| mine.contains(g))
        })
        .map(|(entity, _)| entity.to_owned())
        .collect();
    Ok(Select {
        reader: caller.user.clone(),
        groups: mine.into_iter().map(|g| format!("group:{g}")).collect(),
        owned,
        ..Default::default()
    })
}

/// Keep what the caller may see. Someone's own run is always theirs to read, as `GET
/// /v1/runs/{id}` allows. A reminder of a campaign needs something the caller may see that still falls
/// short. Everything else needs the right to view an entity in the catalog.
async fn visible(
    s: &AppState,
    caller: &Caller,
    p: &Published,
    entries: Vec<Entry>,
) -> Result<Vec<Entry>, Response> {
    let (reminders, entries): (Vec<Entry>, Vec<Entry>) = entries
        .into_iter()
        .partition(|e| e.message["event"] == campaign::CAMPAIGN);
    let mut current = Vec::new();
    for reminder in reminders {
        current.extend(campaign::current(s, caller, p, reminder).await?);
    }
    let ids: BTreeSet<&str> = entries
        .iter()
        .map(|e| e.entity.as_str())
        .filter(|id| p.derived.entities.contains_key(*id))
        .collect();
    let ids: Vec<&str> = ids.into_iter().collect();
    let seen = s.visibility(caller, &ids).await?;
    let viewable: BTreeSet<String> = ids
        .iter()
        .zip(seen)
        .filter(|(_, v)| v.view)
        .map(|(id, _)| (*id).to_owned())
        .collect();
    current.extend(entries.into_iter().filter(|e| {
        match e.message["event"].as_str() {
            // Everyone who can sign in hears an announcement. It is about no entity.
            Some(compose::RUN_FINISHED | announce::ANNOUNCEMENT) => true,
            // Without an authorization model nobody is known to be in a group, so a group
            // approver is nobody (`actions::memberships`) and only a named one is waited on.
            Some(compose::APPROVAL) if s.authz.is_none() => {
                viewable.contains(&e.entity)
                    && e.recipients
                        .iter()
                        .any(|r| r.eq_ignore_ascii_case(&caller.user))
            }
            _ => viewable.contains(&e.entity),
        }
    }));
    current.sort_by_key(|e| std::cmp::Reverse(e.revision));
    Ok(current)
}

struct Page {
    entries: Vec<Entry>,
    /// Where to continue, when there may be more.
    next: Option<i64>,
}

async fn page(
    s: &AppState,
    caller: &Caller,
    p: &Published,
    mut q: Select,
    limit: usize,
) -> Result<Page, Response> {
    q.limit = SCAN;
    let mut entries = Vec::new();
    for _ in 0..SCANS {
        let rows = select(s, &q).await.map_err(unavailable)?;
        let last = (rows.len() as i64 == SCAN)
            .then(|| rows.last().map(|e| e.revision))
            .flatten();
        entries.extend(visible(s, caller, p, rows).await?);
        if entries.len() > limit {
            entries.truncate(limit);
            let next = entries.last().map(|e| e.revision);
            return Ok(Page { entries, next });
        }
        if last.is_none() {
            return Ok(Page {
                entries,
                next: None,
            });
        }
        q.before = last;
    }
    Ok(Page {
        entries,
        next: q.before,
    })
}

/// The caller and the snapshot their inbox is read against.
async fn context(s: &AppState, headers: &HeaderMap) -> Result<(Caller, Arc<Published>), Response> {
    let caller = s.caller(headers).await?;
    Ok((caller, s.snapshot().ok_or_else(synchronizing)?))
}

/// Query of `GET /v1/notifications`.
#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    unread: bool,
    before: Option<i64>,
    limit: Option<usize>,
}

fn document(e: Entry, muted: &[String]) -> Value {
    let mut doc = e.message;
    doc["id"] = json!(e.id);
    doc["revision"] = json!(e.revision);
    doc["entity"] = json!(e.entity);
    doc["at"] = json!(seikika_connect::hub::rfc3339(
        u64::try_from(e.at).unwrap_or_default()
    ));
    doc["read"] = json!(e.read);
    doc["muted"] = json!(muted.contains(&e.source));
    doc["source"] = match e.source.strip_prefix("connector:") {
        Some(name) => json!({"type": "connector", "name": name}),
        None => json!({"type": "portal"}),
    };
    doc
}

async fn muted(s: &AppState, caller: &Caller) -> Result<Vec<String>, Response> {
    let settings = settings_of(s, &caller.user).await.map_err(unavailable)?;
    Ok(settings.muted)
}

fn private(body: Value) -> Response {
    (
        [(axum::http::header::CACHE_CONTROL, "private, no-store")],
        Json(body),
    )
        .into_response()
}

/// `GET /v1/notifications?unread=&before=&limit=` — the caller's inbox, newest first. `next` is
/// the `before` of the following page. What a muted sender sent is there, but not among `unread`.
pub async fn list(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<ListQuery>,
) -> Response {
    let (caller, p) = match context(&s, &headers).await {
        Ok(pair) => pair,
        Err(r) => return r,
    };
    crate::graphql::published(
        crate::graphql::Read::guarded(s, caller, p),
        crate::graphql::documents::INBOX,
        json!({"unread":q.unread,"before":q.before,"limit":q.limit}),
    )
    .await
}

pub(crate) async fn list_data(
    read: &crate::graphql::Read,
    unread: bool,
    before: Option<i64>,
    limit: Option<usize>,
) -> Result<Value, Response> {
    let crate::graphql::Read {
        state: s,
        snapshot: p,
        caller,
        ..
    } = read;
    let muted = muted(s, caller).await?;
    let select = Select {
        unread_only: unread,
        muted: if unread { muted.clone() } else { vec![] },
        before,
        ..addressed_to(s, caller, p).await?
    };
    let limit = limit.unwrap_or(PAGE_DEFAULT).clamp(1, PAGE_LIMIT);
    let page = page(s, caller, p, select, limit).await?;
    let items: Vec<Value> = page
        .entries
        .into_iter()
        .map(|e| document(e, &muted))
        .collect();
    Ok(json!({"notifications":items,"next":page.next}))
}

/// `GET /v1/notifications/unread` — how many the caller has not read, up to a limit; `more` says
/// the count stopped there. `announcement` is the banner to show, if any, and `announces` whether
/// the caller may write one.
pub async fn unread(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let (caller, p) = match context(&s, &headers).await {
        Ok(pair) => pair,
        Err(r) => return r,
    };
    crate::graphql::published(
        crate::graphql::Read::guarded(s, caller, p),
        crate::graphql::documents::UNREAD,
        Value::Null,
    )
    .await
}

pub(crate) async fn unread_data(read: &crate::graphql::Read) -> Result<Value, Response> {
    let crate::graphql::Read {
        state: s,
        snapshot: p,
        caller,
        ..
    } = read;
    let select = Select {
        unread_only: true,
        muted: muted(s, caller).await?,
        ..addressed_to(s, caller, p).await?
    };
    let announced = Select {
        event: Some(announce::ANNOUNCEMENT.into()),
        ..select.clone()
    };
    let page = page(s, caller, p, select, COUNT_LIMIT).await?;
    let now = seikika_connect::hub::now();
    let mut banner = page
        .entries
        .iter()
        .find(|e| announce::current(e, now))
        .cloned();
    // The count stops at a limit, and an announcement can be older than all it counted.
    if banner.is_none() && page.next.is_some() {
        let older = self::page(s, caller, p, announced, COUNT_LIMIT).await?;
        banner = older
            .entries
            .into_iter()
            .find(|e| announce::current(e, now));
    }
    let banner = banner.map(|e| document(e, &[]));
    Ok(
        json!({"unread":page.entries.len(),"more":page.next.is_some(),"announcement":banner,"announces":caller.reader.admin}),
    )
}

/// A notification at the revision the reader saw.
#[derive(Deserialize)]
pub struct Seen {
    id: String,
    revision: i64,
}

/// Body of `POST /v1/notifications/read`: some notifications, or everything `through` a revision.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkBody {
    #[serde(default)]
    notifications: Vec<Seen>,
    through: Option<i64>,
    /// `false` marks the listed notifications unread again.
    #[serde(default = "yes")]
    read: bool,
}

fn yes() -> bool {
    true
}

/// `POST /v1/notifications/read` — record what the caller has read. It changes only their own
/// marks, and says nothing about ids they cannot see.
pub async fn mark(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<MarkBody>,
) -> Response {
    let (caller, p) = match context(&s, &headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    if body.notifications.len() > PAGE_LIMIT || (body.through.is_some() && !body.read) {
        return problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid-marks",
            format!("name at most {PAGE_LIMIT} notifications; `through` only marks as read"),
        );
    }
    let named = body
        .notifications
        .into_iter()
        .map(|n| (n.id, n.revision))
        .collect();
    if let Err(e) = record_read(&s, &caller.user, named, body.read).await {
        return unavailable(e);
    }
    if let Some(through) = body.through
        && let Err(r) = mark_through(&s, &caller, &p, through).await
    {
        return r;
    }
    StatusCode::NO_CONTENT.into_response()
}

/// Mark what the caller can see up to `through`. What they cannot see now stays unread, so it is
/// still new if they gain access.
async fn mark_through(
    s: &AppState,
    caller: &Caller,
    p: &Published,
    through: i64,
) -> Result<(), Response> {
    let mut select = Select {
        unread_only: true,
        before: Some(through.saturating_add(1)),
        ..addressed_to(s, caller, p).await?
    };
    loop {
        let page = page(s, caller, p, select.clone(), PAGE_LIMIT).await?;
        let seen = page.entries.into_iter().map(|e| (e.id, e.revision));
        record_read(s, &caller.user, seen.collect(), true)
            .await
            .map_err(unavailable)?;
        if page.next.is_none() {
            return Ok(());
        }
        select.before = page.next;
    }
}
