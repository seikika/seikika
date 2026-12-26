//! What tools answered for live panels. An answer serves every reader who may see the panel for a
//! minute, so a busy page costs the tool one request, and it is only ever in this process's
//! memory.

use crate::live::{Question, Unanswered, ask, reads};
use crate::state::AppState;
use seikika_connect::hub::now;
use seikika_model::manifest::Connector;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
}

impl Kept {
    fn serves(&self, fresh: bool) -> bool {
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
                kept.map_or(true, |k| k.as_ref().is_some_and(|k| k.serves(false)))
            };
            slots.retain(|_, slot| serves(slot));
        }
        slots.entry(ask).or_default().clone()
    }

    pub(super) async fn get(
        &self,
        s: &AppState,
        connector: &Connector,
        kind: &str,
        key: &str,
        fresh: bool,
    ) -> Arc<Kept> {
        let slot = self.slot((connector.name.clone(), kind.to_owned(), key.to_owned()));
        let mut slot = slot.lock().await;
        if let Some(kept) = slot.as_ref().filter(|k| k.serves(fresh)) {
            return kept.clone();
        }
        let kept = Arc::new(Kept {
            answer: read(s, connector, kind, key).await,
            since: Instant::now(),
            read_at: now(),
        });
        *slot = Some(kept.clone());
        kept
    }
}

async fn read(
    s: &AppState,
    connector: &Connector,
    kind: &str,
    key: &str,
) -> Result<Option<Vec<Value>>, String> {
    if !reads(s, connector, kind).iter().any(|r| r == READ) {
        return Err(format!(
            "connector {} does not answer live reads in this portal now",
            connector.name
        ));
    }
    let question = Question {
        connector,
        kind,
        external_id: &format!("key:{key}"),
        read: READ,
        inputs: json!({}),
    };
    match ask(s, &question).await {
        Ok(mut outputs) => match outputs[READ].take() {
            Value::Array(items) => Ok(Some(items)),
            _ => Err("the connector's answer has no items".into()),
        },
        Err(Unanswered::Gone) => Ok(None),
        Err(Unanswered::Busy) => Err("many people are reading now; try again shortly".into()),
        Err(Unanswered::Refused(said)) => Err(said),
        Err(Unanswered::Failed) => {
            Err("the connector did not answer; the portal's log says why".into())
        }
    }
}
