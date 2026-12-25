//! Authorization decisions made against one snapshot, shared by the reads of that snapshot.
//!
//! Every tuple is derived, so tuples change only when a snapshot is published, and a decision
//! holds for exactly the snapshot it was made in: unlike a TTL cache, a new entity or a revoked
//! grant is never served stale.
//!
//! OpenFGA defines the answers. Where the snapshot's tuples settle a check, [`TupleGraph`] gives
//! OpenFGA's answer without the call, which is what a first read of a new snapshot would otherwise
//! wait for. [`Checks`] chooses who answers.
//!
//! Concurrent reads of a new snapshot ask the same questions. Each tuple is asked of the
//! authorizer once: the first read to miss it claims it, and the others wait for that answer
//! rather than asking again. Before this, eight readers of a 600-entity catalog each ran every
//! check, and the first answers after a new snapshot took several seconds.

use seikika_authz::graph::TupleGraph;
use seikika_authz::{Authorizer, Tuple};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Mutex;
use tokio::sync::Notify;

/// Who answers a check that a snapshot's own tuples settle (`SEIKIKA_AUTHZ_CHECKS`). OpenFGA
/// answers every other check whichever is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Checks {
    /// The snapshot's tuples.
    #[default]
    Snapshot,
    /// OpenFGA, with an error logged wherever the snapshot's tuples would have answered otherwise.
    Verify,
    /// OpenFGA.
    OpenFga,
}

impl Checks {
    pub const VAR: &str = "SEIKIKA_AUTHZ_CHECKS";

    /// A value of the variable; empty is `snapshot`.
    pub fn parse(v: &str) -> Result<Self, String> {
        match v.trim() {
            "" | "snapshot" => Ok(Self::Snapshot),
            "verify" => Ok(Self::Verify),
            "openfga" => Ok(Self::OpenFga),
            other => Err(format!(
                "{}={other}: expected `snapshot`, `verify` or `openfga`",
                Self::VAR
            )),
        }
    }

    /// The setting from the environment, or why its value is not one.
    pub fn from_env() -> Result<Self, String> {
        std::env::var(Self::VAR).map_or(Ok(Self::default()), |v| Self::parse(&v))
    }
}

#[derive(Debug, Default)]
struct Known {
    answers: HashMap<Tuple, bool>,
    /// Tuples a read has claimed and is asking the authorizer about now.
    asking: HashSet<Tuple>,
}

/// Authorization decisions made against one snapshot.
#[derive(Debug, Default)]
pub struct Decisions {
    known: Mutex<Known>,
    /// Woken whenever claimed tuples are answered or given up.
    settled: Notify,
    /// The snapshot's tuples, when they are known to be the ones the authorizer reads.
    graph: Option<TupleGraph>,
    checks: Checks,
}

/// Gives up whatever its read still holds when the read ends, answered or not, so that a read
/// cancelled mid-check (a client that went away) never leaves the others waiting.
struct Claim<'a> {
    decisions: &'a Decisions,
    tuples: Vec<Tuple>,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let mut known = self.decisions.known.lock().unwrap();
        for t in &self.tuples {
            known.asking.remove(t);
        }
        drop(known);
        self.decisions.settled.notify_waiters();
    }
}

impl Decisions {
    /// Bounds memory per snapshot; past it, decisions are still made, just not kept.
    const MAX: usize = 200_000;

    /// No decisions yet. `graph` must hold exactly the tuples the authorizer reads for this
    /// snapshot, or be `None`.
    pub fn new(graph: Option<TupleGraph>, checks: Checks) -> Self {
        Self {
            graph: graph.filter(|_| checks != Checks::OpenFga),
            checks,
            ..Default::default()
        }
    }

    /// The answer to each of `checks`, in order, from those kept, the snapshot's tuples or
    /// `authz`.
    pub async fn decide(
        &self,
        checks: &[Tuple],
        authz: &dyn Authorizer,
    ) -> Result<Vec<bool>, String> {
        self.resolve(checks, |misses| self.answer(misses, authz))
            .await
    }

