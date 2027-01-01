//! The audit log (docs/design/audit-log.md): one [`Event`] for each thing somebody did or was
//! refused, and its table in Postgres.
//!
//! An event names things and never holds their values, so no field of the catalog, input of an
//! action or credential is in it. Text from outside passes [`plain`] in [`Event::bounded`], which
//! every event does before it is stored.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
#[cfg(any(test, feature = "postgres"))]
use std::collections::{BTreeSet, HashSet};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::time::{SystemTime, UNIX_EPOCH};

/// The longest text an event keeps of anything, in bytes.
const TEXT: usize = 300;
/// How many changed permissions one event names. Further ones are in further events.
#[cfg(any(test, feature = "postgres"))]
const NAMED: usize = 50;

/// What came of what was tried.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    #[default]
    Success,
    /// The caller was not known, or may not do this.
    Refused,
    /// It was allowed and did not work.
    Failed,
    /// It may have happened: the caller left before the answer, or nothing checked the effect.
    Unknown,
}

impl Outcome {
    /// The outcome as events spell it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Refused => "refused",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }

    /// The outcome with this name.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Success, Self::Refused, Self::Failed, Self::Unknown]
            .into_iter()
            .find(|outcome| outcome.name() == name)
    }
}

/// Who did it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Actor {
    /// The catalog user, `user:<login>`. None when the subject is nobody in the catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// How the identity provider or the token knows them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// How they proved it: `session`, `iap`, `oidc`, `pat`, `surface`, `dev`, `connector`,
    /// `database` or `portal`.
    pub method: String,
    /// The id of the access token, as `seikika token list` prints it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

/// The request that asked for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Request {
    pub method: String,
    /// The route, with its parameters unfilled.
    pub route: String,
    /// `api` or `mcp`.
    pub via: String,
    /// The address the connection came from, which is the proxy's behind a proxy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// The addresses of `X-Forwarded-For`. Only a proxy that replaces the header makes them true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forwarded_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
}

/// One thing that was done, tried or refused.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// The same in the log output and in the database.
    pub id: String,
    /// RFC 3339 in UTC, with milliseconds.
    pub at: String,
    /// What was tried, such as `action.run`.
    pub event: String,
    pub outcome: Outcome,
    /// The code of the refusal or failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// None when nobody was signed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<Actor>,
    /// The id of what it was done to, such as `repository:payments-api`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<Request>,
    /// How many alike this one stands for.
    pub count: u64,
    /// When the last of them was, if there are several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_at: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub detail: Map<String, Value>,
}

/// Milliseconds since the epoch.
fn now_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// RFC 3339 in UTC, with milliseconds.
fn rfc3339(ms: u64) -> String {
    let (secs, ms) = (ms / 1000, ms % 1000);
    let (h, m, s) = (secs % 86_400 / 3600, secs % 3600 / 60, secs % 60);
    // Civil-from-days (Howard Hinnant's algorithm), for days since the epoch.
    let z = secs / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{ms:03}Z")
}

/// The time now, as events write it.
pub fn timestamp() -> String {
    rfc3339(now_ms())
}

/// Whether a reader does not see this character, or sees others in another order because of it.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// How credentials begin that say what they are: this portal's, then those of code hosts and Slack.
const CREDENTIALS: [&str; 13] = [
    "tbx_",
    "tbs_",
    "ct_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "xoxa-",
];

/// Where in `word` a credential begins.
fn credential(word: &str) -> Option<usize> {
    let boundary = |at: usize| !word[..at].ends_with(|c: char| c.is_ascii_alphanumeric());
    let long = |rest: &str| {
        let body = rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || b"_-".contains(b));
        body.count() >= 16
    };
    let known = CREDENTIALS.iter().filter_map(|start| {
        let mut found = word.match_indices(start);
        found.find(|(at, _)| boundary(*at) && long(&word[at + start.len()..]))
    });
    // A JSON object in base64, with two more parts: a signed token.
    let mut signed = word.match_indices("eyJ");
    let signed = signed.find(|(at, _)| boundary(*at) && word[*at..].split('.').count() >= 3);
    known.chain(signed).map(|(at, _)| at).min()
}

