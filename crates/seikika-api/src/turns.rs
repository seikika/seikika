//! Turns for reads that take work, such as filters that callers send, searches, tool panels and pages
//! over the whole catalog. Each keeps a processor busy, so it happens in short slices or off the
//! threads that answer, fewer at once than there are processors. A caller whose reads have taken long
//! leaves one of those places to others. Other reads always find a processor.

use crate::state::AppState;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::{Duration, Instant};
use tokio::runtime::RuntimeFlavor;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinError;

/// How long a read runs before others get a turn.
const SLICE: Duration = Duration::from_millis(5);
/// What one request may use before its caller counts as costly.
const QUICK: Duration = Duration::from_millis(20);
/// For how many entities one request may ask permission before its caller counts as costly.
const ASKED: usize = 1000;
/// How long a caller counts as costly after that.
const COSTLY: Duration = Duration::from_secs(10);
/// How long a request waits for the turn without which it has no answer.
const PATIENCE: Duration = Duration::from_secs(4);
/// How long a request waits for its first turn. In a large portal a page takes seconds.
const FIRST: Duration = Duration::from_secs(10);
/// How many requests of a costly caller may wait. More are refused. Waiting costs little, and
/// programs that share one token send many short reads at once.
const WAITING: usize = 256;

/// A costly caller: until when, and the places their reads share.
struct Lane {
    until: Instant,
    places: Arc<Semaphore>,
    waiting: usize,
}

/// A layer for pages that read as much of the catalog as their caller may see: each turn lasts until
/// the page waits for something. Callers who are not known share one.
pub(crate) async fn page(State(s): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let caller = s.person(req.headers()).await;
    let caller = caller.map_or_else(|_| String::new(), |person| person.user);
    let read = async {
        let turn = s.turns.start(&caller, FIRST).await?;
        turn.whole(next.run(req)).await
    };
    read.await.unwrap_or_else(TooMany::answer)
}

/// The places of one instance.
pub struct Turns {
    places: Arc<Semaphore>,
    costly: Arc<Costly>,
    filtered: AtomicU64,
}

/// The costly callers, and how many places each of them has.
struct Costly(Mutex<HashMap<String, Lane>>, usize);

impl Costly {
    fn add(&self, caller: &str) {
        let mut lanes = self.0.lock().unwrap();
        let now = Instant::now();
        lanes.retain(|_, lane| lane.waiting > 0 || lane.until > now);
        let lane = lanes.entry(caller.to_owned()).or_insert_with(|| Lane {
            until: now,
            places: Arc::new(Semaphore::new(self.1)),
            waiting: 0,
        });
        lane.until = now + COSTLY;
    }
}

impl Default for Turns {
    fn default() -> Self {
        let processors = std::thread::available_parallelism().map_or(1, usize::from);
        Self::new(processors.saturating_sub(1).max(1))
    }
}

/// Too many such reads of this caller wait already, or none of them came to its turn in time.
#[derive(Debug)]
pub struct TooMany;

impl TooMany {
    /// Tells the caller to ask again later.
    pub fn answer(self) -> Response {
        let mut response = crate::routes::problem(
            StatusCode::TOO_MANY_REQUESTS,
            "too-many-filters",
            "your requests take long, and several wait already; send one after another",
        );
        let headers = response.headers_mut();
        headers.insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
        response
    }
}

/// Leaves the queue of a costly caller, also when the client is gone.
struct Waiting<'a>(&'a Turns, &'a str);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        if let Some(lane) = self.0.costly.0.lock().unwrap().get_mut(self.1) {
            lane.waiting = lane.waiting.saturating_sub(1);
        }
    }
}

struct Place {
    /// [`seikika_expr::worked`] when it was taken.
    since: Duration,
    _all: OwnedSemaphorePermit,
    own: Option<OwnedSemaphorePermit>,
}

/// One request's use of the places.
pub struct Turn<'a> {
    turns: &'a Turns,
    caller: &'a str,
    deadline: tokio::time::Instant,
    used: Duration,
    /// Entities whose permission it asked for.
    asked: usize,
    place: Option<Place>,
    /// The caller's own place, kept while permissions are checked.
    own: Option<OwnedSemaphorePermit>,
}

impl Turns {
    fn new(places: usize) -> Self {
        let own = places.saturating_sub(1).max(1);
        Self {
            places: Arc::new(Semaphore::new(places)),
            costly: Arc::new(Costly(Mutex::default(), own)),
            filtered: AtomicU64::new(0),
        }
    }

