//! Notifications sent outside the portal (docs/design/notifications.md §9).
//!
//! Every instance runs the same loop over one outbox in Postgres. A message is queued when its
//! notification is new, and checked again just before it is sent: it goes only if the person could
//! read that same revision in their inbox now, has not read it, and has not muted its sender.

use super::email::Email;
use super::message::{Message, Origin};
use super::webhook::Webhook;
use super::{addressed_to, owner_of, settings_of, visible};
use crate::access::{Caller, Reader};
use crate::state::{AppState, Published, Revision};
use futures_util::future::join_all;
use seikika_model::manifest::{NotificationEmail, NotificationWebhook, Severity};
use seikika_store::notifications::delivery::{Channel, Delivery, Fresh, Outcome};
use seikika_store::notifications::{EVERYONE, OWNER, Query};
use seikika_store::{PgStore, StoreError};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The channel email is sent on.
const EMAIL: &str = "email";
/// How often an idle instance looks for messages to send.
const EVERY: Duration = Duration::from_secs(5);
/// How long a notification rests before it is queued. The catalog it came with is published by
/// then, and one that its sender corrects or withdraws at once is not sent.
const SETTLE: Duration = Duration::from_secs(15);
/// Messages one instance sends at a time on each channel.
const AT_ONCE: i64 = 8;
/// How long a claim lasts. Longer than checking and sending together, so it ends only when the
/// instance that holds it is gone.
const LEASE: Duration = Duration::from_secs(180);
const CHECK_TIMEOUT: Duration = Duration::from_secs(45);
const SEND_TIMEOUT: Duration = Duration::from_secs(60);
/// The wait after each attempt that did not arrive; after the last one it is given up.
const WAITS: [Duration; 5] = [
    Duration::from_secs(60),
    Duration::from_secs(5 * 60),
    Duration::from_secs(30 * 60),
    Duration::from_secs(2 * 3600),
    Duration::from_secs(5 * 3600),
];
/// Most messages one person, or one webhook, is sent in an hour. The rest stay in the inbox.
const EMAILS_AN_HOUR: i64 = 20;
const REQUESTS_AN_HOUR: i64 = 120;

/// How one attempt to send ended. The text is for operators, without addresses or secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Attempt {
    Sent,
    /// It certainly did not arrive and may later; the receiver can name a wait.
    NotSent(String, Option<Duration>),
    /// It will never arrive as it is.
    Refused(String),
    /// Nobody knows whether it arrived.
    Unclear(String),
}

enum Sender {
    Email(Email),
    Webhook { hook: Webhook, inbox: String },
}

struct Line {
    channel: Channel,
    least: Severity,
    sender: Sender,
}

/// What the manifest's `notifications` came to, once its secrets were resolved.
pub(crate) struct Outside {
    lines: Vec<Line>,
    /// Channel → why it sends nothing.
    broken: Vec<(String, String)>,
    origin: Origin,
}

fn secret(name: &str, reference: Option<&str>) -> Option<String> {
    let resolved = crate::connectors::resolve_config(name, &json!({"value": reference?}));
    resolved["value"].as_str().map(str::to_owned)
}

fn email_sender(c: &NotificationEmail) -> Result<Sender, String> {
    let account = match &c.username {
        None => None,
        Some(name) => {
            let password = secret("notifications", c.password.as_deref())
                .ok_or("its password could not be resolved")?;
            Some((name.clone(), password))
        }
    };
    Email::new(&c.from, &c.server, account).map(Sender::Email)
}

fn webhook_sender(c: &NotificationWebhook) -> Result<Sender, String> {
    let url = secret("notifications", Some(&c.url)).ok_or("its url could not be resolved")?;
    let key = secret("notifications", c.secret.as_deref());
    Ok(Sender::Webhook {
        hook: Webhook::new(&url, key.as_deref(), c.format)?,
        inbox: c.inbox.clone(),
    })
}