/// `text` without the credentials that somebody put in the wrong place, characters that a reader
/// does not see, and what is over [`TEXT`] bytes.
pub fn plain(text: &str) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    let mut plain = String::new();
    for word in text.split_inclusive(|c| !part(c)) {
        let end = word.trim_end_matches(|c| !part(c)).len();
        match credential(&word[..end]) {
            Some(at) => plain.extend([&word[..at], "[credential]", &word[end..]]),
            None => plain.push_str(word),
        }
        if plain.len() > TEXT {
            break;
        }
    }
    if plain.len() > TEXT {
        plain.truncate(plain.floor_char_boundary(TEXT));
        plain.push('…');
    }
    plain.replace(unseen, "\u{fffd}")
}

fn plain_value(value: &mut Value) {
    match value {
        Value::String(text) => *text = plain(text),
        Value::Array(items) => items.iter_mut().for_each(plain_value),
        Value::Object(fields) => fields.values_mut().for_each(plain_value),
        _ => {}
    }
}

impl Event {
    /// An event that happens now, once.
    pub fn new(event: &str, outcome: Outcome) -> Self {
        let ms = now_ms();
        // Every `RandomState` has its own keys, so this is a random number.
        let random = RandomState::new().build_hasher().finish();
        Self {
            id: format!("{ms:012x}{random:016x}"),
            at: rfc3339(ms),
            event: event.to_owned(),
            outcome,
            count: 1,
            ..Self::default()
        }
    }

    /// The same event with every text in it made [`plain`]: Postgres stores no NUL, and a line break
    /// could pass for another line of the log.
    #[must_use]
    pub fn bounded(mut self) -> Self {
        let texts = [&mut self.reason, &mut self.target];
        let actor = self.actor.iter_mut();
        let actor = actor.flat_map(|a| [&mut a.user, &mut a.subject, &mut a.credential]);
        let request = self.request.iter_mut();
        let request = request.flat_map(|r| [&mut r.address, &mut r.forwarded_for, &mut r.trace_id]);
        for text in texts.into_iter().chain(actor).chain(request).flatten() {
            *text = plain(text);
        }
        if let Some(request) = &mut self.request {
            request.method = plain(&request.method);
        }
        self.detail.values_mut().for_each(plain_value);
        self
    }

    /// Who to find it by: the catalog user or, for somebody who is not in the catalog,
    /// `subject:` and what they are called elsewhere. That name may look like a catalog user's.
    pub fn who(&self) -> Option<String> {
        let actor = self.actor.as_ref()?;
        let subject = || Some(format!("subject:{}", actor.subject.as_ref()?));
        actor.user.clone().or_else(subject)
    }
}

/// `(object, relation, subject)`.
#[cfg(any(test, feature = "postgres"))]
type Tuple = (String, String, String);

/// Those of `all` that say who holds something on the portal itself or reads its log: the portal's
/// tuples and those of `readers`, and of every group or other object that they lead to.
#[cfg(any(test, feature = "postgres"))]
fn on_portal<'a>(all: &[&'a Tuple], readers: &'a [String]) -> BTreeSet<&'a Tuple> {
    let mut found = BTreeSet::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let portals = all.iter().map(|t| t.0.as_str());
    let portals = portals.filter(|o| o.starts_with("portal:"));
    let mut next: HashSet<&str> = portals.chain(readers.iter().map(String::as_str)).collect();
    while !next.is_empty() {
        seen.extend(&next);
        let mut leads: HashSet<&str> = HashSet::new();
        for tuple in all.iter().filter(|t| next.contains(t.0.as_str())) {
            found.insert(*tuple);
            let subject = tuple
                .2
                .split_once('#')
                .map_or(&*tuple.2, |(object, _)| object);
            if !subject.starts_with("user:") && !seen.contains(subject) {
                leads.insert(subject);
            }
        }
        next = leads;
    }
    found
}

