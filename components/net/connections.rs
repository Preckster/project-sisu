// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bound on open connections.
//!
//! A connection takes a [`Place`] where its socket is made (the door) and keeps it as long as the
//! socket lives ([`Counted`]), so idle ones count too. There is a bound for all of them and a
//! smaller one for those of one site. A connection that finds no place waits, and while something
//! waits, idle connections are closed, the oldest first.
//!
//! hyper keeps the idle connections and has no call to close one. So a connection is closed from
//! below: its next read says that the other end closed, and hyper drops it. Which connections are
//! idle is followed here: [`track`] marks the one that a request is put on until the body of the
//! response has been read or dropped.

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::io::{self, IoSlice};
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use futures::task::AtomicWaker;
use hyper::Response;
use hyper::body::{Body, Bytes, Frame, Incoming, SizeHint};
use hyper_util::client::legacy::connect::{CaptureConnection, Connected, Connection};
use net_traits::pub_domains::reg_suffix;
use parking_lot::Mutex;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::oneshot;

/// The most connections at once, where the system sets no lower limit. Chrome's limit for one of
/// its pools is the same.
const MOST_CONNECTIONS: usize = 256;

/// A connection is not closed until it has been idle for this long: hyper may just be handing it
/// to a request that waited for it.
const LEAST_IDLE: Duration = Duration::from_millis(250);

/// How often a waiting connection looks again for one that has become idle.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// The bound for a process that may have `descriptors` open, or `None` where the system names no
/// such number (Windows, whose sockets are limited by far more than this).
///
/// An eighth: idle connections are the first process's own descriptors, and it keeps a quarter of
/// its limit for those (the other three quarters are the budget of the content processes, #532).
fn most_for(descriptors: Option<u64>) -> usize {
    descriptors.map_or(MOST_CONNECTIONS, |descriptors| {
        usize::try_from(descriptors / 8)
            .unwrap_or(MOST_CONNECTIONS)
            .clamp(16, MOST_CONNECTIONS)
    })
}