    async fn answer(&self, asked: Vec<Tuple>, authz: &dyn Authorizer) -> Result<Vec<bool>, String> {
        let Some(graph) = &self.graph else {
            return authz.batch_check(&asked).await;
        };
        let from_tuples: Vec<Option<bool>> = asked
            .iter()
            .map(|(user, relation, object)| graph.check(user, relation, object).ok())
            .collect();
        if self.checks == Checks::Verify {
            let answers = authz.batch_check(&asked).await?;
            for ((check, ours), reference) in asked.iter().zip(from_tuples).zip(&answers) {
                if ours.is_some_and(|ours| ours != *reference) {
                    tracing::error!(
                        ?check,
                        openfga = reference,
                        "the snapshot's tuples disagree with OpenFGA"
                    );
                }
            }
            return Ok(answers);
        }
        let left: Vec<Tuple> = asked
            .iter()
            .zip(&from_tuples)
            .filter(|(_, answer)| answer.is_none())
            .map(|(check, _)| check.clone())
            .collect();
        let answers = if left.is_empty() {
            Vec::new()
        } else {
            authz.batch_check(&left).await?
        };
        if answers.len() != left.len() {
            return Err("authorizer returned the wrong number of results".into());
        }
        let mut answers = answers.into_iter();
        Ok(from_tuples
            .into_iter()
            .map(|known| known.or_else(|| answers.next()).unwrap_or(false))
            .collect())
    }

    /// The decision made on `t` in this snapshot, if one was kept.
    pub fn get(&self, t: &Tuple) -> Option<bool> {
        self.known.lock().unwrap().answers.get(t).copied()
    }

    /// The answer to each of `checks`, in order: those already known, those another read is
    /// asking about (once it has its answer), and the rest from `ask`, called at most once per
    /// round with only the tuples this read claimed. An error from `ask` fails this read; the
    /// reads waiting on it then claim those tuples and ask again themselves.
    pub async fn resolve<F, Fut>(&self, checks: &[Tuple], ask: F) -> Result<Vec<bool>, String>
    where
        F: Fn(Vec<Tuple>) -> Fut,
        Fut: Future<Output = Result<Vec<bool>, String>>,
    {
        let mut out: Vec<Option<bool>> = vec![None; checks.len()];
        loop {
            let settled = self.settled.notified();
            tokio::pin!(settled);
            // Registered before the claims are read, so an answer that lands between reading
            // them and waiting still wakes this read.
            settled.as_mut().enable();
            let (mine, waiting) = self.claim(checks, &mut out);
            if !mine.is_empty() {
                let claim = Claim {
                    decisions: self,
                    tuples: mine.iter().map(|&i| checks[i].clone()).collect(),
                };
                let answers = ask(claim.tuples.clone()).await?;
                if answers.len() != mine.len() {
                    return Err("authorizer returned the wrong number of results".into());
                }
                let mut known = self.known.lock().unwrap();
                for (&i, allowed) in mine.iter().zip(answers) {
                    if known.answers.len() < Self::MAX {
                        known.answers.insert(checks[i].clone(), allowed);
                    }
                    out[i] = Some(allowed);
                }
                drop(known);
                drop(claim);
            }
            if !waiting {
                return Ok(out.into_iter().map(|o| o.unwrap_or(false)).collect());
            }
            if mine.is_empty() {
                settled.await;
            }
        }
    }

