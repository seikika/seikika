//! Live reads (docs/design/connector-control.md §10): one question about one record, answered by a
//! connector process started for it. Nothing of the answer is stored: it never reaches the hub,
//! the store or Postgres, so what must not be kept, such as a log, is not.
//!
//! Each instance of the portal answers its own readers, and a full read in progress on the
//! connector's own session delays nobody. Only connectors that run in the image can be asked.

use crate::connectors::{config_of, connector_program, start, told};
use crate::state::AppState;
use seikika_connect::core::{check, session};
use seikika_connect::stdio::FrameReader;
use seikika_exec::line::{Call, Reply, message, welcome};
use seikika_model::manifest::Connector;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::process::Child;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Processes for live reads that may run at once.
const AT_ONCE: usize = 8;
/// How many of them one reader may use, so that others always get their turn.
const EACH: usize = 4;
/// How long a reader waits for a turn.
const TURN: Duration = Duration::from_secs(5);
/// How long the connector has to answer, and how much longer until it is given up on.
const ANSWER: Duration = Duration::from_secs(15);
const GRACE: Duration = Duration::from_secs(3);
const ID: &str = "cmd_1";

/// Turns to start a process.
pub(crate) struct Turns {
    all: Semaphore,
    /// By reader, for those who read now.
    each: Mutex<HashMap<String, Arc<Semaphore>>>,
}

impl Default for Turns {
    fn default() -> Self {
        Turns {
            all: Semaphore::new(AT_ONCE),
            each: Mutex::default(),
        }
    }
}

impl Turns {
    fn of(&self, reader: &str) -> Arc<Semaphore> {
        let mut each = self.each.lock().unwrap();
        // One that nobody waits for or holds is only in this map.
        each.retain(|_, own| Arc::strong_count(own) > 1);
        let own = each.entry(reader.to_owned());
        own.or_insert_with(|| Arc::new(Semaphore::new(EACH)))
            .clone()
    }

    /// One of the turns that `reader` may use, if it is free now.
    pub(crate) fn free(&self, reader: &str) -> Option<OwnedSemaphorePermit> {
        self.of(reader).try_acquire_owned().ok()
    }

    /// Wait for one of the turns that `reader` may use. [`ask`] then waits for its process.
    pub(crate) async fn own(&self, reader: &str) -> Result<OwnedSemaphorePermit, Unanswered> {
        let own = tokio::time::timeout(TURN, self.of(reader).acquire_owned()).await;
        own.map_err(|_| Unanswered::Busy)?
            .map_err(|_| Unanswered::Busy)
    }
}

/// What a connector answers about one record of `kind`, if this portal runs it.
pub(crate) fn reads(s: &AppState, connector: &Connector, kind: &str) -> Vec<String> {
    if connector.runtime != "in-image" || crate::connectors::disabled() {
        return Vec::new();
    }
    let registered = s.hub.registration(&connector.name);
    let reads = registered.map(|reg| reg.capabilities["reads"][kind].clone());
    reads
        .and_then(|reads| serde_json::from_value(reads).ok())
        .unwrap_or_default()
}

/// One question about one record.
pub(crate) struct Question<'a> {
    pub connector: &'a Connector,
    pub kind: &'a str,
    pub external_id: &'a str,
    /// What to read, one of the connector's `capabilities.reads`.
    pub read: &'a str,
    pub inputs: Value,
}

/// Why there is no answer.
#[derive(Debug)]
pub(crate) enum Unanswered {
    /// Too many others are reading.
    Busy,
    /// The source no longer has what was asked about.
    Gone,
    /// The connector says why, in words for the reader.
    Refused(String),
    /// The connector could not be started, broke off or took too long. The server's log says which.
    Failed,
}

/// Asks the connector, and returns the `outputs` it completed with. `_own` is the reader's turn.
pub(crate) async fn ask(
    s: &AppState,
    _own: OwnedSemaphorePermit,
    q: &Question<'_>,
) -> Result<Value, Unanswered> {
    let turn = tokio::time::timeout(TURN, s.live.all.acquire()).await;
    let Ok(Ok(_turn)) = turn else {
        return Err(Unanswered::Busy);
    };
    let failed = |why: String| {
        tracing::warn!(connector = %q.connector.name, read = q.read, error = %why, "live read failed");
        Unanswered::Failed
    };
    // Finding a secret can call a remote service, so it stays off the async workers.
    let connector = q.connector.clone();
    let (program, config) =
        tokio::task::spawn_blocking(move || (connector_program(&connector), config_of(&connector)))
            .await
            .map_err(|e| failed(e.to_string()))?;
    let mut child = start(
        s,
        &q.connector.name,
        &program,
        &config,
        std::process::Stdio::inherit(),
    )
    .unwrap_or_else(|| Err(io::Error::other("it may not start unconfined")))
    .map_err(|e| failed(format!("cannot start it: {e}")))?;
    // The process is killed when `child` is dropped, also when the reader goes away.
    let reply = tokio::time::timeout(ANSWER + GRACE, exchange(q, &mut child))
        .await
        .map_err(|_| failed("it did not answer in time".into()))?
        .map_err(|e| failed(e.to_string()))?;
    match reply.status.as_str() {
        "succeeded" => match reply.result.get("outputs") {
            Some(answer) => Ok(answer.clone()),
            None => Err(Unanswered::Gone),
        },
        "failed" => {
            let said = reply.errors.first().and_then(|e| e["message"].as_str());
            Err(Unanswered::Refused(said.unwrap_or("it failed").to_owned()))
        }
        other => Err(failed(format!("its read ended {other}"))),
    }
}

async fn exchange(q: &Question<'_>, child: &mut Child) -> io::Result<Reply> {
    let mut stdin = child.stdin.take().expect("piped connector stdin");
    let stdout = child.stdout.take().expect("piped connector stdout");
    let mut frames = FrameReader::new(BufReader::new(stdout));
    let gone = || io::Error::other("it exited before it answered");
    let (register, _) = frames.next_frame().await?.ok_or_else(gone)?;
    session::open(&register).map_err(io::Error::other)?;
    let command = message(
        ID,
        &Call::new(
            "read",
            json!({"kind": q.kind, "external_ids": [q.external_id], "read": q.read,
                   "inputs": q.inputs}),
            ANSWER,
        ),
    );
    stdin
        .write_all(format!("{}\n{command}\n", welcome()).as_bytes())
        .await?;
    let mut replies = Vec::new();
    loop {
        let (reply, _) = frames.next_frame().await?.ok_or_else(gone)?;
        // Only where it breaks the schema: the words can quote what must not be logged.
        if let Some(problem) = check::problems(&reply, None).first() {
            let at = &problem.pointer;
            return Err(io::Error::other(format!("invalid message at `{at}`")));
        }
        if reply["type"] == "log" {
            told(&q.connector.name, &reply);
            continue;
        }
        let done = reply["type"] == "complete" && reply["command_id"] == ID;
        replies.push(reply);
        if done {
            return Reply::from_messages(ID, &replies).map_err(io::Error::other);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_reader_leaves_turns_for_the_others() {
        let turns = Turns::default();
        let ann: Vec<_> = (0..EACH).map(|_| turns.free("ann").unwrap()).collect();
        assert!(turns.free("ann").is_none());
        let mut next = Box::pin(turns.own("ann"));
        assert!(futures_util::poll!(next.as_mut()).is_pending());
        assert!(turns.free("bob").is_some());
        drop(ann);
        drop(next.await.unwrap());
        // Who reads nothing now is not remembered.
        turns.free("bob");
        assert_eq!(turns.each.lock().unwrap().len(), 1);
    }
}
