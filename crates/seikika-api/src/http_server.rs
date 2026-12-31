//! The connections behind the routes: how long a client may hold one, and how they end when the
//! instance stops. `axum::serve` waits for a slow client without limit.

use crate::state::AppState;
use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;
use hyper::body::Incoming;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Sleep;
use tower::Service;
use tower_http::timeout::TimeoutBody;

/// How long a client may take to send a request's headers once it has begun.
const HEADERS: Duration = Duration::from_secs(30);
/// How long a connection may wait for its next request. Longer than load balancers keep an idle
/// connection (Google's 10 minutes is the longest default), so they close it and never send a
/// request on one that is closing here.
const IDLE: Duration = Duration::from_secs(11 * 60);
/// How long to wait when no connection can be accepted, as when no file descriptor is left.
const ACCEPT_AGAIN: Duration = Duration::from_millis(100);
/// How long the last connections have to read a request that has arrived.
const READ_ARRIVED: Duration = Duration::from_millis(100);

/// How long a request's body may pause.
const BODY_PAUSE: Duration = Duration::from_secs(30);
/// How long a client may take none of an answer that waits for it.
const UNREAD: Duration = Duration::from_secs(60);

/// Gives up on a body that stops arriving, and tells clients of an instance that is stopping to
/// send their next request on a new connection, which a load balancer opens elsewhere.
pub(crate) async fn layer(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let body = |body| Body::new(Box::pin(TimeoutBody::new(BODY_PAUSE, body)));
    let mut answer = next.run(request.map(body)).await;
    if state.control.draining() {
        let close = HeaderValue::from_static("close");
        answer.headers_mut().insert(header::CONNECTION, close);
    }
    answer
}

/// Serve `router` until `stop` resolves, then answer the requests that have arrived. No new
/// connection is taken meanwhile, and each open one closes after its answer.
pub(crate) async fn serve(
    listener: TcpListener,
    router: Router,
    stop: impl Future<Output = ()>,
) -> io::Result<()> {
    let mut http = hyper::server::conn::http1::Builder::new();
    http.timer(TokioTimer::new()).header_read_timeout(IDLE);
    let graceful = GracefulShutdown::new();
    let serve = |stream: TcpStream, peer: SocketAddr| {
        let _ = stream.set_nodelay(true);
        let answering = Arc::new(AtomicBool::new(false));
        let io = TokioIo::new(Connection::new(stream, answering.clone()));
        let router = router.clone();
        let service = hyper::service::service_fn(move |mut request: hyper::Request<Incoming>| {
            let peer = crate::audit::Peer(peer.ip().to_canonical());
            request.extensions_mut().insert(peer);
            answering.store(true, Ordering::Relaxed);
            let (answer, answering) = (router.clone().call(request), answering.clone());
            async move {
                let answer = answer.await;
                answering.store(false, Ordering::Relaxed);
                answer
            }
        });
        let conn = graceful.watch(http.serve_connection(io, service));
        tokio::spawn(async move {
            if let Err(error) = conn.await {
                tracing::debug!(%error, "a connection ended early");
            }
        });
    };
    tokio::pin!(stop);
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, peer)) => serve(stream, peer),
                Err(error) => {
                    tracing::warn!(%error, "could not accept a connection");
                    tokio::time::sleep(ACCEPT_AGAIN).await;
                }
            },
            () = &mut stop => break,
        }
    }
    // A client may have connected and sent its request before the listener closes.
    while let Some(Ok((stream, peer))) = futures_util::FutureExt::now_or_never(listener.accept()) {
        serve(stream, peer);
    }
    drop(listener);
    // Closing a connection whose request has arrived but has not been read would lose it.
    tokio::time::sleep(READ_ARRIVED).await;
    graceful.shutdown().await;
    Ok(())
}

/// A client's connection. A request's headers have [`HEADERS`] to arrive from their first byte.
/// Hyper has one limit for that and for the wait before it, and those need different ones.
struct Connection {
    stream: TcpStream,
    /// Whether a request is being answered: what arrives meanwhile is its body.
    answering: Arc<AtomicBool>,
    /// Runs from the first byte of a request's headers.
    headers: Option<Pin<Box<Sleep>>>,
    /// Runs while the client takes nothing of what is written to it.
    unread: Option<Pin<Box<Sleep>>>,
}

impl Connection {
    fn new(stream: TcpStream, answering: Arc<AtomicBool>) -> Self {
        Self {
            stream,
            answering,
            headers: None,
            unread: None,
        }
    }

    /// `written`, or an error when the client has taken nothing for [`UNREAD`].
    fn taken(
        &mut self,
        cx: &mut Context<'_>,
        written: Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        if written.is_ready() {
            self.unread = None;
            return written;
        }
        let begin = || Box::pin(tokio::time::sleep(UNREAD));
        let limit = self.unread.get_or_insert_with(begin);
        limit
            .as_mut()
            .poll(cx)
            .map(|()| Err(io::ErrorKind::TimedOut.into()))
    }
}

impl AsyncRead for Connection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.answering.load(Ordering::Relaxed) {
            self.headers = None;
        }
        let before = buf.filled().len();
        let read = Pin::new(&mut self.stream).poll_read(cx, buf);
        match read {
            Poll::Ready(Ok(())) if buf.filled().len() > before => {
                if !self.answering.load(Ordering::Relaxed) && self.headers.is_none() {
                    self.headers = Some(Box::pin(tokio::time::sleep(HEADERS)));
                }
                read
            }
            Poll::Ready(_) => read,
            Poll::Pending => {
                let limit = self.headers.as_mut().map(|limit| limit.as_mut().poll(cx));
                match limit {
                    Some(Poll::Ready(())) => Poll::Ready(Err(io::ErrorKind::TimedOut.into())),
                    _ => Poll::Pending,
                }
            }
        }
    }
}