impl Outside {
    fn load(s: &AppState) -> Self {
        let mut outside = Self {
            lines: vec![],
            broken: vec![],
            origin: Origin {
                title: s
                    .manifest
                    .portal
                    .title
                    .as_deref()
                    .unwrap_or(&s.manifest.portal.name)
                    .replace(['\r', '\n'], " "),
                url: s.config.public_url.clone(),
            },
        };
        let Some(config) = &s.manifest.notifications else {
            return outside;
        };
        if let Some(c) = &config.email {
            outside.add(s, EMAIL.into(), c.severity, email_sender(c));
        }
        for c in &config.webhooks {
            let name = format!("webhook:{}", c.name);
            outside.add(s, name, c.severity, webhook_sender(c));
        }
        outside
    }

    fn add(&mut self, s: &AppState, name: String, least: Severity, made: Result<Sender, String>) {
        let made = match made {
            Ok(_) if s.pg.is_none() => Err("it needs a server with Postgres".into()),
            made => made,
        };
        match made {
            Ok(sender) => self.lines.push(Line {
                channel: Channel {
                    name,
                    repeatable: matches!(&sender, Sender::Webhook { hook, .. } if hook.repeatable()),
                },
                least,
                sender,
            }),
            Err(why) => {
                tracing::error!(channel = %name, "notifications are not sent here: {why}");
                self.broken.push((name, why));
            }
        }
    }

    pub(super) fn emails(&self) -> bool {
        self.lines.iter().any(|l| l.channel.name == EMAIL)
    }
}

/// The channels as configured, resolved once per process.
pub(crate) fn outside(s: &AppState) -> &Outside {
    s.outside.get_or_init(|| Outside::load(s))
}

/// [`outside`], for whoever may be the first to ask. Finding a secret can call a remote service, so
/// that stays off the async workers.
pub(crate) async fn loaded(s: &Arc<AppState>) -> &Outside {
    if s.outside.get().is_none() {
        let of = s.clone();
        let _ = tokio::task::spawn_blocking(move || outside(&of).lines.len()).await;
    }
    outside(s)
}

/// Send what is due, until the process exits. An instance that is stopping claims nothing more,
/// and its shutdown waits for the messages it is sending.
pub(crate) async fn delivery_loop(s: Arc<AppState>) {
    let lines = &loaded(&s).await.lines;
    let Some(pg) = s.pg.clone().filter(|_| !lines.is_empty()) else {
        return;
    };
    if s.config.public_url.is_none() {
        tracing::warn!(
            "SEIKIKA_PUBLIC_URL is not set: notifications outside the portal have no link to it"
        );
    }
    // Before the first snapshot, so that what is sent as soon as the portal is ready goes out too.
    for channel in lines.iter().map(|l| &l.channel.name) {
        if let Err(e) = pg.start_channel(&s.manifest.portal.name, channel).await {
            tracing::warn!(error = %e, %channel, "could not start a notification channel yet");
        }
    }
    // Each on its own, so that a receiver that does not answer delays nobody else's messages.
    join_all(lines.iter().map(|line| send_on(&s, &pg, line))).await;
}

async fn send_on(s: &Arc<AppState>, pg: &PgStore, line: &Line) {
    while !s.control.draining() {
        match pass(s, pg, line).await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(e) => {
                tracing::warn!(error = %e, channel = %line.channel.name, "could not send notifications");
            }
        }
        tokio::time::sleep(EVERY).await;
    }
}

/// Queue what is new and send one batch. `true` when there may be more right away.
async fn pass(s: &Arc<AppState>, pg: &PgStore, line: &Line) -> Result<bool, StoreError> {
    let Some(p) = s.snapshot() else {
        return Ok(false);
    };
    queue(s, pg, &p, line).await?;
    let portal = &s.manifest.portal.name;
    let sending = crate::control::Executing::start(s);
    let claimed = pg
        .claim_deliveries(portal, std::slice::from_ref(&line.channel), AT_ONCE, LEASE)
        .await?;
    let full = claimed.len() as i64 == AT_ONCE;
    for result in join_all(claimed.iter().map(|d| deliver(s, pg, line, d))).await {
        result?;
    }
    drop(sending);
    Ok(full)
}

/// The members of each group, from the relations this snapshot publishes. It only picks who to
/// consider: `check` asks the authorization model about each of them before sending.
struct Members<'a>(HashMap<&'a str, Vec<&'a str>>);