    /// A filter runs on one more entity.
    pub(crate) fn filter(&self) {
        self.filtered.fetch_add(1, Ordering::Relaxed);
    }

    /// On how many entities filters have run. It tells of entities that a caller may not see, so it
    /// belongs in no answer.
    pub fn filtered(&self) -> u64 {
        self.filtered.load(Ordering::Relaxed)
    }

    /// Wait for the first turn of a request that may take `limit` from then on.
    pub async fn start<'a>(
        &'a self,
        caller: &'a str,
        limit: Duration,
    ) -> Result<Turn<'a>, TooMany> {
        let mut turn = Turn {
            turns: self,
            caller,
            deadline: tokio::time::Instant::now() + FIRST,
            used: Duration::ZERO,
            asked: 0,
            place: None,
            own: None,
        };
        turn.resume().await?;
        turn.deadline = tokio::time::Instant::now() + limit;
        Ok(turn)
    }

    /// The caller's own places, if their reads are costly, and room in their queue.
    fn lane(&self, caller: &str) -> Result<Option<Arc<Semaphore>>, TooMany> {
        let mut costly = self.costly.0.lock().unwrap();
        let Some(lane) = costly.get_mut(caller) else {
            return Ok(None);
        };
        if lane.waiting == 0 && lane.until < Instant::now() {
            costly.remove(caller);
            return Ok(None);
        }
        if lane.waiting >= WAITING {
            return Err(TooMany);
        }
        lane.waiting += 1;
        Ok(Some(lane.places.clone()))
    }

    async fn place(
        &self,
        caller: &str,
        until: tokio::time::Instant,
        mut kept: Option<OwnedSemaphorePermit>,
    ) -> Result<Place, TooMany> {
        let wait = async {
            loop {
                let lane = if kept.is_some() {
                    None
                } else {
                    self.lane(caller)?
                };
                let own = match lane {
                    Some(own) => {
                        let _waiting = Waiting(self, caller);
                        Some(own.acquire_owned().await.expect("never closed"))
                    }
                    None => kept.take(),
                };
                let all = self.places.clone().acquire_owned().await;
                let all = all.expect("never closed");
                // Another request of this caller may have shown meanwhile that theirs are costly.
                if own.is_some() || !self.costly.0.lock().unwrap().contains_key(caller) {
                    return Ok(Place {
                        since: Duration::ZERO,
                        _all: all,
                        own,
                    });
                }
            }
        };
        let place = tokio::time::timeout_at(until, wait).await;
        place.unwrap_or(Err(TooMany))
    }
}