impl AsyncWrite for Connection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        // An answer ends the wait for its request, however it was made.
        self.headers = None;
        let written = Pin::new(&mut self.stream).poll_write(cx, buf);
        self.taken(cx, written)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        self.headers = None;
        let written = Pin::new(&mut self.stream).poll_write_vectored(cx, bufs);
        self.taken(cx, written)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Bytes;
    use axum::routing::{get, post};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::{Notify, oneshot};

    /// A server whose `/slow` answers once told to, and how to stop it.
    async fn server() -> (
        SocketAddr,
        Arc<Notify>,
        oneshot::Sender<()>,
        tokio::task::JoinHandle<()>,
    ) {
        let go = Arc::new(Notify::new());
        let told = go.clone();
        let router = Router::new()
            .route("/fast", get(|| async { "fast" }))
            .route("/echo", post(|body: Bytes| async { body }))
            .route("/long", get(|| async { vec![b' '; 16 << 20] }))
            .route(
                "/slow",
                get(move || async move {
                    told.notified().await;
                    "slow"
                }),
            );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = tokio::spawn(async move {
            let stop = async { stopped.await.unwrap_or(()) };
            serve(listener, router, stop).await.unwrap();
        });
        (address, go, stop, serving)
    }

    async fn send(address: SocketAddr, text: &str) -> TcpStream {
        let mut client = TcpStream::connect(address).await.unwrap();
        client.write_all(text.as_bytes()).await.unwrap();
        client
    }

    async fn answer(client: &mut TcpStream) -> String {
        let mut buf = [0; 4096];
        let n = client.read(&mut buf).await.unwrap_or(0);
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }

    /// Let everything that is ready run, then move the clock.
    async fn after(time: Duration) {
        // Real sockets need real time, which a paused clock does not wait for.
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(1));
            tokio::task::yield_now().await;
        }
        tokio::time::pause();
        tokio::time::advance(time).await;
        tokio::time::resume();
    }

    #[tokio::test]
    async fn requests_that_arrived_are_answered_before_the_server_ends() {
        let (address, go, stop, serving) = server().await;
        let request = "GET /slow HTTP/1.1\r\nhost: x\r\n\r\n";
        let mut waiting = send(address, request).await;
        after(Duration::ZERO).await;
        // This one has connected, and perhaps not been accepted yet.
        let mut late = send(address, "GET /fast HTTP/1.1\r\nhost: x\r\n\r\n").await;
        stop.send(()).unwrap();
        assert!(answer(&mut late).await.ends_with("fast"));
        assert!(!serving.is_finished());
        assert!(TcpStream::connect(address).await.is_err(), "takes no more");
        go.notify_one();
        let slow = answer(&mut waiting).await;
        assert!(slow.ends_with("slow"), "{slow}");
        assert_eq!(answer(&mut waiting).await, "", "closes after its answer");
        serving.await.unwrap();
    }

    #[tokio::test]
    async fn a_client_that_never_finishes_its_headers_is_let_go() {
        let (address, _go, _stop, _serving) = server().await;
        let mut partial = send(address, "GET /fast HTTP/1.1\r\nhost: x\r\n").await;
        after(HEADERS + Duration::from_secs(1)).await;
        let read = tokio::time::timeout(Duration::from_secs(5), partial.read(&mut [0; 8])).await;
        assert!(matches!(read, Ok(Ok(0) | Err(_))), "{read:?}");
    }

    #[tokio::test]
    async fn an_idle_connection_and_a_slow_answer_outlast_the_limit_for_headers() {
        let (address, go, _stop, _serving) = server().await;
        let fast = "GET /fast HTTP/1.1\r\nhost: x\r\n\r\n";
        let mut client = send(address, fast).await;
        assert!(answer(&mut client).await.ends_with("fast"));
        after(HEADERS * 10).await;
        let slow = "GET /slow HTTP/1.1\r\nhost: x\r\n\r\n";
        client.write_all(slow.as_bytes()).await.unwrap();
        after(HEADERS * 2).await;
        go.notify_one();
        assert!(answer(&mut client).await.ends_with("slow"));
        after(HEADERS * 2).await;
        client.write_all(fast.as_bytes()).await.unwrap();
        assert!(answer(&mut client).await.ends_with("fast"));
    }

    #[tokio::test]
    async fn a_client_that_takes_nothing_of_its_answer_is_let_go() {
        let (address, _go, _stop, _serving) = server().await;
        let long = "GET /long HTTP/1.1\r\nhost: x\r\n\r\n";
        for (pause, whole) in [(UNREAD / 2, true), (UNREAD * 2, false)] {
            let mut client = send(address, long).await;
            after(pause).await;
            after(Duration::ZERO).await;
            let mut taken = Vec::new();
            let read = client.read_to_end(&mut taken);
            let ended = tokio::time::timeout(Duration::from_secs(5), read).await;
            assert_eq!(taken.len() > 16 << 20, whole, "{}", taken.len());
            // The first connection waits for its next request.
            assert_eq!(ended.is_err(), whole);
        }
    }

    #[tokio::test]
    async fn a_body_may_take_longer_than_headers() {
        let (address, _go, _stop, _serving) = server().await;
        let head = "POST /echo HTTP/1.1\r\nhost: x\r\ncontent-length: 4\r\n\r\nab";
        let mut client = send(address, head).await;
        after(HEADERS + Duration::from_secs(1)).await;
        client.write_all(b"cd").await.unwrap();
        assert!(answer(&mut client).await.ends_with("abcd"));
    }
}