#[cfg(unix)]
#[expect(unsafe_code)]
fn descriptor_limit() -> Option<u64> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` only writes to the structure that it is given.
    let result = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    #[allow(clippy::unnecessary_cast)] // `rlim_t` is not `u64` on every Unix.
    let current = limit.rlim_cur as u64;
    (result == 0).then_some(current)
}

#[cfg(not(unix))]
fn descriptor_limit() -> Option<u64> {
    None
}

/// What the connections of one destination count under: the registrable domain of a name, so that
/// ever new names of one domain are one site, or else the address.
pub(crate) fn site_of(host: &str) -> Arc<str> {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let address = host.trim_start_matches('[').trim_end_matches(']');
    if address.parse::<IpAddr>().is_ok() {
        return address.into();
    }
    reg_suffix(&host).into()
}

/// The count of the open connections and the queue of those that wait.
pub struct ConnectionLimits {
    total: usize,
    per_site: usize,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    next_id: u64,
    open: HashMap<u64, Open>,
    waiting: VecDeque<Waiting>,
}

struct Open {
    site: Arc<str>,
    closer: Arc<Closer>,
    /// Since when no request is on it. `None` while it is being set up, and for good for a
    /// connection that never says that it is (WebSocket): neither is ever closed from here.
    idle_since: Option<Instant>,
    requests: usize,
}

struct Waiting {
    id: u64,
    site: Arc<str>,
    admitted: oneshot::Sender<()>,
}

/// Tells a connection to end.
#[derive(Default)]
struct Closer {
    closing: AtomicBool,
    reader: AtomicWaker,
}

impl Closer {
    fn is_closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        self.reader.wake();
    }
}

impl State {
    fn open_for(&self, site: &str) -> usize {
        self.open
            .values()
            .filter(|open| *open.site == *site)
            .count()
    }

    /// The idle connection that has been idle the longest, of one site or of all.
    fn oldest_idle(&self, site: Option<&str>) -> Option<u64> {
        self.open
            .iter()
            .filter(|(_, open)| {
                open.requests == 0 &&
                    !open.closer.is_closing() &&
                    site.is_none_or(|site| *open.site == *site)
            })
            .filter_map(|(id, open)| Some((open.idle_since?, *id)))
            .filter(|(since, _)| since.elapsed() >= LEAST_IDLE)
            .min()
            .map(|(_, id)| id)
    }
}

impl ConnectionLimits {
    /// `total` connections at once, `per_site` of them for one site.
    pub fn new(total: usize, per_site: usize) -> Arc<Self> {
        Arc::new(Self {
            total,
            per_site,
            state: Default::default(),
        })
    }

    /// The bounds of this process, which all its connections share.
    pub(crate) fn of_the_process() -> Arc<Self> {
        // Made at the first use, when the process has raised its limit on descriptors.
        static LIMITS: LazyLock<Arc<ConnectionLimits>> = LazyLock::new(|| {
            let total = most_for(descriptor_limit());
            // A quarter, so that one site alone cannot keep the others out.
            ConnectionLimits::new(total, total / 4)
        });
        LIMITS.clone()
    }

    /// The number of connections that have a place now.
    pub fn open(&self) -> usize {
        self.state.lock().open.len()
    }

    /// Give places to those that wait, in the order they came. One that waits only for its own
    /// site's share does not hold back the others.
    fn admit(&self, state: &mut State) {
        let mut index = 0;
        while index < state.waiting.len() && state.open.len() < self.total {
            if state.open_for(&state.waiting[index].site) >= self.per_site {
                index += 1;
                continue;
            }
            let Some(waiting) = state.waiting.remove(index) else {
                break;
            };
            state.open.insert(
                waiting.id,
                Open {
                    site: waiting.site,
                    closer: Default::default(),
                    idle_since: None,
                    requests: 0,
                },
            );
            // Fails if the wait was given up; its `Queued` then gives the place back.
            let _ = waiting.admitted.send(());
        }
    }

    /// Close as many idle connections as those that wait need, counting those that are closing
    /// already.
    fn reclaim(&self, state: &mut State) {
        let closing = |state: &State, site: Option<&str>| {
            state
                .open
                .values()
                .filter(|open| {
                    open.closer.is_closing() && site.is_none_or(|site| *open.site == *site)
                })
                .count()
        };
        let mut free = (self.total + closing(state, None)).saturating_sub(state.open.len());
        // What is free for each site that waits, as the waiting ones before have left it.
        let mut free_for_site = HashMap::<Arc<str>, usize>::new();
        for index in 0..state.waiting.len() {
            let site = state.waiting[index].site.clone();
            let mut of_site = free_for_site.get(&site).copied().unwrap_or_else(|| {
                (self.per_site + closing(state, Some(&site))).saturating_sub(state.open_for(&site))
            });
            if of_site == 0 {
                let Some(id) = state.oldest_idle(Some(&site)) else {
                    continue;
                };
                state.open[&id].closer.close();
                of_site += 1;
                free += 1;
            }
            if free == 0 {
                let Some(id) = state.oldest_idle(None) else {
                    continue;
                };
                state.open[&id].closer.close();
                free += 1;
            }
            free -= 1;
            free_for_site.insert(site, of_site - 1);
        }
    }

    /// Wait for a place for a connection to `site`. Dropping the future gives up the wait.
    pub(crate) async fn place(self: Arc<Self>, site: Arc<str>) -> Place {
        let (admitted, mut wait) = oneshot::channel();
        let id = {
            let mut state = self.state.lock();
            state.next_id += 1;
            let id = state.next_id;
            state.waiting.push_back(Waiting { id, site, admitted });
            self.admit(&mut state);
            self.reclaim(&mut state);
            id
        };
        let mut queued = Queued {
            limits: self.clone(),
            id,
            taken: false,
        };
        loop {
            tokio::select! {
                _ = &mut wait => break,
                () = tokio::time::sleep(LOOK_AGAIN) => self.reclaim(&mut self.state.lock()),
            }
        }
        queued.taken = true;
        let closer = self.state.lock().open[&id].closer.clone();
        Place {
            limits: self,
            id,
            closer,
        }
    }

    fn give_back(&self, id: u64) {
        let mut state = self.state.lock();
        state.waiting.retain(|waiting| waiting.id != id);
        state.open.remove(&id);
        self.admit(&mut state);
    }
}

/// A wait for a place, which leaves the queue if it is dropped.
struct Queued {
    limits: Arc<ConnectionLimits>,
    id: u64,
    taken: bool,
}

impl Drop for Queued {
    fn drop(&mut self) {
        if !self.taken {
            self.limits.give_back(self.id);
        }
    }
}

/// One of the open connections that the bound allows.
pub(crate) struct Place {
    limits: Arc<ConnectionLimits>,
    id: u64,
    closer: Arc<Closer>,
}

impl Place {
    pub(crate) fn handle(&self) -> ConnectionHandle {
        ConnectionHandle {
            limits: self.limits.clone(),
            id: self.id,
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.limits.give_back(self.id);
    }
}

/// Names a connection without keeping it open. hyper carries it with the connection.
#[derive(Clone)]
pub(crate) struct ConnectionHandle {
    limits: Arc<ConnectionLimits>,
    id: u64,
}

impl ConnectionHandle {
    /// The connection is set up: from now on it is idle when no request is on it.
    pub(crate) fn established(&self) {
        if let Some(open) = self.limits.state.lock().open.get_mut(&self.id) {
            open.idle_since.get_or_insert_with(Instant::now);
        }
    }

    pub(crate) fn begin_request(&self) -> RequestOn {
        if let Some(open) = self.limits.state.lock().open.get_mut(&self.id) {
            open.requests += 1;
        }
        RequestOn(self.clone())
    }
}

/// A request is on a connection while this lives.
pub(crate) struct RequestOn(ConnectionHandle);

impl Drop for RequestOn {
    fn drop(&mut self) {
        let handle = &self.0;
        if let Some(open) = handle.limits.state.lock().open.get_mut(&handle.id) {
            open.requests -= 1;
            open.idle_since = Some(Instant::now());
        }
    }
}

/// The body of a response, which keeps its connection marked as in use until it ends.
pub(crate) struct TrackedBody {
    body: Incoming,
    request: Option<RequestOn>,
}

impl Body for TrackedBody {
    type Data = Bytes;
    type Error = hyper::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, hyper::Error>>> {
        let frame = Pin::new(&mut self.body).poll_frame(cx);
        if matches!(frame, Poll::Ready(None | Some(Err(_)))) || self.body.is_end_stream() {
            self.request = None;
        }
        frame
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

/// Follow which connection a request of hyper-util's client is on. `captured` is that request's
/// [`hyper_util::client::legacy::connect::capture_connection`].
pub(crate) async fn track<E>(
    response: impl Future<Output = Result<Response<Incoming>, E>>,
    captured: CaptureConnection,
) -> Result<Response<TrackedBody>, E> {
    let mut response = std::pin::pin!(response);
    let mut on: Option<(u64, RequestOn)> = None;
    let response = std::future::poll_fn(|cx| {
        let polled = response.as_mut().poll(cx);
        // hyper-util names the connection before it puts the request on it, in the same poll. It
        // names another one if it has to try again.
        let mut extras = http::Extensions::new();
        if let Some(connected) = captured.connection_metadata().as_ref() {
            connected.get_extras(&mut extras);
        }
        if let Some(handle) = extras.get::<ConnectionHandle>() {
            if on.as_ref().is_none_or(|(id, _)| *id != handle.id) {
                on = Some((handle.id, handle.begin_request()));
            }
        }
        polled
    })
    .await?;
    Ok(response.map(|body| TrackedBody {
        request: on
            .map(|(_, request)| request)
            .filter(|_| !body.is_end_stream()),
        body,
    }))
}

/// A stream that holds a place for as long as it is open.
pub struct Counted<T> {
    stream: T,
    place: Place,
}

impl<T> Counted<T> {
    pub(crate) fn new(stream: T, place: Place) -> Self {
        Self { stream, place }
    }

    pub(crate) fn handle(&self) -> ConnectionHandle {
        self.place.handle()
    }
}

impl<T: Connection> Connection for Counted<T> {
    fn connected(&self) -> Connected {
        self.stream.connected()
    }
}

fn closed_here() -> io::Error {
    io::Error::new(
        io::ErrorKind::BrokenPipe,
        "an idle connection was closed to make room",
    )
}

impl<T: AsyncRead + Unpin> AsyncRead for Counted<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        // Registered first, so that no call to close is lost.
        self.place.closer.reader.register(cx.waker());
        if self.place.closer.is_closing() {
            // Nothing read: the end of the stream.
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Counted<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        if self.place.closer.is_closing() {
            return Poll::Ready(Err(closed_here()));
        }
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        if self.place.closer.is_closing() {
            return Poll::Ready(Err(closed_here()));
        }
        Pin::new(&mut self.stream).poll_write_vectored(cx, bufs)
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

    fn run(test: impl Future<Output = ()>) {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(test);
    }

    async fn place(limits: &Arc<ConnectionLimits>, site: &str) -> Option<Place> {
        let wait = limits.clone().place(site.into());
        tokio::time::timeout(Duration::from_millis(600), wait)
            .await
            .ok()
    }

    #[test]
    fn the_bound_follows_the_limit_on_descriptors() {
        assert_eq!(most_for(None), 256);
        assert_eq!(most_for(Some(8192)), 256);
        assert_eq!(most_for(Some(u64::MAX)), 256);
        assert_eq!(most_for(Some(1024)), 128);
        assert_eq!(most_for(Some(64)), 16);
    }

    #[test]
    fn names_of_one_domain_are_one_site() {
        assert_eq!(site_of("a.example.com"), site_of("B.Example.com."));
        assert_ne!(site_of("example.com"), site_of("example.org"));
        assert_ne!(site_of("one.co.uk"), site_of("two.co.uk"));
        assert_ne!(site_of("127.0.0.1"), site_of("10.0.0.1"));
        assert_eq!(&*site_of("[::1]"), "::1");
    }

    #[test]
    fn a_site_leaves_room_and_its_wait_holds_nobody_back() {
        run(async {
            let limits = ConnectionLimits::new(3, 2);
            let _first = place(&limits, "a").await.unwrap();
            let second = place(&limits, "a").await.unwrap();
            let waiting = tokio::spawn(limits.clone().place("a".into()));
            tokio::task::yield_now().await;
            let _other = place(&limits, "b").await.unwrap();
            assert_eq!(limits.open(), 3);
            assert!(!waiting.is_finished());
            drop(second);
            waiting.await.unwrap();
        });
    }

    #[test]
    fn the_oldest_idle_connection_is_closed_first_and_only_it() {
        run(async {
            let limits = ConnectionLimits::new(3, 3);
            let busy = place(&limits, "a").await.unwrap();
            let older = place(&limits, "b").await.unwrap();
            let newer = place(&limits, "c").await.unwrap();
            busy.handle().established();
            let _request = busy.handle().begin_request();
            older.handle().established();
            tokio::time::sleep(Duration::from_millis(5)).await;
            newer.handle().established();
            let waiting = tokio::spawn(limits.clone().place("d".into()));
            tokio::time::sleep(Duration::from_millis(600)).await;
            assert!(older.closer.is_closing());
            assert!(!newer.closer.is_closing());
            assert!(!busy.closer.is_closing());
            assert!(!waiting.is_finished(), "the place is still taken");
            drop(older);
            waiting.await.unwrap();
        });
    }

    #[test]
    fn a_full_site_closes_its_own_idle_connection() {
        run(async {
            let limits = ConnectionLimits::new(10, 1);
            let other = place(&limits, "b").await.unwrap();
            other.handle().established();
            tokio::time::sleep(Duration::from_millis(5)).await;
            let own = place(&limits, "a").await.unwrap();
            own.handle().established();
            assert!(place(&limits, "a").await.is_none());
            assert!(own.closer.is_closing());
            assert!(!other.closer.is_closing());
        });
    }

    #[test]
    fn a_connection_in_setup_and_one_just_used_are_left_alone() {
        run(async {
            let limits = ConnectionLimits::new(2, 2);
            let in_setup = place(&limits, "a").await.unwrap();
            let used = place(&limits, "b").await.unwrap();
            used.handle().established();
            tokio::time::sleep(LEAST_IDLE).await;
            // The idle time counts from the end of the last request.
            drop(used.handle().begin_request());
            let wait = limits.clone().place("c".into());
            assert!(
                tokio::time::timeout(Duration::from_millis(50), wait)
                    .await
                    .is_err()
            );
            assert!(!used.closer.is_closing());
            assert!(!in_setup.closer.is_closing());
        });
    }

    #[test]
    fn a_wait_that_is_given_up_leaves_no_trace() {
        run(async {
            let limits = ConnectionLimits::new(1, 1);
            let first = place(&limits, "a").await.unwrap();
            assert!(place(&limits, "b").await.is_none());
            assert!(limits.state.lock().waiting.is_empty());

            // Admitted, and given up before it saw that.
            let mut wait = Box::pin(limits.clone().place("b".into()));
            let first_poll = std::future::poll_fn(|cx| Poll::Ready(wait.as_mut().poll(cx)));
            assert!(first_poll.await.is_pending());
            drop(first);
            assert_eq!(limits.open(), 1);
            drop(wait);
            assert_eq!(limits.open(), 0);
        });
    }
}