impl Turn<'_> {
    /// Count from here, on the thread that goes on.
    fn begin(&mut self) {
        if let Some(place) = &mut self.place {
            place.since = seikika_expr::worked();
        }
    }

    /// Processor time since the place was taken.
    fn slice(&self) -> Option<Duration> {
        let since = self.place.as_ref()?.since;
        Some(seikika_expr::worked().saturating_sub(since))
    }

    /// Called after each entity, with no other `await` since the last call. Lets others go first now
    /// and then, and says whether there is time for more.
    pub async fn goes_on(&mut self) -> bool {
        let slice = self.slice().unwrap_or(SLICE);
        if slice >= SLICE {
            self.used += slice;
            if self.used > QUICK {
                self.turns.costly.add(self.caller);
            }
            self.place = None;
            tokio::task::yield_now().await;
            self.place = self
                .turns
                .place(self.caller, self.deadline, None)
                .await
                .ok();
            self.begin();
        }
        self.place.is_some() && tokio::time::Instant::now() < self.deadline
    }

    /// Do `work` off the threads that answer. It keeps its place until it ends, also when the client
    /// is gone, so a caller who leaves early gains nothing.
    pub async fn work<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, JoinError> {
        self.used += self.slice().unwrap_or_default();
        let (place, used) = (self.place.take(), self.used);
        let (costly, caller) = (self.turns.costly.clone(), self.caller.to_owned());
        let done = tokio::task::spawn_blocking(move || {
            let began = seikika_expr::worked();
            let out = work();
            let used = used + seikika_expr::worked().saturating_sub(began);
            if used > QUICK {
                costly.add(&caller);
            }
            (out, place, used)
        });
        let (out, place, used) = done.await?;
        (self.place, self.used) = (place, used);
        self.begin();
        Ok(out)
    }

    /// Do all of `read`, which computes long between its waits. Other tasks move to other threads
    /// meanwhile, and while it waits, for the database say, its place is free for others.
    async fn whole<T>(mut self, read: impl Future<Output = T>) -> Result<T, TooMany> {
        // A runtime with one thread has no other to move them to.
        let alone =
            tokio::runtime::Handle::current().runtime_flavor() == RuntimeFlavor::CurrentThread;
        let mut read = std::pin::pin!(read);
        self.begin();
        loop {
            let polled = std::future::poll_fn(|cx| {
                let mut poll = || read.as_mut().poll(cx);
                Poll::Ready(match alone {
                    true => poll(),
                    false => tokio::task::block_in_place(poll),
                })
            });
            let polled = polled.await;
            self.ask(0);
            if self.used > QUICK {
                self.turns.costly.add(self.caller);
            }
            if let Poll::Ready(out) = polled {
                return Ok(out);
            }
            // What `read` waits for wakes this task.
            let mut woken = false;
            std::future::poll_fn(|_| match std::mem::replace(&mut woken, true) {
                true => Poll::Ready(()),
                false => Poll::Pending,
            })
            .await;
            self.resume().await?;
        }
    }

    /// Give the processor's place back while permission for `entities` is asked. Asking is work for
    /// OpenFGA or for a processor, so who asks for many counts as costly and keeps their own place.
    pub fn ask(&mut self, entities: usize) {
        self.asked += entities;
        if self.asked > ASKED {
            self.turns.costly.add(self.caller);
        }
        self.used += self.slice().unwrap_or_default();
        self.own = self.place.take().and_then(|place| place.own);
    }

    /// Whether its time is up.
    pub fn is_over(&self) -> bool {
        tokio::time::Instant::now() >= self.deadline
    }

    /// Wait for a place again after [`Turn::ask`], even if the time is up: a page has to get
    /// somewhere.
    pub async fn resume(&mut self) -> Result<(), TooMany> {
        let until = self.deadline.max(tokio::time::Instant::now() + PATIENCE);
        self.place = Some(
            self.turns
                .place(self.caller, until, self.own.take())
                .await?,
        );
        self.begin();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(time: Duration) {
        let began = seikika_expr::worked();
        while seikika_expr::worked() - began < time {
            std::hint::spin_loop();
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn waiting_for_a_processor_is_not_work() {
        let turns = Turns::new(1);
        let mut turn = turns.start("ann", 10 * LIMIT).await.unwrap();
        for _ in 0..5 {
            std::thread::sleep(QUICK);
            assert!(turn.goes_on().await);
        }
        assert!(turns.costly.0.lock().unwrap().is_empty());
    }

    const LIMIT: Duration = Duration::from_millis(300);

    #[tokio::test]
    async fn quick_filters_of_one_caller_run_side_by_side() {
        let turns = Turns::new(2);
        let one = turns.start("ann", LIMIT).await.unwrap();
        let two = turns.start("ann", LIMIT).await.unwrap();
        assert!(one.place.is_some() && two.place.is_some());
    }

    #[tokio::test]
    async fn a_costly_caller_leaves_a_place_for_others() {
        let turns = Turns::new(2);
        let mut slow = turns.start("ann", LIMIT).await.unwrap();
        work(QUICK + SLICE);
        assert!(slow.goes_on().await);
        // Ann's next request waits for her first one, and Bob's does not.
        let next = tokio::time::timeout(LIMIT / 3, turns.start("ann", LIMIT)).await;
        assert!(next.is_err());
        turns.start("bob", LIMIT).await.unwrap();
        drop(slow);
        turns.start("ann", LIMIT).await.unwrap();
    }

    #[tokio::test]
    async fn a_costly_caller_leaves_one_of_many_places() {
        let turns = Turns::new(3);
        turns.costly.add("ann");
        let _one = turns.start("ann", LIMIT).await.unwrap();
        let _two = turns.start("ann", LIMIT).await.unwrap();
        let next = tokio::time::timeout(LIMIT / 3, turns.start("ann", LIMIT)).await;
        assert!(next.is_err());
        turns.start("bob", LIMIT).await.unwrap();
    }

    #[tokio::test]
    async fn asking_for_many_permissions_is_costly_and_done_one_request_at_a_time() {
        let turns = Turns::new(2);
        let mut slow = turns.start("ann", LIMIT).await.unwrap();
        slow.ask(ASKED + 1);
        slow.resume().await.unwrap();
        slow.ask(1);
        // The processors are free meanwhile, and Ann's own place is not.
        assert_eq!(turns.places.available_permits(), 2);
        let next = tokio::time::timeout(LIMIT / 3, turns.start("ann", LIMIT)).await;
        assert!(next.is_err());
        turns.start("bob", LIMIT).await.unwrap();
        slow.resume().await.unwrap();
    }

    #[tokio::test]
    async fn a_queue_that_is_full_refuses_and_empties_when_clients_leave() {
        let turns = Turns::new(1);
        turns.costly.add("ann");
        let first = turns.start("ann", LIMIT).await.unwrap();
        let mut waiting: Vec<_> = (0..WAITING)
            .map(|_| Box::pin(turns.start("ann", LIMIT)))
            .collect();
        for start in &mut waiting {
            assert!(futures_util::poll!(start.as_mut()).is_pending());
        }
        assert!(turns.start("ann", LIMIT).await.is_err());
        drop(waiting);
        assert_eq!(turns.costly.0.lock().unwrap()["ann"].waiting, 0);
        drop(first);
        turns.start("ann", LIMIT).await.unwrap();
    }

    #[tokio::test]
    async fn work_whose_client_left_keeps_its_place_and_counts() {
        let turns = Turns::new(1);
        let (go, wait) = std::sync::mpsc::channel();
        let mut turn = turns.start("ann", LIMIT).await.unwrap();
        let mut long = Box::pin(turn.work(move || {
            wait.recv().unwrap();
            work(QUICK + SLICE);
        }));
        assert!(futures_util::poll!(long.as_mut()).is_pending());
        drop(long);
        drop(turn);
        assert_eq!(turns.places.available_permits(), 0);
        go.send(()).unwrap();
        turns.start("bob", 10 * LIMIT).await.unwrap();
        assert!(turns.costly.0.lock().unwrap().contains_key("ann"));
    }

    /// The runtime has one thread, so the other task runs only if the page gives that up.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_page_that_computes_leaves_other_tasks_a_thread() {
        tokio::task_local!(static REQUEST: u8);
        let page = async {
            let turns = Turns::new(1);
            let turn = turns.start("ann", LIMIT).await.unwrap();
            let (answered, answer) = std::sync::mpsc::channel();
            let request = turn.whole(async move {
                tokio::task::yield_now().await;
                tokio::spawn(async move { answered.send(()).unwrap() });
                work(QUICK + SLICE);
                (
                    answer.recv_timeout(10 * LIMIT).is_ok(),
                    REQUEST.with(|r| *r),
                )
            });
            let seen = request.await.unwrap();
            assert!(turns.costly.0.lock().unwrap().contains_key("ann"));
            assert_eq!(turns.places.available_permits(), 1);
            seen
        };
        let page = tokio::spawn(REQUEST.scope(7, page));
        assert_eq!(page.await.unwrap(), (true, 7));
    }

    #[tokio::test]
    async fn a_page_that_waits_leaves_its_place_to_others() {
        let turns = Turns::new(1);
        turns.costly.add("ann");
        let (go, wait) = tokio::sync::oneshot::channel();
        let turn = turns.start("ann", LIMIT).await.unwrap();
        let mut page = Box::pin(turn.whole(async { wait.await.unwrap() }));
        assert!(futures_util::poll!(page.as_mut()).is_pending());
        let other = turns.start("bob", LIMIT).await.unwrap();
        // Ann's next one still waits for this one.
        let next = tokio::time::timeout(LIMIT / 3, turns.start("ann", LIMIT)).await;
        assert!(next.is_err());
        go.send(7).unwrap();
        assert!(futures_util::poll!(page.as_mut()).is_pending());
        drop(other);
        assert_eq!(page.await.unwrap(), 7);
        turns.start("ann", LIMIT).await.unwrap();
    }

    #[tokio::test]
    async fn a_page_ends_with_its_time() {
        let turns = Turns::new(1);
        let mut turn = turns.start("ann", LIMIT).await.unwrap();
        let began = Instant::now();
        while turn.goes_on().await {
            work(Duration::from_millis(1));
        }
        assert!(began.elapsed() < 2 * LIMIT);
    }
}