impl<'a> Members<'a> {
    fn read(p: &'a Published) -> Self {
        let mut members: HashMap<&str, Vec<&str>> = HashMap::new();
        for tuple in &p.derived.tuples {
            if let (Some(group), Some(user)) = (tuple["object"].as_str(), tuple["user"].as_str())
                && group.starts_with("group:")
            {
                members.entry(group).or_default().push(user);
            }
        }
        Self(members)
    }

    /// Everyone in `group`, through nested groups too, in lower case.
    fn of(&self, group: &str, found: &mut BTreeSet<String>) {
        let mut seen = BTreeSet::from([group]);
        let mut next = vec![group];
        while let Some(group) = next.pop() {
            for user in self.0.get(group).into_iter().flatten() {
                if user.starts_with("user:") {
                    found.insert(user.to_lowercase());
                } else if let Some((nested, _)) = user.split_once('#')
                    && seen.insert(nested)
                {
                    next.push(nested);
                }
            }
        }
    }
}

fn reached(p: &Published, members: &Members, n: &Fresh) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for recipient in &n.recipients {
        let recipient = match recipient.as_str() {
            OWNER => owner_of(p, &n.entity).unwrap_or_default(),
            other => other,
        };
        if recipient.starts_with("user:") {
            found.insert(recipient.to_lowercase());
        } else if recipient.starts_with("group:") {
            members.of(recipient, &mut found);
        }
    }
    found
}

async fn queue(
    s: &AppState,
    pg: &PgStore,
    p: &Arc<Published>,
    line: &Line,
) -> Result<(), StoreError> {
    let portal = &s.manifest.portal.name;
    let channel = &line.channel.name;
    let unsent = pg.unsent_notifications(portal, channel, SETTLE).await?;
    if unsent.next == unsent.cursor {
        return Ok(());
    }
    // Who a group or an owner is comes from this snapshot, so it has to be the published one.
    if s.permission_revision(p).await != Revision::Current {
        return Ok(());
    }
    let mut to = Vec::new();
    let mut directory = None;
    let members = Members::read(p);
    for n in &unsent.notifications {
        if Severity::named(n.message["severity"].as_str()) < line.least {
            continue;
        }
        let reached = reached(p, &members, n);
        let readers: Vec<String> = match &line.sender {
            Sender::Webhook { inbox, .. } => {
                let inbox = inbox.to_lowercase();
                let everyone = n.recipients.iter().any(|r| r == EVERYONE);
                (everyone || reached.contains("user:*") || reached.contains(&inbox))
                    .then_some(inbox)
                    .into_iter()
                    .collect()
            }
            Sender::Email(_) => {
                let directory = directory.get_or_insert_with(|| Directory::read(p));
                reached
                    .into_iter()
                    .filter(|reader| directory.address(reader).is_some())
                    .collect()
            }
        };
        to.extend(readers.into_iter().map(|r| (n.id.clone(), n.revision, r)));
    }
    pg.queue_deliveries(portal, channel, &unsent, &to).await?;
    Ok(())
}

/// Catalog users by lower-case id, with their id as written and their email.
struct Directory<'a> {
    users: HashMap<String, Option<(&'a str, &'a str)>>,
    /// Lower-case address → how many users have it.
    shared: HashMap<String, usize>,
}

impl<'a> Directory<'a> {
    fn read(p: &'a Published) -> Self {
        let mut users = HashMap::new();
        let mut shared = HashMap::new();
        for (id, e) in p.derived.entities.iter().filter(|(_, e)| e.kind == "User") {
            let email = e.fields.get("email").and_then(Value::as_str);
            let Some(email) = email.filter(|e| !e.is_empty()) else {
                continue;
            };
            *shared.entry(email.to_lowercase()).or_default() += 1;
            users
                .entry(id.to_lowercase())
                .and_modify(|known| *known = None)
                .or_insert(Some((id.as_str(), email)));
        }
        Self { users, shared }
    }

