//! Room for pages in memory. A page as nodes takes hundreds of times the space of its text, and its
//! answer stays until the client has read it, so both are limited for the whole instance.

use axum::body::Bytes;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Text that may be turned into nodes at once, in bytes. One page of the largest size fills it.
const READING: u32 = 1 << 20;
/// Pages with less text than this do not wait for it: the turns limit how many are read at once.
const SHORT: usize = 32 << 10;
/// Answers that may wait for their clients at once, in bytes, and how many of them for one caller.
const ANSWERS: usize = 256 << 20;
const EACH: usize = 64 << 20;
/// Answers smaller than this are not counted, as those of other reads are not.
const SMALL: usize = 256 << 10;

/// The room of one instance.
#[derive(Debug)]
pub(crate) struct Room {
    reading: Arc<Semaphore>,
    waiting: Arc<Waiting>,
}

/// Answers that wait for their clients: bytes in all, and by caller.
#[derive(Debug, Default)]
struct Waiting(Mutex<(usize, HashMap<String, usize>)>);

/// An answer that is counted until its last byte is sent or its client is gone.
struct Counted {
    answer: Vec<u8>,
    caller: String,
    waiting: Arc<Waiting>,
}

impl AsRef<[u8]> for Counted {
    fn as_ref(&self) -> &[u8] {
        &self.answer
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        let mut waiting = self.waiting.0.lock().unwrap();
        waiting.0 -= self.answer.len();
        if let Some(own) = waiting.1.get_mut(&self.caller) {
            *own -= self.answer.len();
            if *own == 0 {
                waiting.1.remove(&self.caller);
            }
        }
    }
}

impl Default for Room {
    fn default() -> Self {
        Self {
            reading: Arc::new(Semaphore::new(READING as usize)),
            waiting: Arc::default(),
        }
    }
}

impl Room {
    /// Whether a page with this much text waits for [`Room::reading`].
    pub(super) fn is_long(text: usize) -> bool {
        text >= SHORT
    }

    /// Wait until a page with this much text may be read. Keep the permit until its nodes are gone.
    pub(super) async fn reading(&self, text: usize) -> OwnedSemaphorePermit {
        let room = u32::try_from(text).unwrap_or(READING).min(READING);
        let reading = self.reading.clone().acquire_many_owned(room).await;
        reading.expect("never closed")
    }

    /// Keep `answer` until it is sent; `None` when too much waits already.
    pub(super) fn keep(&self, caller: &str, mut answer: Vec<u8>) -> Option<Bytes> {
        answer.shrink_to_fit();
        let size = answer.len();
        if size < SMALL {
            return Some(answer.into());
        }
        {
            let mut waiting = self.waiting.0.lock().unwrap();
            let own = waiting.1.get(caller).copied().unwrap_or_default();
            // One answer alone is always sent, however large it is.
            if (own > 0 && own + size > EACH) || (waiting.0 > 0 && waiting.0 + size > ANSWERS) {
                return None;
            }
            waiting.0 += size;
            waiting.1.insert(caller.to_owned(), own + size);
        }
        Some(Bytes::from_owner(Counted {
            answer,
            caller: caller.to_owned(),
            waiting: self.waiting.clone(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_counted_until_their_last_byte_is_gone() {
        let room = Room::default();
        let answer = || vec![b' '; EACH / 2];
        let first = room.keep("ann", answer()).unwrap();
        let second = room.keep("ann", answer()).unwrap();
        assert!(room.keep("ann", answer()).is_none());
        // Small answers and other callers go on.
        assert!(room.keep("ann", vec![b' '; SMALL - 1]).is_some());
        assert!(room.keep("bob", answer()).is_some());
        let rest = second.slice(EACH / 2 - 1..);
        drop(second);
        assert!(room.keep("ann", answer()).is_none());
        drop(rest);
        assert!(room.keep("ann", answer()).is_some());
        drop(first);
        let waiting = room.waiting.0.lock().unwrap();
        assert!(waiting.0 == 0 && waiting.1.is_empty());
    }

    #[test]
    fn all_callers_together_have_a_limit_and_one_large_answer_is_sent() {
        let room = Room::default();
        let callers = ["a", "b", "c", "d"];
        let kept: Vec<_> = callers
            .iter()
            .map(|caller| room.keep(caller, vec![b' '; EACH]).unwrap())
            .collect();
        assert!(room.keep("e", vec![b' '; SMALL]).is_none());
        drop(kept);
        assert!(room.keep("e", vec![b' '; ANSWERS + 1]).is_some());
    }

    #[tokio::test]
    async fn long_pages_are_read_one_after_another() {
        let room = Room::default();
        let first = room.reading(2 << 20).await;
        let next = tokio::time::Duration::from_millis(50);
        assert!(
            tokio::time::timeout(next, room.reading(SHORT))
                .await
                .is_err()
        );
        drop(first);
        let _half = room.reading(READING as usize / 2).await;
        let _other = room.reading(READING as usize / 2).await;
    }
}
