//! One question asked for many callers. A read has to know whether its snapshot is still the one
//! published in Postgres, and under load many reads ask that at once. Callers that arrive before a
//! round is put share its answer; one that arrives later starts the next round. So every caller
//! gets an answer to a question asked after it arrived, never one kept from before.

use std::future::Future;
use std::sync::{Arc, Mutex};
use tokio::sync::{OnceCell, Semaphore};

type Round<T> = Arc<OnceCell<T>>;

/// Callers sharing the answers to one question.
pub(crate) struct Rounds<T> {
    /// The round callers can still join: it has not been put yet.
    open: Mutex<Option<Round<T>>>,
    /// One question at a time, so callers gather in the open round while one is out.
    turn: Semaphore,
}

impl<T> Default for Rounds<T> {
    fn default() -> Self {
        Self {
            open: Mutex::new(None),
            turn: Semaphore::new(1),
        }
    }
}

impl<T: Clone> Rounds<T> {
    /// The answer to `question`, put after this call was made. If the caller putting it goes
    /// away, another caller in the round puts it again.
    pub(crate) async fn ask<F: Future<Output = T>>(&self, question: impl FnOnce() -> F) -> T {
        let round = self.open.lock().unwrap().get_or_insert_default().clone();
        round
            .get_or_init(|| async {
                let _turn = self.turn.acquire().await;
                self.open
                    .lock()
                    .unwrap()
                    .take_if(|open| Arc::ptr_eq(open, &round));
                question().await
            })
            .await
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tokio::sync::Notify;

    /// A question whose answer is how many times it has been put, and which waits to be let go.
    #[derive(Default)]
    struct Slow {
        rounds: Rounds<u32>,
        put: AtomicU32,
        go: Notify,
    }

    impl Slow {
        fn ask(self: &Arc<Self>) -> tokio::task::JoinHandle<u32> {
            let slow = self.clone();
            tokio::spawn(async move {
                let question = || async {
                    let n = slow.put.fetch_add(1, Ordering::SeqCst) + 1;
                    slow.go.notified().await;
                    n
                };
                slow.rounds.ask(question).await
            })
        }

        async fn settle(&self) {
            for _ in 0..50 {
                tokio::task::yield_now().await;
            }
        }
    }

    #[tokio::test]
    async fn a_caller_never_gets_an_answer_to_a_question_put_before_it_arrived() {
        let slow = Arc::new(Slow::default());
        let first = slow.ask();
        slow.settle().await;
        let later: Vec<_> = (0..20).map(|_| slow.ask()).collect();
        slow.settle().await;
        assert_eq!(slow.put.load(Ordering::SeqCst), 1);
        slow.go.notify_one();
        assert_eq!(first.await.unwrap(), 1);
        slow.settle().await;
        slow.go.notify_one();
        for caller in later {
            assert_eq!(caller.await.unwrap(), 2, "twenty callers share the second");
        }
        slow.go.notify_one();
        assert_eq!(
            slow.ask().await.unwrap(),
            3,
            "nothing is kept once answered"
        );
    }

    #[tokio::test]
    async fn a_caller_that_goes_away_leaves_its_question_to_the_others() {
        let slow = Arc::new(Slow::default());
        let first = slow.ask();
        slow.settle().await;
        let (asking, waiting) = (slow.ask(), slow.ask());
        slow.settle().await;
        first.abort();
        slow.settle().await;
        assert_eq!(slow.put.load(Ordering::SeqCst), 2);
        asking.abort();
        slow.settle().await;
        assert_eq!(slow.put.load(Ordering::SeqCst), 3);
        slow.go.notify_one();
        assert_eq!(waiting.await.unwrap(), 3);
    }
}