    /// The one user with this id and an address nobody else has, as sign-in requires too.
    fn address(&self, reader: &str) -> Option<(&'a str, &'a str)> {
        let (id, email) = (*self.users.get(reader)?)?;
        (self.shared.get(&email.to_lowercase()) == Some(&1)).then_some((id, email))
    }
}

/// What a claimed message may do now.
enum Checked {
    Send(Box<Message>, Option<String>),
    Skip(&'static str),
    /// It cannot be told yet.
    Later(&'static str),
}

/// Whether the reader could open this revision in their inbox now, and still wants to hear of it.
async fn check(s: &AppState, pg: &PgStore, line: &Line, d: &Delivery) -> Checked {
    let Some(p) = s.snapshot() else {
        return Checked::Later("the catalog is loading");
    };
    let (user, address) = match &line.sender {
        Sender::Webhook { inbox, .. } => (inbox.clone(), None),
        Sender::Email(_) => match Directory::read(&p).address(&d.reader) {
            Some((id, email)) => (id.to_owned(), Some(email.to_owned())),
            None => return Checked::Skip("the catalog has no address for this person alone"),
        },
    };
    let caller = Caller {
        subject: user.clone(),
        user,
        method: "notification",
        reader: Reader::default(),
    };
    let settings = match settings_of(s, &caller.user).await {
        Ok(settings) => settings,
        Err(_) => return Checked::Later("the person's settings could not be read"),
    };
    if address.is_some() && !settings.email {
        return Checked::Skip("the person turned email off");
    }
    let limit = if address.is_some() {
        EMAILS_AN_HOUR
    } else {
        REQUESTS_AN_HOUR
    };
    match pg
        .sent_last_hour(&s.manifest.portal.name, &d.channel, &d.reader)
        .await
    {
        Ok(sent) if sent >= limit => return Checked::Skip("over the hourly limit"),
        Ok(_) => {}
        Err(_) => return Checked::Later("the hourly limit could not be checked"),
    }
    let found = async {
        let select = Query {
            unread_only: true,
            muted: settings.muted,
            only: Some(d.id.clone()),
            limit: 1,
            ..addressed_to(s, &caller, &p).await?
        };
        let rows = super::select(s, &select)
            .await
            .map_err(super::unavailable)?;
        visible(s, &caller, &p, rows).await
    };
    let Ok(found) = found.await else {
        return Checked::Later("it could not be checked who may see it");
    };
    // The answers came from the published permissions, so they are this snapshot's only if it is
    // still the published one.
    if s.permission_revision(&p).await != Revision::Current {
        return Checked::Later("the catalog or permissions were changing");
    }
    match found.first().filter(|e| e.revision == d.revision) {
        Some(e) => Checked::Send(Box::new(Message::new(e, &outside(s).origin)), address),
        None => Checked::Skip("read, muted, replaced or no longer visible"),
    }
}

/// Check again a few times while a publication is under way, which takes moments.
async fn settled(s: &AppState, pg: &PgStore, line: &Line, d: &Delivery) -> Checked {
    let mut last = check(s, pg, line, d).await;
    for _ in 0..10 {
        if !matches!(last, Checked::Later(_)) {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        last = check(s, pg, line, d).await;
    }
    last
}

async fn deliver(s: &AppState, pg: &PgStore, line: &Line, d: &Delivery) -> Result<(), StoreError> {
    let outside = outside(s);
    let claimed = Instant::now();
    if usize::try_from(d.attempt).unwrap_or(0) > WAITS.len() + 1 {
        let gone = Outcome::Failed("its attempts kept being interrupted".into());
        return pg.finish_delivery(d, &gone).await;
    }
    let checked = tokio::time::timeout(CHECK_TIMEOUT, settled(s, pg, line, d)).await;
    let attempt = match checked.unwrap_or(Checked::Later("checking it took too long")) {
        Checked::Skip(why) => {
            return pg.finish_delivery(d, &Outcome::Skipped(why.into())).await;
        }
        Checked::Later(why) => Attempt::NotSent(why.into(), None),
        // This claim could end before the sending does.
        Checked::Send(..) if claimed.elapsed() + SEND_TIMEOUT >= LEASE => {
            Attempt::NotSent("checking it took too long".into(), None)
        }
        Checked::Send(message, address) => {
            let sent = async {
                match &line.sender {
                    Sender::Email(email) => {
                        let to = address.as_deref().unwrap_or_default();
                        email.send(&message, &outside.origin, to).await
                    }
                    Sender::Webhook { hook, .. } => {
                        let internal = &s.config.notify_internal;
                        hook.send(&message, &outside.origin, internal).await
                    }
                }
            };
            tokio::time::timeout(SEND_TIMEOUT, sent)
                .await
                .unwrap_or_else(|_| Attempt::Unclear("sending took too long".into()))
        }
    };
    let outcome = outcome(attempt, d.attempt, line.channel.repeatable);
    match &outcome {
        Outcome::Sent | Outcome::Skipped(_) => {}
        Outcome::Retry(why, _) | Outcome::Failed(why) | Outcome::Unknown(why) => {
            tracing::warn!(channel = %d.channel, notification = %d.id, attempt = d.attempt, "notification not sent: {why}");
        }
    }
    pg.finish_delivery(d, &outcome).await
}

/// What to record for an attempt. One whose result nobody knows is repeated only where the
/// receiver can recognize it.
fn outcome(attempt: Attempt, number: i32, repeatable: bool) -> Outcome {
    let (why, asked) = match attempt {
        Attempt::Sent => return Outcome::Sent,
        Attempt::Refused(why) => return Outcome::Failed(why),
        Attempt::Unclear(why) if !repeatable => return Outcome::Unknown(why),
        Attempt::Unclear(why) => (why, None),
        Attempt::NotSent(why, asked) => (why, asked),
    };
    let wait = usize::try_from(number - 1).ok().and_then(|n| WAITS.get(n));
    match wait {
        Some(wait) => Outcome::Retry(why, asked.unwrap_or_default().max(*wait)),
        None => Outcome::Failed(why),
    }
}

/// Each channel's last day, for the operator page: counts and the newest problem, never who was
/// sent what.
pub(crate) async fn status(s: &Arc<AppState>) -> Vec<Value> {
    let outside = loaded(s).await;
    let counts = match &s.pg {
        Some(pg) if !outside.lines.is_empty() => pg.delivery_status(&s.manifest.portal.name).await,
        _ => Ok(vec![]),
    };
    let unread = counts.is_err();
    let counts = counts.unwrap_or_default();
    let lines = outside.lines.iter().map(|line| {
        let name = &line.channel.name;
        let c = counts.iter().find(|c| c.channel == *name);
        let c = c.cloned().unwrap_or_default();
        let problem = if unread {
            Some("its record could not be read".to_owned())
        } else {
            c.problem
        };
        json!({"channel": name, "waiting": c.waiting, "sent": c.sent, "skipped": c.skipped,
               "failed": c.failed, "unknown": c.unknown, "problem": problem})
    });
    let broken = outside
        .broken
        .iter()
        .map(|(name, why)| json!({"channel": name, "off": true, "problem": why}));
    lines.chain(broken).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attempt_nobody_can_account_for_repeats_only_where_a_repeat_is_recognized() {
        let unclear = || Attempt::Unclear("?".into());
        assert_eq!(outcome(unclear(), 1, false), Outcome::Unknown("?".into()));
        assert_eq!(
            outcome(unclear(), 1, true),
            Outcome::Retry("?".into(), WAITS[0])
        );
        let busy = |wait| Attempt::NotSent("busy".into(), wait);
        let asked = Duration::from_secs(90);
        assert_eq!(
            outcome(busy(Some(asked)), 1, false),
            Outcome::Retry("busy".into(), asked)
        );
        assert_eq!(
            outcome(busy(None), 6, false),
            Outcome::Failed("busy".into())
        );
        let refused = Attempt::Refused("no".into());
        assert_eq!(outcome(refused, 1, true), Outcome::Failed("no".into()));
    }

    #[test]
    fn a_claim_outlasts_checking_and_sending() {
        assert!(CHECK_TIMEOUT + SEND_TIMEOUT < LEASE);
    }
}
