//! How results changed over time (docs/design/dashboards.md §5): a day by day count for a
//! scorecard or a campaign, and the changes of one entity.
//!
//! What each entity scored is recorded by day. A read counts the entities that the caller may see
//! now, so a count over time shows nobody more than the scorecard itself does. An entity that left
//! the catalog is in no count.

use crate::access::{Caller, Guard, Visibility};
use crate::connectors::reading;
use crate::graphql::{self, documents};
use crate::reads::reads_campaign;
use crate::routes::problem;
use crate::state::{AppState, Published, Revision};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use seikika_connect::hub::{now, parse_rfc3339, rfc3339};
use seikika_model::manifest::{Campaign, Scorecard};
use seikika_store::StoreError;
use seikika_store::history::{Recorded, Select, Standing};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

/// Days kept when the manifest does not say.
const DAYS_KEPT: u16 = 400;
/// Days a read returns when it does not say.
const DAYS_READ: u16 = 90;
/// How often an instance records what changed.
const EVERY: Duration = Duration::from_secs(300);
const DAY: u64 = 86_400;

/// Days since the epoch of a `YYYY-MM-DD` date.
pub(crate) fn day(date: &str) -> Option<u64> {
    parse_rfc3339(&format!("{date}T00:00:00Z")).map(|at| at / DAY)
}

/// The `YYYY-MM-DD` date of a day since the epoch.
pub(crate) fn date(day: u64) -> String {
    rfc3339(day * DAY)[..10].to_owned()
}

fn today() -> u64 {
    now() / DAY
}

/// Days this portal keeps; 0 records nothing.
fn kept(s: &AppState) -> u16 {
    let history = s.manifest.history.as_ref();
    history.and_then(|h| h.days).unwrap_or(DAYS_KEPT)
}

pub(crate) fn routes() -> axum::Router<Arc<AppState>> {
    use axum::routing::get;
    axum::Router::new()
        .route("/v1/scorecards/{name}/history", get(scorecard))
        .route("/v1/campaigns/{name}/history", get(campaign))
        .route("/v1/entities/{id}/history", get(entity))
}

/// What the entities of `p` score, one by one.
fn standings(p: &Published) -> impl Iterator<Item = Standing> + '_ {
    p.derived.scores.iter().flat_map(move |(card, scores)| {
        scores.iter().map(move |(id, score)| Standing {
            scorecard: card.clone(),
            entity: id.clone(),
            level: score.level.clone(),
            owner: crate::notifications::owner_of(p, id)
                .unwrap_or_default()
                .to_owned(),
            outcomes: score.rules.clone().unwrap_or_default(),
        })
    })
}

/// Record results as they change, on every instance: the same result twice is one row.
pub(crate) async fn record_loop(s: Arc<AppState>) {
    let days = kept(&s);
    let Some(pg) = s.pg.clone().filter(|_| days > 0) else {
        return;
    };
    let portal = s.manifest.portal.name.clone();
    let mut recorded: HashMap<(String, String), Standing> = HashMap::new();
    let mut last: Option<(Arc<Published>, u64)> = None;
    let mut expired = 0;
    loop {
        // Until every source was read once, a result can be worse only because of what is missing.
        let ready = s
            .snapshot()
            .filter(|p| reading(&s, p.input_version) == 0)
            .filter(|p| {
                !last
                    .as_ref()
                    .is_some_and(|(seen, on)| Arc::ptr_eq(seen, p) && *on == today())
            });
        let Some(p) = ready else {
            let wait = if last.is_some() { EVERY } else { EVERY / 60 };
            tokio::time::sleep(wait).await;
            continue;
        };
        let today = today();
        // An instance that is behind would record yesterday's truth over today's.
        if s.permission_revision(&p).await == Revision::Current {
            let changed: Vec<Standing> = standings(&p)
                .filter(|r| recorded.get(&(r.scorecard.clone(), r.entity.clone())) != Some(r))
                .collect();
            match pg.record_scores(&portal, &date(today), &changed).await {
                Ok(_) => {
                    let key = |r: &Standing| (r.scorecard.clone(), r.entity.clone());
                    recorded.extend(changed.into_iter().map(|r| (key(&r), r)));
                    if expired != today {
                        expire(&s, &pg, &p, today - u64::from(days)).await;
                        expired = today;
                    }
                    last = Some((p, today));
                }
                Err(e) => tracing::warn!(error = %e, "could not record scorecard results"),
            }
        }
        tokio::time::sleep(EVERY).await;
    }
}

