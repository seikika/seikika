//! What tools answered for live panels. An answer serves every reader who may see the panel for a
//! minute, so a busy page costs the tool one request, and it is only ever in this process's
//! memory.

use seikika_api::capability::{AppState, Question, Unanswered, ask, reads};
use seikika_connect::hub::now;
use seikika_model::manifest::Connector;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::OwnedSemaphorePermit;

/// What a connector's `reads` calls the records of one key.
const READ: &str = "items";
/// How long an answer is repeated.
const KEEP: Duration = Duration::from_secs(60);
/// How long a failure is, and an answer to readers who ask for a fresh one.
const KEEP_BRIEFLY: Duration = Duration::from_secs(5);
/// Answers kept before old ones are dropped.
const MANY: usize = 1000;

/// One tool's answer about one key.
pub(super) struct Kept {
    since: Instant,
    /// Unix seconds.
    pub read_at: u64,
    /// The records, `None` when the tool does not know the key, or why there is no answer.
    pub answer: Result<Option<Vec<Value>>, String>,
    /// Nobody asked the tool, because too many others were asking theirs.
    busy: bool,
}

impl Kept {
    fn of(answer: Result<Vec<Value>, Unanswered>) -> Self {
        Kept {
            since: Instant::now(),
            read_at: now(),
            busy: matches!(answer, Err(Unanswered::Busy)),
            answer: match answer {
                Ok(items) => Ok(Some(items)),
                Err(Unanswered::Gone) => Ok(None),
                Err(Unanswered::Busy) => {
                    Err("too many reads are running now; try again shortly".into())
                }
                Err(Unanswered::Refused(said)) => Err(said),
                Err(Unanswered::Failed) => {
                    Err("the connector did not answer; the portal's log says why".into())
                }
            },
        }
    }

    /// Whether it answers a reader who came at `arrived`. That it was busy tells only those who
    /// waited meanwhile.
    fn serves(&self, fresh: bool, arrived: Instant) -> bool {
        if self.busy {
            return self.since > arrived;
        }
        let keep = if fresh || self.answer.is_err() {
            KEEP_BRIEFLY
        } else {
            KEEP
        };
        self.since.elapsed() < keep
    }
}

/// Connector, record kind and key.
type Ask = (String, String, String);
/// Held while the tool is asked, so readers who arrive together wait for one answer.
type Slot = Arc<tokio::sync::Mutex<Option<Arc<Kept>>>>;

#[derive(Default)]
pub(crate) struct Answers(Mutex<HashMap<Ask, Slot>>);

impl Answers {
    fn slot(&self, ask: Ask) -> Slot {
        let mut slots = self.0.lock().unwrap();
        if slots.len() >= MANY {
            // A slot that is locked is being filled now.
            let serves = |slot: &Slot| {
                let kept = slot.try_lock();
                kept.map_or(true, |k| {
                    k.as_ref().is_some_and(|k| k.serves(false, Instant::now()))
                })
            };
            slots.retain(|_, slot| serves(slot));
        }
        slots.entry(ask).or_default().clone()
    }

    /// What the tool says about `key`, for `reader`.
    pub(super) async fn get(
        &self,
        s: &AppState,
        reader: &str,
        connector: &Connector,
        kind: &str,
        key: &str,
        fresh: bool,
    ) -> Arc<Kept> {
        let slot = self.slot((connector.name.clone(), kind.to_owned(), key.to_owned()));
        let arrived = Instant::now();
        let serves = |kept: &Arc<Kept>| kept.serves(fresh, arrived);
        let mut held = slot.lock().await;
        if let Some(kept) = held.clone().filter(serves) {
            return kept;
        }
        let turn = match s.live.free(reader) {
            Some(turn) => turn,
            // This reader has to wait for their own reads. Others need not wait for that.
            None => {
                drop(held);
                let Ok(turn) = s.live.own(reader).await else {
                    return Arc::new(Kept::of(Err(Unanswered::Busy)));
                };
                held = slot.lock().await;
                if let Some(kept) = held.clone().filter(serves) {
                    return kept;
                }
                turn
            }
        };
        let kept = Arc::new(Kept::of(read(s, turn, connector, kind, key).await));
        *held = Some(kept.clone());
        kept
    }
}

async fn read(
    s: &AppState,
    turn: OwnedSemaphorePermit,
    connector: &Connector,
    kind: &str,
    key: &str,
) -> Result<Vec<Value>, Unanswered> {
    if !reads(s, connector, kind).iter().any(|r| r == READ) {
        let name = &connector.name;
        return Err(Unanswered::Refused(match s.hub.registration(name) {
            None => format!(
                "the connector {name} is not running, often because a secret is not set; the Operations page tells an administrator why"
            ),
            Some(_) => format!("the connector {name} does not answer live reads in this portal"),
        }));
    }
    let question = Question {
        connector,
        kind,
        external_id: &format!("key:{key}"),
        read: READ,
        inputs: json!({}),
    };
    let answer = ask(s, turn, &question).await;
    s.live.note(&connector.name, kind, &answer);
    match answer?[READ].take() {
        Value::Array(items) => Ok(items),
        _ => Err(Unanswered::Refused(
            "the connector's answer has no items".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn that_the_portal_was_busy_is_no_answer_for_later_readers() {
        let before = Instant::now();
        let busy = Kept::of(Err(Unanswered::Busy));
        assert!(busy.serves(true, before));
        assert!(!busy.serves(false, Instant::now()));
        let refused = Kept::of(Err(Unanswered::Refused("no".into())));
        assert!(refused.serves(true, Instant::now()));
    }
}