/// The events for a publication that changes who holds something on the portal itself, such as its
/// administrators, or is in one of the groups that read the log. `all` is what holds from now on.
#[cfg(any(test, feature = "postgres"))]
pub(crate) fn access_change(
    all: &[Tuple],
    added: &[&Tuple],
    removed: &[&Tuple],
    readers: &[String],
) -> Vec<Event> {
    if added.is_empty() && removed.is_empty() {
        return Vec::new();
    }
    let new: HashSet<&Tuple> = added.iter().copied().collect();
    let after: Vec<&Tuple> = all.iter().collect();
    let kept = after.iter().copied().filter(|t| !new.contains(t));
    let before: Vec<&Tuple> = kept.chain(removed.iter().copied()).collect();
    let (before, after) = (on_portal(&before, readers), on_portal(&after, readers));
    let named = |name: &'static str, a: &BTreeSet<&Tuple>, b: &BTreeSet<&Tuple>| {
        let only: Vec<_> = a.difference(b).copied().collect();
        let part = move |tuples: &[&Tuple]| {
            let named = tuples.iter();
            let named = named.map(|(object, relation, subject)| {
                Value::from(format!("{subject} {relation} {object}"))
            });
            let mut event = Event::new("access.change", Outcome::Success);
            event.detail.insert(name.into(), named.collect());
            event
        };
        only.chunks(NAMED).map(part).collect::<Vec<_>>()
    };
    let mut events = named("granted", &after, &before);
    events.extend(named("withdrawn", &before, &after));
    events
}

#[cfg(feature = "postgres")]
pub use stored::{Select, Stored};
#[cfg(feature = "postgres")]
pub(crate) use stored::{insert_aside, token};

#[cfg(feature = "postgres")]
mod stored {
    use super::{Actor, Event, Outcome};
    use crate::pg::{commit, err};
    use crate::{PgStore, StoreError};
    use serde_json::{Map, Value};
    use sqlx::{Connection, PgConnection, Row};

    /// Rows removed in one statement.
    const PART: i64 = 10_000;
    /// Days that a portal which keeps no log keeps what is stored even so.
    const ALWAYS_KEPT: i32 = 400;