async fn expire(s: &AppState, pg: &seikika_store::PgStore, p: &Published, before: u64) {
    let cards: Vec<String> = p.derived.scores.keys().cloned().collect();
    let entities: Vec<String> = p.derived.entities.keys().cloned().collect();
    let portal = &s.manifest.portal.name;
    if let Err(e) = pg
        .expire_scores(portal, &date(before), &cards, &entities)
        .await
    {
        tracing::warn!(error = %e, "could not drop old scorecard results");
    }
}

/// Query of the history reads.
#[derive(Deserialize, serde::Serialize, async_graphql::InputObject, Default)]
pub(crate) struct HistoryQuery {
    /// How many days back, today included.
    days: Option<u16>,
    /// Count one rule's passes in place of the levels.
    rule: Option<String>,
    /// Only while this group or user owned the entity.
    owner: Option<String>,
}

/// A read's caller, snapshot and first day.
struct Read {
    caller: Caller,
    p: Arc<Published>,
    from: u64,
    until: u64,
}

fn unavailable(e: StoreError) -> Response {
    tracing::error!(error = %e, "score history unavailable");
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "history-unavailable",
        "the history of results is unavailable; try again",
    )
}

fn not_found(what: String) -> Response {
    problem(StatusCode::NOT_FOUND, "not-found", what)
}

#[expect(
    clippy::result_large_err,
    reason = "preserve the HTTP status, body and headers for REST callers"
)]
fn begin(session: &graphql::Read, days: Option<u16>) -> Result<Read, Response> {
    let s = &session.state;
    let caller = session.caller.clone();
    let p = session.snapshot.clone();
    let kept = kept(s);
    if s.pg.is_none() || kept == 0 {
        return Err(not_found(
            "this portal keeps no history of results: it needs Postgres, and `history.days` above 0"
                .into(),
        ));
    }
    let until = today();
    let days = days.unwrap_or(DAYS_READ).clamp(1, kept.max(1));
    Ok(Read {
        caller,
        p,
        from: until - u64::from(days - 1),
        until,
    })
}

async fn recorded(
    s: &AppState,
    read: &Read,
    select: &Select<'_>,
) -> Result<Vec<Recorded>, Response> {
    let Some(pg) = &s.pg else {
        return Ok(Vec::new());
    };
    let portal = &s.manifest.portal.name;
    pg.recorded_scores(portal, &date(read.from), select)
        .await
        .map_err(unavailable)
}

/// How many entities were in each state on each day. An entity is in one state from its day until
/// its next, and `None` counts it nowhere.
struct Count<S> {
    from: u64,
    until: u64,
    changes: BTreeMap<u64, BTreeMap<S, i64>>,
}

impl<S: Ord + Clone> Count<S> {
    fn new(read: &Read) -> Self {
        Self {
            from: read.from,
            until: read.until,
            changes: BTreeMap::new(),
        }
    }

    /// Count one entity, whose states `days` gives in order.
    fn add(&mut self, days: impl IntoIterator<Item = (u64, Option<S>)>) {
        let mut held: Option<S> = None;
        for (day, state) in days {
            if day > self.until || state == held {
                continue;
            }
            let on = self.changes.entry(day.max(self.from)).or_default();
            if let Some(before) = held {
                *on.entry(before).or_default() -= 1;
            }
            if let Some(now) = &state {
                *on.entry(now.clone()).or_default() += 1;
            }
            held = state;
        }
    }