    /// Fill `out` from what is known, claim the unclaimed rest, and say whether any are still
    /// being asked about by another read.
    fn claim(&self, checks: &[Tuple], out: &mut [Option<bool>]) -> (Vec<usize>, bool) {
        let mut known = self.known.lock().unwrap();
        let (mut mine, mut waiting) = (Vec::new(), false);
        let mut claimed = HashSet::new();
        for (i, t) in checks.iter().enumerate() {
            if out[i].is_some() {
                continue;
            }
            if let Some(&allowed) = known.answers.get(t) {
                out[i] = Some(allowed);
            } else if claimed.contains(t) {
                // The same tuple twice in one read: answered with its first occurrence below.
                waiting = true;
            } else if known.asking.insert(t.clone()) {
                claimed.insert(t.clone());
                mine.push(i);
            } else {
                waiting = true;
            }
        }
        (mine, waiting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    fn tuples(n: usize) -> Vec<Tuple> {
        (0..n)
            .map(|i| ("user:a".into(), "view".into(), format!("service:{i}")))
            .collect()
    }

    type Answer = std::pin::Pin<Box<dyn Future<Output = Result<Vec<bool>, String>> + Send>>;

    /// An authorizer that allows even-numbered services, counts what it is asked, and takes a
    /// while to answer, so concurrent reads overlap.
    fn authorizer(asked: Arc<AtomicUsize>) -> impl Fn(Vec<Tuple>) -> Answer {
        move |batch: Vec<Tuple>| {
            let asked = asked.clone();
            Box::pin(async move {
                asked.fetch_add(batch.len(), Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(20)).await;
                Ok(batch
                    .iter()
                    .map(|(_, _, o)| {
                        o.trim_start_matches("service:").parse::<usize>().unwrap() % 2 == 0
                    })
                    .collect())
            })
        }
    }

    #[tokio::test]
    async fn concurrent_reads_of_a_new_snapshot_ask_each_tuple_once() {
        let decisions = Arc::new(Decisions::default());
        let asked = Arc::new(AtomicUsize::new(0));
        let checks = tuples(300);
        let reads: Vec<_> = (0..8)
            .map(|_| {
                let (decisions, asked, checks) = (decisions.clone(), asked.clone(), checks.clone());
                tokio::spawn(async move { decisions.resolve(&checks, authorizer(asked)).await })
            })
            .collect();
        for read in reads {
            let answers = read.await.unwrap().unwrap();
            assert_eq!(answers.len(), 300);
            assert!(answers.iter().enumerate().all(|(i, &a)| a == (i % 2 == 0)));
        }
        assert_eq!(
            asked.load(Ordering::SeqCst),
            300,
            "each tuple asked once, not once per read"
        );
        decisions
            .resolve(&checks, authorizer(asked.clone()))
            .await
            .unwrap();
        assert_eq!(
            asked.load(Ordering::SeqCst),
            300,
            "a later read asks nothing"
        );
    }

    #[tokio::test]
    async fn a_read_cancelled_while_asking_leaves_its_tuples_to_the_next() {
        let decisions = Arc::new(Decisions::default());
        let checks = tuples(10);
        let stuck = {
            let (decisions, checks) = (decisions.clone(), checks.clone());
            tokio::spawn(async move {
                decisions
                    .resolve(&checks, |_| {
                        std::future::pending::<Result<Vec<bool>, String>>()
                    })
                    .await
            })
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
        let asked = Arc::new(AtomicUsize::new(0));
        let waiter = {
            let (decisions, checks, asked) = (decisions.clone(), checks.clone(), asked.clone());
            tokio::spawn(async move { decisions.resolve(&checks, authorizer(asked)).await })
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!(
            asked.load(Ordering::SeqCst),
            0,
            "the waiter waits for the claim"
        );
        stuck.abort();
        let answers = tokio::time::timeout(Duration::from_secs(2), waiter)
            .await
            .expect("the waiter is not left waiting")
            .unwrap()
            .unwrap();
        assert_eq!(answers[0..2], [true, false]);
        assert_eq!(asked.load(Ordering::SeqCst), 10);
    }

    #[tokio::test]
    async fn a_failed_check_fails_its_read_and_the_waiters_ask_again() {
        let decisions = Arc::new(Decisions::default());
        let checks = tuples(4);
        let failing = {
            let (decisions, checks) = (decisions.clone(), checks.clone());
            tokio::spawn(async move {
                decisions
                    .resolve(&checks, |_| async {
                        tokio::time::sleep(Duration::from_millis(40)).await;
                        Err::<Vec<bool>, _>("timeout".to_owned())
                    })
                    .await
            })
        };
        tokio::time::sleep(Duration::from_millis(10)).await;
        let asked = Arc::new(AtomicUsize::new(0));
        let waiter = decisions
            .resolve(&checks, authorizer(asked.clone()))
            .await
            .unwrap();
        assert_eq!(failing.await.unwrap().unwrap_err(), "timeout");
        assert_eq!(waiter, [true, false, true, false]);
        assert_eq!(asked.load(Ordering::SeqCst), 4);
        assert_eq!(decisions.get(&checks[1]), Some(false));
    }

    #[tokio::test]
    async fn a_tuple_asked_twice_in_one_read_is_answered_both_times() {
        let decisions = Decisions::default();
        let mut checks = tuples(3);
        checks.push(checks[0].clone());
        let asked = Arc::new(AtomicUsize::new(0));
        let answers = decisions
            .resolve(&checks, authorizer(asked.clone()))
            .await
            .unwrap();
        assert_eq!(answers, [true, false, true, true]);
        assert_eq!(asked.load(Ordering::SeqCst), 3);
    }
}