    /// An event and its place in the log.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Stored {
        pub seq: i64,
        /// The event as it was stored, which a later release may have done.
        pub doc: Value,
    }

    /// Which events to read. Those left out select nothing away.
    #[derive(Debug, Clone, Default)]
    pub struct Select<'a> {
        /// Only those after this place, oldest first.
        pub after: Option<i64>,
        /// Only those before this place.
        pub before: Option<i64>,
        pub event: Option<&'a str>,
        pub outcome: Option<&'a str>,
        /// What [`Event::who`] gives.
        pub actor: Option<&'a str>,
        pub target: Option<&'a str>,
        /// RFC 3339 in UTC, inclusive.
        pub since: Option<&'a str>,
        /// RFC 3339 in UTC, exclusive.
        pub until: Option<&'a str>,
        pub limit: u32,
    }

    /// Whether the database will never take what gave this error, whatever else is stored with it:
    /// a value it cannot hold, or a constraint.
    fn refuses(error: &sqlx::Error) -> bool {
        let code = error.as_database_error().and_then(|e| e.code());
        code.is_some_and(|code| code.starts_with("22") || code.starts_with("23"))
    }

    /// Store events in the transaction of what they are about. It does not wait long for others.
    async fn insert(tx: &mut PgConnection, events: &[Event]) -> Result<(), sqlx::Error> {
        let docs: Result<Vec<Value>, _> = events.iter().map(serde_json::to_value).collect();
        let docs = docs.map_err(|e| sqlx::Error::Encode(e.into()))?;
        let ids: Vec<&str> = events.iter().map(|e| e.id.as_str()).collect();
        let actors: Vec<Option<String>> = events.iter().map(Event::who).collect();
        sqlx::query("SELECT set_config('lock_timeout', '1s', true)")
            .execute(&mut *tx)
            .await?;
        // Places are given in the order of the commits.
        sqlx::query("SELECT pg_advisory_xact_lock(7462100006)")
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO seikika.audit (id, at, event, outcome, actor, target, doc)
             SELECT v.id, (v.doc->>'at')::timestamptz, v.doc->>'event', v.doc->>'outcome', v.actor,
                    v.doc->>'target', v.doc
             FROM unnest($1::text[], $2::text[], $3::jsonb[]) WITH ORDINALITY
                  AS v (id, actor, doc, place)
             ORDER BY v.place
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(ids)
        .bind(actors)
        .bind(docs)
        .execute(&mut *tx)
        .await?;
        Ok(())
    }

    /// Store events in the transaction of what they are about, which goes on without them when that
    /// fails: what takes a right away may not depend on the log. Returns whether they are stored.
    pub(crate) async fn insert_aside(
        tx: &mut PgConnection,
        events: &[Event],
    ) -> Result<bool, StoreError> {
        if events.is_empty() {
            return Ok(true);
        }
        let mut aside = tx.begin().await.map_err(err)?;
        match insert(&mut aside, events).await {
            Ok(()) => aside.commit().await.map_err(err).map(|()| true),
            Err(_) => aside.rollback().await.map_err(err).map(|()| false),
        }
    }

    /// The event for an access token that is created or revoked. Only a command on the database does
    /// either, so the database's role is who did it. The account that the command ran under is what
    /// its environment says.
    pub(crate) async fn token(
        tx: &mut PgConnection,
        event: &str,
        hash: &str,
        mut detail: Map<String, Value>,
    ) -> Result<Event, StoreError> {
        let role: String = sqlx::query_scalar("SELECT session_user::text")
            .fetch_one(&mut *tx)
            .await
            .map_err(err)?;
        let account = ["USER", "LOGNAME", "USERNAME"].iter();
        let mut account = account.filter_map(|name| std::env::var(name).ok());
        let account = account.find(|name| !name.is_empty());
        detail.extend(account.map(|name| ("account".to_owned(), name.into())));
        let event = Event {
            actor: Some(Actor {
                subject: Some(role),
                method: "database".into(),
                ..Actor::default()
            }),
            // The id that `seikika token list` prints.
            target: Some(format!("token:{}", hash.get(..12).unwrap_or(hash))),
            detail,
            ..Event::new(event, Outcome::Success)
        };
        Ok(event.bounded())
    }

    impl PgStore {
        /// Add events to the audit log. One that is there already is not added again. Returns how
        /// many the database refuses for what they are. The others are stored without them.
        ///
        /// # Errors
        ///
        /// When the database does not confirm them. They may be stored even so.
        pub async fn add_audit(&self, events: &[Event]) -> Result<u64, StoreError> {
            if self.add_all(events).await? {
                return Ok(0);
            }
            let mut refused = 0;
            for event in events {
                if !self.add_all(std::slice::from_ref(event)).await? {
                    refused += event.count;
                }
            }
            Ok(refused)
        }

        /// Add all of `events` or, if the database refuses one, none.
        async fn add_all(&self, events: &[Event]) -> Result<bool, StoreError> {
            let mut tx = self.pool.begin().await.map_err(err)?;
            match insert(&mut tx, events).await {
                Ok(()) => commit(tx).await.map(|()| true),
                Err(error) if refuses(&error) => Ok(false),
                Err(error) => Err(err(error)),
            }
        }

        /// Read the audit log: from [`Select::after`] on when it is given, else the newest first.
        /// The database gives up after a few seconds.
        pub async fn audit(&self, select: &Select<'_>) -> Result<Vec<Stored>, StoreError> {
            macro_rules! ordered {
                ($order:literal) => {
                    concat!(
                        "SELECT seq, doc FROM seikika.audit
                         WHERE ($1::bigint IS NULL OR seq > $1) AND seq < $2
                           AND ($3::text IS NULL OR event = $3)
                           AND ($4::text IS NULL OR outcome = $4)
                           AND ($5::text IS NULL OR actor = $5)
                           AND ($6::text IS NULL OR target = $6)
                           AND ($7::text IS NULL OR at >= $7::text::timestamptz)
                           AND ($8::text IS NULL OR at < $8::text::timestamptz)
                         ORDER BY seq ",
                        $order,
                        " LIMIT $9"
                    )
                };
            }
            let mut tx = self.pool.begin().await.map_err(err)?;
            sqlx::query("SELECT set_config('statement_timeout', '5s', true)")
                .execute(&mut *tx)
                .await
                .map_err(err)?;
            let before = match (select.before, select.until) {
                (Some(before), _) => before,
                (None, Some(until)) => Self::place_after(&mut tx, until).await?,
                (None, None) => i64::MAX,
            };
            let rows = sqlx::query(match select.after {
                None => ordered!("DESC"),
                Some(_) => ordered!("ASC"),
            })
            .bind(select.after)
            .bind(before)
            .bind(select.event)
            .bind(select.outcome)
            .bind(select.actor)
            .bind(select.target)
            .bind(select.since)
            .bind(select.until)
            .bind(i64::from(select.limit))
            .fetch_all(&mut *tx)
            .await
            .map_err(err)?;
            let stored = rows.iter().map(|row| Stored {
                seq: row.get("seq"),
                doc: row.get("doc"),
            });
            Ok(stored.collect())
        }

        /// A place that everything which happened before `until` is before, so that the way back to
        /// it does not lead through all that is newer. An event is stored seconds after it
        /// happened, or as long after as the database was away: a day is allowed for that.
        async fn place_after(tx: &mut PgConnection, until: &str) -> Result<i64, StoreError> {
            let place: Option<i64> = sqlx::query_scalar(
                "SELECT seq FROM seikika.audit WHERE at >= $1::text::timestamptz + interval '1 day'
                 ORDER BY at LIMIT 1",
            )
            .bind(until)
            .fetch_optional(tx)
            .await
            .map_err(err)?;
            Ok(place.unwrap_or(i64::MAX))
        }

        /// Remove the events that are older than this many days, in parts. With 0 days, those about
        /// access tokens and the policy stay, which are stored even then. Nothing is removed while
        /// the database serves another policy than `policy`, whose days these are.
        pub async fn expire_audit(&self, days: u16, policy: &str) -> Result<u64, StoreError> {
            let mut removed = 0;
            loop {
                let part = sqlx::query(
                    "DELETE FROM seikika.audit WHERE seq = ANY(ARRAY(
                         SELECT seq FROM seikika.audit
                         WHERE at < now() - make_interval(days => $1)
                           AND ($1 > 0 OR at < now() - make_interval(days => $4) OR event NOT IN
                                ('token.create', 'token.revoke', 'policy.change'))
                           AND EXISTS (SELECT FROM seikika.publication_head
                                       WHERE split_part(snapshot_id, '.', 2) = $3)
                         LIMIT $2))",
                )
                .bind(i32::from(days))
                .bind(PART)
                .bind(policy)
                .bind(ALWAYS_KEPT)
                .execute(&self.pool)
                .await
                .map_err(err)?
                .rows_affected();
                removed += part;
                if part < PART.unsigned_abs() {
                    return Ok(removed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuples(of: &[&str]) -> Vec<Tuple> {
        let tuple = |t: &&str| {
            let parts: Vec<&str> = t.split(' ').collect();
            (
                parts[2].to_owned(),
                parts[1].to_owned(),
                parts[0].to_owned(),
            )
        };
        of.iter().map(tuple).collect()
    }

    fn changes(before: &[&str], after: &[&str]) -> Vec<Map<String, Value>> {
        let (before, after) = (tuples(before), tuples(after));
        let added: Vec<&Tuple> = after.iter().filter(|t| !before.contains(t)).collect();
        let removed: Vec<&Tuple> = before.iter().filter(|t| !after.contains(t)).collect();
        let readers = ["group:auditors".to_owned()];
        let events = access_change(&after, &added, &removed, &readers);
        events.into_iter().map(|e| e.detail).collect()
    }

    fn change(before: &[&str], after: &[&str]) -> Option<Map<String, Value>> {
        let mut changes = changes(before, after);
        assert!(changes.len() < 2, "{changes:?}");
        changes.pop()
    }

    const PORTAL: &str = "group:platform#member admin portal:org";

    #[test]
    fn a_new_member_of_a_group_that_administers_the_portal_is_named() {
        let ana = "user:ana member group:platform";
        let detail = change(&[PORTAL], &[PORTAL, ana]).unwrap();
        assert_eq!(detail["granted"], serde_json::json!([ana]));
        assert!(!detail.contains_key("withdrawn"));
        let detail = change(&[PORTAL, ana], &[PORTAL]).unwrap();
        assert_eq!(detail["withdrawn"], serde_json::json!([ana]));
    }

    #[test]
    fn a_group_within_a_group_counts_and_a_circle_ends() {
        let nested = [
            PORTAL,
            "group:sre#member member group:platform",
            "group:platform#member member group:sre",
        ];
        let bo = "user:bo member group:sre";
        let with = [nested[0], nested[1], nested[2], bo];
        assert_eq!(
            change(&nested, &with).unwrap()["granted"],
            serde_json::json!([bo])
        );
        // Those who were in the group before come with it.
        let detail = change(&[PORTAL, bo], &[PORTAL, bo, nested[1]]).unwrap();
        assert_eq!(detail["granted"].as_array().unwrap().len(), 2, "{detail:?}");
    }

    #[test]
    fn what_gives_nothing_on_the_portal_is_no_event() {
        let other = "user:ana member group:payments";
        assert_eq!(change(&[PORTAL], &[PORTAL, other]), None);
        assert_eq!(change(&[PORTAL], &[PORTAL]), None);
    }

    #[test]
    fn a_new_member_of_a_group_that_reads_the_log_is_named() {
        let ana = "user:ana member group:auditors";
        let detail = change(&[PORTAL], &[PORTAL, ana]).unwrap();
        assert_eq!(detail["granted"], serde_json::json!([ana]));
    }

    #[test]
    fn everybody_is_named_however_many_change_at_once() {
        let many: Vec<String> = (0..120)
            .map(|n| format!("user:u{n} admin portal:org"))
            .collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let events = changes(&[], &many);
        let named = events.iter().flat_map(|e| e["granted"].as_array().unwrap());
        let named: BTreeSet<&str> = named.map(|n| n.as_str().unwrap()).collect();
        assert_eq!(named, many.into_iter().collect());
        assert_eq!(events.len(), 3);
    }

    #[test]
    fn a_credential_in_the_wrong_place_is_not_kept() {
        let token = "0123456789abcdef0123";
        for (sent, kept) in [
            (format!("tbx_{token}"), "[credential]"),
            (
                format!("repository:tbs_{token}/x"),
                "repository:[credential]/x",
            ),
            (format!("a ghp_{token}, b"), "a [credential], b"),
            (format!("ct_1798545891_{token}_ab"), "[credential]"),
            (format!("eyJhbGciOiJ9.eyJzdWIi.{token}"), "[credential]"),
        ] {
            assert_eq!(plain(&sent), kept, "{sent}");
        }
        // Cut in the middle, the rest of one would still be there.
        let late = format!("{} tbx_{token}", "a".repeat(TEXT - 10));
        assert!(!plain(&late).contains("tbx_"), "{}", plain(&late));
        for name in [
            "repository:tbx_tools",
            "service:project_0123456789abcdef0123",
            "component:default/payments-api.v2.eyes",
        ] {
            assert_eq!(plain(name), name);
        }
    }

    #[test]
    fn text_from_outside_is_cut_and_has_no_control_characters() {
        let mut event = Event::new("read", Outcome::Refused);
        event.target = Some("a\0b\nc\u{202e}\u{2028}".into());
        event.request = Some(Request {
            method: "Q".repeat(4000),
            ..Request::default()
        });
        event.actor = Some(Actor {
            subject: Some("é".repeat(400)),
            ..Actor::default()
        });
        event
            .detail
            .insert("ids".into(), vec!["x\u{1b}[31m"].into());
        let event = event.bounded();
        assert_eq!(
            event.target.as_deref(),
            Some("a\u{fffd}b\u{fffd}c\u{fffd}\u{fffd}")
        );
        assert!(event.request.as_ref().unwrap().method.len() <= TEXT + 3);
        assert_eq!(event.detail["ids"][0], "x\u{fffd}[31m");
        let subject = event.who().unwrap();
        assert!(subject.len() <= TEXT + 11 && subject.ends_with('…'));
    }

    #[test]
    fn nobody_can_pass_for_a_catalog_user_by_their_name_elsewhere() {
        let mut event = Event::new("read", Outcome::Refused);
        event.actor = Some(Actor {
            subject: Some("user:dave".into()),
            ..Actor::default()
        });
        assert_eq!(event.who().unwrap(), "subject:user:dave");
        event.actor.as_mut().unwrap().user = Some("user:ann".into());
        assert_eq!(event.who().unwrap(), "user:ann");
    }

    #[test]
    fn times_are_written_with_milliseconds() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(rfc3339(951_782_400_007), "2000-02-29T00:00:00.007Z");
        assert_eq!(rfc3339(1_798_545_891_120), "2026-12-29T12:04:51.120Z");
    }

    #[test]
    fn an_event_reads_back_as_it_was_written() {
        let mut event = Event::new("action.run", Outcome::Success);
        event.request = Some(Request {
            method: "POST".into(),
            via: "mcp".into(),
            ..Request::default()
        });
        let doc = serde_json::to_value(&event).unwrap();
        assert_eq!(doc["outcome"], "success");
        assert!(doc.get("reason").is_none());
        assert_eq!(serde_json::from_value::<Event>(doc).unwrap(), event);
        assert_ne!(event.id, Event::new("action.run", Outcome::Success).id);
    }
}