    /// The count on each day from the first with any.
    fn days(self) -> Vec<(u64, BTreeMap<S, i64>)> {
        let Some(first) = self.changes.keys().next().copied() else {
            return Vec::new();
        };
        let mut counts = BTreeMap::new();
        (first..=self.until)
            .map(|day| {
                for (state, by) in self.changes.get(&day).into_iter().flatten() {
                    *counts.entry(state.clone()).or_default() += by;
                }
                (day, counts.clone())
            })
            .collect()
    }
}

/// Rows by entity, for the entities that `allowed` lets the caller read.
async fn by_entity(
    s: &AppState,
    read: &Read,
    rows: Vec<Recorded>,
    allowed: impl Fn(Visibility) -> bool,
) -> Result<BTreeMap<String, Vec<(u64, Standing)>>, Response> {
    let mut entities: BTreeMap<String, Vec<(u64, Standing)>> = BTreeMap::new();
    for row in rows {
        let Some(on) = day(&row.day) else { continue };
        if read.p.derived.entities.contains_key(&row.standing.entity) {
            entities
                .entry(row.standing.entity.clone())
                .or_default()
                .push((on, row.standing));
        }
    }
    let ids: Vec<&str> = entities.keys().map(String::as_str).collect();
    let seen = s.visibility(&read.caller, &ids).await?;
    let mut seen = seen.into_iter();
    entities.retain(|_, _| seen.next().is_some_and(&allowed));
    Ok(entities)
}

fn owned(standing: &Standing, owner: Option<&str>) -> bool {
    owner.is_none_or(|o| standing.owner.eq_ignore_ascii_case(o))
}

/// `GET /v1/scorecards/{name}/history?days=&rule=&owner=` — on each day, how many of the entities the
/// caller may see were on each level, or passed `rule`.
async fn scorecard(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Query(q): Query<HistoryQuery>,
) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::SCORECARD_HISTORY,
        json!({"id":name,"options":q}),
    )
    .await
}

pub(crate) async fn scorecard_data(
    session: &graphql::Read,
    name: String,
    q: HistoryQuery,
) -> Result<Value, Response> {
    let s = &session.state;
    let read = begin(session, q.days)?;
    let card = s.manifest.scorecards.iter().find(|c| c.name == name);
    let card = card.ok_or_else(|| not_found(format!("no scorecard {name}")))?;
    if let Some(rule) = &q.rule
        && !card.rules.iter().any(|r| r.name == *rule)
    {
        return Err(not_found(format!("{name} has no rule {rule}")));
    }
    let rows = recorded(
        s,
        &read,
        &Select {
            scorecards: std::slice::from_ref(&name),
            entity: None,
        },
    )
    .await?;
    let part = if q.rule.is_some() {
        "details"
    } else {
        "summary"
    };
    let allowed = |v: Visibility| {
        v.allows(&read.caller.reader, Guard::score(card, "summary"))
            && v.allows(&read.caller.reader, Guard::score(card, part))
    };
    let entities = by_entity(s, &read, rows, allowed).await?;
    let state = |r: &Standing| {
        if r.level == "skipped" || !owned(r, q.owner.as_deref()) {
            return None;
        }
        match &q.rule {
            None => Some(r.level.clone()),
            Some(rule) => r.outcomes.get(rule).cloned(),
        }
    };
    let mut count = Count::new(&read);
    for days in entities.values() {
        count.add(days.iter().map(|(on, r)| (*on, state(r))));
    }
    let of = if q.rule.is_some() {
        "outcomes"
    } else {
        "levels"
    };
    let days: Vec<Value> = count
        .days()
        .into_iter()
        .map(|(on, counts)| {
            let counts: BTreeMap<_, _> = counts.into_iter().filter(|(_, n)| *n > 0).collect();
            let in_scope: i64 = counts.values().sum();
            json!({"day": date(on), "inScope": in_scope, of: counts})
        })
        .collect();
    Ok(json!({"scorecard": name, "rule": q.rule, "owner": q.owner,
        "levels": levels(card), "days": days}))
}

/// The levels of a scorecard, lowest first.
fn levels(card: &Scorecard) -> Vec<&str> {
    let ranked = card.levels.iter().map(String::as_str);
    std::iter::once("none").chain(ranked).collect()
}

/// `GET /v1/campaigns/{name}/history?days=&owner=` — on each day, how many of the entities the caller
/// may see were in the campaign's scope, and how many met it as it is defined now.
async fn campaign(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Query(q): Query<HistoryQuery>,
) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::CAMPAIGN_HISTORY,
        json!({"id":name,"options":q}),
    )
    .await
}

pub(crate) async fn campaign_data(
    session: &graphql::Read,
    name: String,
    q: HistoryQuery,
) -> Result<Value, Response> {
    let s = &session.state;
    let read = begin(session, q.days)?;
    let c = s.manifest.campaigns.iter().find(|c| c.name == name);
    let c = c.ok_or_else(|| not_found(format!("no campaign {name}")))?;
    let cards: Vec<String> = c.includes.iter().map(|i| i.scorecard.clone()).collect();
    let rows = recorded(
        s,
        &read,
        &Select {
            scorecards: &cards,
            entity: None,
        },
    )
    .await?;
    let allowed = |v: Visibility| reads_campaign(&s.manifest, c, v, &read.caller.reader);
    let entities = by_entity(s, &read, rows, allowed).await?;
    let mut count = Count::new(&read);
    for rows in entities.into_values() {
        count.add(meetings(s, c, rows, q.owner.as_deref()));
    }
    let days: Vec<Value> = count
        .days()
        .into_iter()
        .map(|(on, counts)| {
            let of = |meeting| counts.get(&meeting).copied().unwrap_or_default();
            json!({"day": date(on), "inScope": of(true) + of(false), "meeting": of(true)})
        })
        .collect();
    Ok(
        json!({"campaign": name, "owner": q.owner, "start": c.start, "end": c.end,
        "targetPercent": c.target_percent(), "days": days}),
    )
}

/// Whether one entity met `c`, from each day on which one of its results changed.
fn meetings(
    s: &AppState,
    c: &Campaign,
    mut rows: Vec<(u64, Standing)>,
    owner: Option<&str>,
) -> Vec<(u64, Option<bool>)> {
    // The store gives them by scorecard. What held before the first day holds together.
    rows.sort_by_key(|(on, _)| *on);
    let mut held: BTreeMap<String, Standing> = BTreeMap::new();
    let mut days: BTreeMap<u64, Option<bool>> = BTreeMap::new();
    for (on, row) in rows {
        held.insert(row.scorecard.clone(), row);
        let results = held.iter().map(|(card, r)| {
            let result = (r.level.as_str(), &r.outcomes);
            (card.as_str(), result)
        });
        let meets = seikika_derive::meets_campaign(&s.manifest, c, &results.collect());
        let theirs = held.values().any(|r| owned(r, owner));
        days.insert(on, meets.filter(|_| theirs));
    }
    days.into_iter().collect()
}

/// `GET /v1/entities/{id}/history?days=` — the days on which the entity's results changed, newest
/// first, as far as the caller may see each scorecard.
async fn entity(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<HistoryQuery>,
) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::ENTITY_HISTORY,
        json!({"id":id,"options":q}),
    )
    .await
}

pub(crate) async fn entity_data(
    session: &graphql::Read,
    id: String,
    q: HistoryQuery,
) -> Result<Value, Response> {
    let s = &session.state;
    let read = begin(session, q.days)?;
    let vis = s.visibility(&read.caller, &[&id]).await?[0];
    if !vis.view || !read.p.derived.entities.contains_key(&id) {
        return Err(crate::routes::missing_entity(&id));
    }
    let rows = recorded(
        s,
        &read,
        &Select {
            scorecards: &[],
            entity: Some(&id),
        },
    )
    .await?;
    let mut changes: Vec<(u64, Value)> = Vec::new();
    for card in &s.manifest.scorecards {
        let may = |part| vis.allows(&read.caller.reader, Guard::score(card, part));
        if may("summary") {
            let mine = rows.iter().filter(|r| r.standing.scorecard == card.name);
            changes.extend(changed(card, mine, may("details"), read.from));
        }
    }
    changes.sort_by_key(|(on, _)| std::cmp::Reverse(*on));
    let changes: Vec<Value> = changes.into_iter().map(|(_, c)| c).collect();
    Ok(json!({"entity": id, "since": date(read.from), "changes": changes}))
}

/// The changes in one scorecard's rows, which are in order. The first row is where they start from.
fn changed<'a>(
    card: &Scorecard,
    rows: impl Iterator<Item = &'a Recorded>,
    details: bool,
    from: u64,
) -> Vec<(u64, Value)> {
    let mut changes = Vec::new();
    let mut before: Option<&Standing> = None;
    for row in rows {
        let now = &row.standing;
        if let (Some(old), Some(on)) = (before, day(&row.day).filter(|on| *on >= from)) {
            let rules: Vec<Value> = card
                .rules
                .iter()
                .filter(|_| details)
                .filter_map(|r| {
                    let (was, is) = (old.outcomes.get(&r.name), now.outcomes.get(&r.name));
                    (was != is).then(|| json!({"rule": r.name, "from": was, "to": is}))
                })
                .collect();
            if old.level != now.level || !rules.is_empty() {
                changes.push((
                    on,
                    json!({"day": row.day, "scorecard": card.name, "from": old.level,
                        "to": now.level, "rules": rules}),
                ));
            }
        }
        before = Some(now);
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(from: u64, until: u64) -> Count<&'static str> {
        Count {
            from,
            until,
            changes: BTreeMap::new(),
        }
    }

    /// Callers that leave `days` out draw a chart of this length. The agent tool names it too.
    #[test]
    fn a_history_covers_90_days_unless_asked() {
        assert_eq!(DAYS_READ, 90);
    }

    #[test]
    fn a_day_counts_what_holds_on_it() {
        let mut c = count(10, 14);
        c.add([(3, Some("none")), (12, Some("silver"))]);
        c.add([(10, Some("none")), (13, None), (14, Some("silver"))]);
        c.add([(20, Some("silver"))]);
        let days: Vec<(u64, i64, i64)> = c
            .days()
            .into_iter()
            .map(|(on, n)| {
                let of = |level| n.get(level).copied().unwrap_or_default();
                (on, of("none"), of("silver"))
            })
            .collect();
        assert_eq!(
            days,
            [(10, 2, 0), (11, 2, 0), (12, 1, 1), (13, 0, 1), (14, 0, 2)]
        );
        assert!(count(10, 14).days().is_empty(), "nothing recorded");
    }

    #[test]
    fn days_before_the_first_record_are_not_shown_as_zero() {
        let mut c = count(10, 14);
        c.add([(13, Some("none"))]);
        assert_eq!(c.days().first().map(|(on, _)| *on), Some(13));
    }

    #[test]
    fn an_entity_lists_changes_and_not_where_it_started() {
        let card: Scorecard = serde_json::from_value(json!({"name": "ready", "kind": "Service",
            "owner": "group:sre", "levels": ["bronze"], "rules": [
                {"name": "runbook", "level": "bronze", "check": "true"}]}))
        .unwrap();
        let row = |day: &str, level: &str, outcome: &str| Recorded {
            day: day.into(),
            standing: Standing {
                scorecard: "ready".into(),
                entity: "service:a".into(),
                level: level.into(),
                owner: String::new(),
                outcomes: [("runbook".to_owned(), outcome.to_owned())].into(),
            },
        };
        let rows = [
            row("2026-01-01", "none", "fail"),
            row("2026-01-05", "none", "unknown"),
            row("2026-01-09", "bronze", "pass"),
        ];
        let from = day("2026-01-02").unwrap();
        let all = changed(&card, rows.iter(), true, from);
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(
            all[1].1,
            json!({"day": "2026-01-09", "scorecard": "ready", "from": "none", "to": "bronze",
                "rules": [{"rule": "runbook", "from": "unknown", "to": "pass"}]})
        );
        let levels = changed(&card, rows.iter(), false, from);
        assert_eq!(levels.len(), 1, "a rule stays private: {levels:?}");
        assert_eq!(levels[0].1["rules"], json!([]));
    }
}
