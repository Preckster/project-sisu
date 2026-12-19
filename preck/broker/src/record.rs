// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the first process knows about one content process: which sites it holds, whether it holds
//! a `file:` page, when its user last did something to it, and which storage bottles it was given.
//!
//! The constellation fills the record in (`hold_url` when it puts a page into the process, and
//! `note_user_action` when it forwards an input event to it). The rules read it, on the thread of
//! the channel that a message came in on, and so there is a lock: the record is shared between the
//! constellation's thread and the gates of the process.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use net_traits::CoreResourceMsg;
use net_traits::pub_domains::{reg_suffix, registered_domain_name};
use net_traits::request::RequestId;
use servo_base::generic_channel::GenericSender;
use servo_base::id::{
    BrowsingContextId, CookieStoreId, HistoryStateId, PainterId, PipelineId, PipelineNamespaceId,
    ScriptEventLoopId, WebViewId,
};
use servo_url::{Host, ImmutableOrigin, ServoUrl};
use storage_traits::client_storage::ClientStorageThreadMessage;
use uuid::Uuid;

use crate::ids::{COOKIE_LISTENERS, HISTORY_STATES, Owner};

/// How long after an input event of the user a content process may still read the clipboard. The
/// HTML standard's "transient activation" is of this order, and so is what the browsers use.
pub const USER_ACTION_WINDOW: Duration = Duration::from_secs(5);

/// The most refusals that a process has written to standard error. The count goes on; a process
/// that asks for what it may not, in a loop, must not fill the log of the first process.
pub const MOST_REFUSALS_LOGGED: usize = 100;

/// The most refusals that a record keeps, for the tests and for a report.
const MOST_REFUSALS_KEPT: usize = 200;

/// How many names a record keeps: the pages that the constellation has put into the process and
/// that have not been fetched yet. A page is named when the constellation puts it into the
/// process, and fetched at once, and the name is then used up; the oldest is forgotten first.
const MOST_NAMED_PAGES: usize = 1024;

/// How many answers of the network a record keeps that have not been followed yet. A redirect is
/// followed at once, and the answer is then used up; the oldest is forgotten first. A process
/// cannot make the network answer more than it was given names for, so this is not a way to
/// fill the record.
const MOST_UNFOLLOWED_ANSWERS: usize = 256;

/// How many closed pipelines a record still remembers. A message of a process can name a
/// pipeline that the constellation has just closed (the process has not heard yet): that is not
/// speaking for another's page, and must not be refused. The oldest is forgotten first.
const MOST_RELEASED_PIPELINES: usize = 1024;

/// How many allowed copies of session storage a record remembers (check 22). A window that a page
/// opens is allowed one, and the page asks for it at once, unless it opens the window without an
/// opener, which asks for none: those stay until newer ones push them out. The constellation
/// makes them, so this is not a way to fill the record.
const MOST_SESSION_COPIES: usize = 1024;

/// How many addresses of answers a record remembers for one pipeline.
const MOST_ANSWERED_PER_PIPELINE: usize = 64;

/// How many addresses of its own history entries a record remembers for one pipeline.
const MOST_PUSHED_PER_PIPELINE: usize = 64;

/// How many numbers a record remembers that the process made and that the constellation then put
/// into another process. The constellation makes them, so this is not a way to fill the record.
const MOST_GIVEN_AWAY_PIPELINES: usize = 4096;

/// How many requests for a storage bottle a process may have that are not answered yet. Each has
/// a thread of the first process that waits for the answer (check 26). A page asks for the
/// bottles of its own origin, a few at a time.
pub const MOST_PENDING_BOTTLE_REQUESTS: usize = 32;

/// How many bottles the first process gives one process, over its life (check 26).
pub const MOST_BOTTLES: usize = 1024;

/// How many hang alerts a process may send in [`HANG_ALERT_WINDOW`] (check 27). The hang monitor
/// sends one for each hang that it finds, at most one every few seconds for each thread. The
/// constellation writes each to the log of the first process.
pub const MOST_HANG_ALERTS: usize = 60;

/// The time that [`MOST_HANG_ALERTS`] is counted in.
pub const HANG_ALERT_WINDOW: Duration = Duration::from_secs(60);

/// How fast a process is given pipeline namespaces (check 27): at most `most` in `window`. Each
/// thread of a process that makes numbers of its own asks for one (a worker's thread does), and
/// the constellation has 4,294,967,294 of them to give for all the processes. A request over the
/// rate is **held** until the window allows it, never dropped: a page that starts a worker for
/// each task is slowed, and is not left waiting for an answer that does not come.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NamespaceRate {
    pub most: usize,
    pub window: Duration,
}

/// The rate that the gate of a content process holds to: 1,000 a minute. At that rate one process
/// needs about eight years to use up the counter of 32 bits.
pub const NAMESPACE_RATE: NamespaceRate = NamespaceRate {
    most: 1000,
    window: Duration::from_secs(60),
};

/// How many memory reporters a process may have registered at once (check 27): its script
/// thread, the system's, and one for each live worker. Each reporter that is registered is a
/// sender that the first process's profiler keeps, which is a descriptor of the first process:
/// the limit is what a page needs, not what the first process could bear.
pub const MOST_REPORTERS: usize = 64;

/// How many requests a record remembers that the process made: the identifiers that `Cancel` and
/// `SetResponseBackpressure` may name. A request is remembered when it is passed on; the oldest is
/// forgotten first, so a request that was made before that many others cannot be cancelled any
/// more (a page that makes this many requests in the life of a process has them in flight for
/// a short time each).
pub const MOST_REQUESTS: usize = 65_536;

/// How many file tokens a record remembers that the process was given. A token that is never
/// revoked (the one that a transfer disowns) is forgotten when this many newer ones were given.
pub const MOST_FILE_TOKENS: usize = 65_536;

/// The file tokens that the first process gave a process, as pairs of the blob and the token.
/// The oldest is forgotten first.
#[derive(Default)]
struct FileTokens {
    order: VecDeque<(Uuid, Uuid)>,
    by_blob: HashMap<Uuid, HashSet<Uuid>>,
    count: usize,
}

impl FileTokens {
    fn insert(&mut self, blob: Uuid, token: Uuid) {
        if self.by_blob.entry(blob).or_default().insert(token) {
            self.count += 1;
            self.order.push_back((blob, token));
        }
        // A token that was revoked leaves its place in `order` behind: a long run of tokens that
        // are given and revoked must not make the list grow.
        if self.order.len() > 2 * MOST_FILE_TOKENS {
            let by_blob = &self.by_blob;
            self.order
                .retain(|(blob, token)| by_blob.get(blob).is_some_and(|set| set.contains(token)));
        }
        while self.count > MOST_FILE_TOKENS {
            let Some((blob, token)) = self.order.pop_front() else {
                break;
            };
            self.remove(blob, token);
        }
    }

    fn remove(&mut self, blob: Uuid, token: Uuid) {
        if let Some(set) = self.by_blob.get_mut(&blob) &&
            set.remove(&token)
        {
            self.count -= 1;
            if set.is_empty() {
                self.by_blob.remove(&blob);
            }
        }
    }

    fn contains(&self, blob: Uuid, token: Uuid) -> bool {
        self.by_blob
            .get(&blob)
            .is_some_and(|set| set.contains(&token))
    }

    fn holds_any_of(&self, blob: Uuid) -> bool {
        self.by_blob.contains_key(&blob)
    }
}

/// The two channels that a content process is given for revoking and refreshing the tokens of
/// files (check 24): the first process's own gates, in place of the network's.
#[derive(Clone)]
pub(crate) struct TokenGates {
    pub(crate) revoke: GenericSender<CoreResourceMsg>,
    pub(crate) refresh: GenericSender<CoreResourceMsg>,
}

/// What the first process knows of a pipeline that it put into a process.
struct HeldPipeline {
    webview_id: WebViewId,
    /// The address that the constellation put the page at ([`navigation_key`]).
    named_url: String,
    /// The addresses that the network's answers to this pipeline's navigation named: the address
    /// of each response and the one that a redirect leads to.
    answered_urls: Vec<String>,
    /// The addresses that the page's own history messages (`PushHistoryState`,
    /// `ReplaceHistoryState`) were passed on for: each is of an origin that the page was at.
    pushed_urls: Vec<String>,
}

/// A page that the constellation put into the process, which the process may fetch once.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Name {
    pipeline: PipelineId,
    address: String,
}

/// The origin that the constellation named as the initiator of a page's navigation, when it put
/// the page into the process (the page that made the load: the parent of an iframe, the opener, the
/// page whose link was followed).
#[derive(Clone, Debug, Eq, PartialEq)]
struct Initiator {
    pipeline: PipelineId,
    origin: ImmutableOrigin,
}

/// A redirect that the network answered a navigation of the process with, which the process may
/// follow once: the address that answered and the address that it redirects to.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Answer {
    pipeline: PipelineId,
    from: String,
    to: String,
}

/// Take the first of `list` that `is` says is the one, and say whether there was one.
fn take_first<T>(list: &mut VecDeque<T>, is: impl Fn(&T) -> bool) -> bool {
    match list.iter().position(is) {
        Some(index) => {
            list.remove(index);
            true
        },
        None => false,
    }
}

/// Keep `most` at the most: the oldest is forgotten first.
fn keep_newest<T>(list: &mut VecDeque<T>, most: usize, new: T) {
    if list.len() >= most {
        list.pop_front();
    }
    list.push_back(new);
}

/// An address as navigations are compared: without its fragment, which the network does not
/// fetch and which a redirect may carry over from the address that led to it.
pub fn navigation_key(url: &ServoUrl) -> String {
    let text = url.as_str();
    text.split_once('#')
        .map_or(text, |(before, _)| before)
        .to_owned()
}

/// Whether `url` is of the origin of `known` (an address as [`navigation_key`] gives it), as the
/// HTML standard asks of a history entry: a `file:` address is of any `file:` address of the same
/// host, and an address of an opaque origin is of no other.
fn same_origin_for_history(known: &str, url: &ServoUrl) -> bool {
    let Ok(known) = ServoUrl::parse(known) else {
        return false;
    };
    if known.scheme() == "file" {
        return url.scheme() == "file" && known.host_str() == url.host_str();
    }
    let origin = known.origin();
    matches!(origin, ImmutableOrigin::Tuple(..)) && origin == url.origin()
}

/// One message that the first process did not pass on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    /// The content process, as its record names it.
    pub process: String,
    /// The channel that the message came in on: `resource`, `web-storage`, and so on.
    pub channel: &'static str,
    /// The variant of the message.
    pub message: &'static str,
    /// Why, in a sentence that names what was asked for and what the process holds.
    pub reason: String,
}

impl Refusal {
    /// The line that is written to the log, which is standard error. A smoke test and a person
    /// look for `preck-broker: ` and `refused`.
    pub fn line(&self) -> String {
        format!(
            "preck-broker: content process {}: refused {}::{}: {}",
            self.process, self.channel, self.message, self.reason
        )
    }
}

/// The site of an origin: the registrable domain of its host, or the host if it is not a domain.
/// An opaque origin has none.
fn site_of_origin(origin: &ImmutableOrigin) -> Option<Host> {
    match origin {
        ImmutableOrigin::Opaque(_) => None,
        ImmutableOrigin::Tuple(_, Host::Domain(domain), _) => {
            Some(Host::Domain(reg_suffix(domain).to_owned()))
        },
        ImmutableOrigin::Tuple(_, host, _) => Some(host.clone()),
    }
}

#[derive(Default)]
struct Held {
    /// The registrable domains of the pages that the constellation has put into this process.
    sites: HashSet<Host>,
    /// Whether one of those pages is a `file:` page.
    file_page: bool,
    /// When the constellation last forwarded an input event of the user to this process.
    last_user_action: Option<Instant>,
    /// The storage bottles that the first process has handed to this process.
    bottles: HashSet<i64>,
    /// The gate of this process's client-storage channel, kept so that a bottle's handle can be
    /// swapped for it. Taken away by [`ProcessRecord::close`], so that the gate can end.
    client_storage_gate: Option<GenericSender<ClientStorageThreadMessage>>,
    /// Whether [`ProcessRecord::close`] was called: the constellation let go of the process, which
    /// may still send what it does while it ends.
    closed: bool,
    refusals: Vec<Refusal>,
    refused: usize,
    /// The pages that the constellation has put into this process and that the process has not
    /// fetched yet. A navigation of the process is for one of these, once, and for no other
    /// (check 8).
    named: VecDeque<Name>,
    /// The origins that the constellation named as the initiators of those pages' navigations
    /// (check 7: the one origin, other than its own, that a request of the navigation may be made
    /// for).
    initiators: VecDeque<Initiator>,
    /// The redirects that the network has answered a navigation of this process with, which the
    /// process has not followed yet. The network's word, not the process's: they are written
    /// where the answer is read. A redirect is followed once, and for the page that it answers.
    answers: VecDeque<Answer>,
    /// The pipelines that the constellation has put into this process and has not closed.
    pipelines: HashMap<PipelineId, HeldPipeline>,
    /// The ones that it closed lately, with their web views, the oldest first.
    released: VecDeque<(PipelineId, WebViewId)>,
    /// The namespace of the pipeline and browsing context numbers that the process makes for
    /// itself, for the iframes of its own pages. No other process has it.
    own_namespace: Option<u32>,
    /// The numbers of the process's own namespace that the constellation put into **another**
    /// process (an iframe of another site that this process made a number for). They stopped
    /// being the process's to speak for at that moment.
    given_away: VecDeque<PipelineId>,
    /// How many requests for a bottle have a thread of the first process that waits for the
    /// answer (check 26).
    pending_bottle_requests: usize,
    /// The script event loop that the process runs (check 27).
    event_loop: Option<ScriptEventLoopId>,
    /// When the process last sent a hang alert, the oldest first (check 27).
    hang_alerts: VecDeque<Instant>,
    /// When the process was last given a pipeline namespace, the oldest first; only those within
    /// the rate's window are kept (check 27).
    namespaces_given: VecDeque<Instant>,
    /// The names of the memory reporters that the process registered (check 27).
    reporters: HashSet<String>,
    /// The number that the system gave the process (its `pid`), which the constellation learns
    /// when it starts the process (check 27).
    process_id: Option<u32>,
    /// The requests that the process made and the first process passed on, the oldest first
    /// (check 19).
    requests: VecDeque<RequestId>,
    request_set: HashSet<RequestId>,
    /// The tokens of files that the first process gave the process (check 24).
    file_tokens: FileTokens,
    /// The gates for the tokens of this process, made when the first one is given.
    token_gates: Option<TokenGates>,
    /// Whether the first process runs a test or WebDriver session, in which a page may ask the
    /// file manager to select the files at the paths that it names (check 25).
    file_selection_for_testing: bool,
    /// The copies of session storage that the constellation has allowed: for each window that a
    /// page of this process opened, the opener's web view, the new web view and the first page of
    /// the new one, once, and only while the process still holds that page (check 22).
    session_copies: VecDeque<(WebViewId, WebViewId, PipelineId)>,
}

/// The record of one content process. Made when the process is made; dropped with it.
pub struct ProcessRecord {
    label: String,
    /// Which record this is, for the numbers that are counters (`crate::ids`).
    owner: Owner,
    held: Mutex<Held>,
    /// Woken when the process's number is set or the record is closed.
    process_id_known: Condvar,
    /// Whether refusals are written to standard error. Tests that refuse on purpose in a
    /// program that is also run by hand may turn it off.
    log: bool,
}

impl ProcessRecord {
    /// A record for the content process that `label` names. It holds nothing yet.
    pub fn new(label: impl Into<String>) -> Arc<ProcessRecord> {
        Arc::new(ProcessRecord {
            label: label.into(),
            owner: Owner::next(),
            held: Mutex::default(),
            process_id_known: Condvar::new(),
            log: true,
        })
    }

    /// A record whose refusals are kept and counted but not written to standard error.
    pub fn quiet(label: impl Into<String>) -> Arc<ProcessRecord> {
        Arc::new(ProcessRecord {
            label: label.into(),
            owner: Owner::next(),
            held: Mutex::default(),
            process_id_known: Condvar::new(),
            log: false,
        })
    }

    /// A record for a worker's manager process, which holds the site of the origin that it was
    /// started for and nothing else. A shared worker's manager and a service worker's manager are
    /// processes of their own (`docs/design/process-broker.md`, section 5.9); neither runs a page
    /// of another site.
    pub fn for_origin(label: impl Into<String>, origin: &ImmutableOrigin) -> Arc<ProcessRecord> {
        let record = ProcessRecord::new(label);
        record.hold_origin(origin);
        record
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The constellation puts a page at `url` into this process. The process holds the site of
    /// that address from now on, and a `file:` page if the address is one. This does not let the
    /// process navigate anywhere: [`name_page`](ProcessRecord::name_page) does, once.
    pub fn hold_url(&self, url: &ServoUrl) {
        Self::hold_site(&mut self.held(), url);
    }

    /// The constellation puts the page of `pipeline` at `url` into this process, and **names**
    /// that address for that pipeline: the process may fetch it as a navigation, **once** (check
    /// 8). It is the only way that a process is given an address to navigate to. The network's
    /// answer to the navigation may name one more, which the process may follow once
    /// ([`hold_answer`](ProcessRecord::hold_answer)).
    ///
    /// A name that could be used again would be a server of the process's own that redirects
    /// anywhere, asked for as often as the process likes: the redirect would be followed by the
    /// network itself, and the process would read the site that it led to, with that site's
    /// cookies. So a name is used up by the one navigation that it was given for, and is for the
    /// pipeline that the constellation made it for.
    pub fn name_page(&self, pipeline: PipelineId, url: &ServoUrl) {
        keep_newest(
            &mut self.held().named,
            MOST_NAMED_PAGES,
            Name {
                pipeline,
                address: navigation_key(url),
            },
        );
    }

    /// The constellation names `origin` as the **initiator** of the navigation of `pipeline`'s
    /// page, when it puts the page into this process: the origin of the page whose script made the
    /// load (the parent of an iframe of another site, the page whose link was followed). A
    /// navigation request is made *for* its initiator, as the Fetch Standard says: the server is
    /// told that the request came from there (`Origin` of a `POST`, `Sec-Fetch-Site`), and a
    /// framed page of another site must be told so. The process that runs the new page does not
    /// hold the initiator's site, and check 7 would refuse the request.
    ///
    /// So the origin is named by the constellation and not believed from the process: the process
    /// that sent the load (the initiator's own) must hold its site (check 15), and the one that
    /// receives it may use it for the navigation of that page and for no other request (check 7,
    /// [`is_initiator_of`](ProcessRecord::is_initiator_of)). An opaque origin names no site and
    /// needs no name.
    pub fn name_initiator(&self, pipeline: PipelineId, origin: &ImmutableOrigin) {
        if matches!(origin, ImmutableOrigin::Opaque(_)) {
            return;
        }
        let mut held = self.held();
        held.initiators
            .retain(|initiator| initiator.pipeline != pipeline);
        keep_newest(
            &mut held.initiators,
            MOST_NAMED_PAGES,
            Initiator {
                pipeline,
                origin: origin.clone(),
            },
        );
    }

    /// Whether the constellation named `origin` as the initiator of the navigation of `pipeline`'s
    /// page. It is not used up: it only matters for a navigation that check 8 passes on (the
    /// page's named address, once, and the redirects that the network's answers led to, once each).
    pub fn is_initiator_of(&self, pipeline: PipelineId, origin: &ImmutableOrigin) -> bool {
        self.held()
            .initiators
            .iter()
            .any(|initiator| initiator.pipeline == pipeline && initiator.origin == *origin)
    }

    /// The network's answer to a navigation of `pipeline` names `response` (the address that
    /// answered) and, for a redirect that the process follows itself, `redirect_to`. The process
    /// holds the site of each from now on, and may follow the redirect, once
    /// ([`use_up_answer`](ProcessRecord::use_up_answer)). What is answered is the network's word:
    /// a process cannot make it up, because only a navigation that the constellation named, and
    /// that was not made before, is passed on to the network, and only a redirect that an answer
    /// led to is followed.
    ///
    /// Only `http` and `https` addresses count. A redirect is a server's to send, and a server
    /// can send any address, a `file:` one included: that gives the process no `file:` page (the
    /// constellation alone puts one into a process, with [`hold_url`](ProcessRecord::hold_url)),
    /// and no redirect that may be followed.
    pub fn hold_answer(
        &self,
        pipeline: PipelineId,
        response: &ServoUrl,
        redirect_to: Option<&ServoUrl>,
    ) {
        let mut held = self.held();
        for url in std::iter::once(response).chain(redirect_to) {
            if !matches!(url.scheme(), "http" | "https") {
                continue;
            }
            if let Some(site) = registered_domain_name(url) {
                held.sites.insert(site);
            }
        }
        if let Some(to) = redirect_to &&
            matches!(to.scheme(), "http" | "https")
        {
            keep_newest(
                &mut held.answers,
                MOST_UNFOLLOWED_ANSWERS,
                Answer {
                    pipeline,
                    from: navigation_key(response),
                    to: navigation_key(to),
                },
            );
        }
    }

    fn hold_site(held: &mut Held, url: &ServoUrl) {
        if url.scheme() == "file" {
            held.file_page = true;
        }
        if let Some(site) = registered_domain_name(url) {
            held.sites.insert(site);
        }
    }

    /// The constellation puts the pipeline `pipeline` into this process, for the page at `url` of
    /// `webview`. From now on the process may speak for it to the constellation and to painting,
    /// and for no pipeline that was not put into it (`docs/design/process-broker.md`, F4). It
    /// must happen before the pipeline is sent. It does not name the address (that is
    /// [`hold_url`](ProcessRecord::hold_url)'s: a page that the process made, an `about:blank`
    /// iframe, is held without naming anything).
    pub fn hold_pipeline(&self, pipeline: PipelineId, webview: WebViewId, url: &ServoUrl) {
        let mut held = self.held();
        held.released.retain(|(id, _)| *id != pipeline);
        held.pipelines
            .entry(pipeline)
            .or_insert_with(|| HeldPipeline {
                webview_id: webview,
                named_url: navigation_key(url),
                answered_urls: Vec::new(),
                pushed_urls: Vec::new(),
            });
    }

    /// The constellation closed `pipeline`. The process may still name it for a while (it has
    /// not heard yet), and then no longer.
    pub fn release_pipeline(&self, pipeline: PipelineId) {
        let mut held = self.held();
        // A page that has left the process takes with it the copy of session storage that was
        // allowed for the window that it was the first page of (check 22).
        held.session_copies
            .retain(|(_, _, first)| *first != pipeline);
        if let Some(gone) = held.pipelines.remove(&pipeline) {
            if held.released.len() >= MOST_RELEASED_PIPELINES {
                held.released.pop_front();
            }
            held.released.push_back((pipeline, gone.webview_id));
        }
    }

    /// The process makes its own pipeline and browsing context numbers in `namespace`: the
    /// constellation gave it the namespace, and no other process has it.
    pub fn set_own_namespace(&self, namespace: PipelineNamespaceId) {
        self.held().own_namespace = Some(namespace.0);
    }

    /// Whether the process made a number for `pipeline` itself (an iframe of a page that it
    /// holds, which the constellation has perhaps not heard of yet).
    fn made_by_process(held: &Held, pipeline: PipelineId) -> bool {
        held.own_namespace == Some(pipeline.namespace_id.0) && !held.given_away.contains(&pipeline)
    }

    /// The constellation put `pipeline` into **another** process. If it is a number that this
    /// process made (an iframe of another site, whose page the constellation puts where its site
    /// is), the number is no longer this process's to speak for: the page is another process's.
    /// A number that the constellation gave this process (it is in `pipelines`) is not affected.
    pub fn give_away_pipeline(&self, pipeline: PipelineId) {
        let mut held = self.held();
        if held.own_namespace == Some(pipeline.namespace_id.0) &&
            !held.pipelines.contains_key(&pipeline) &&
            !held.given_away.contains(&pipeline)
        {
            keep_newest(&mut held.given_away, MOST_GIVEN_AWAY_PIPELINES, pipeline);
        }
    }

    /// Whether the constellation has put `pipeline` into this process and not closed it: it is
    /// a page of the process, as the constellation sees it. (A released one and a number that the
    /// process made and that nobody has been given are not.)
    pub fn holds_live_pipeline(&self, pipeline: PipelineId) -> bool {
        self.held().pipelines.contains_key(&pipeline)
    }

    /// Whether the process has made `pipeline` itself and the constellation has not put it into
    /// any process yet, or has put it into this one: it names no other process's page.
    pub fn made_and_not_given_away(&self, pipeline: PipelineId) -> bool {
        Self::made_by_process(&self.held(), pipeline)
    }

    /// Whether the process made the number `pipeline` itself: it is in the process's own
    /// namespace. A page of an iframe that the process makes has one.
    pub fn made_pipeline(&self, pipeline: PipelineId) -> bool {
        Self::made_by_process(&self.held(), pipeline)
    }

    /// Whether a number of a counter (a cookie store, a history state) is in a namespace that the
    /// process may make numbers in (check 20 and 21): its own, which no other process has. A
    /// record that has no namespace (a worker's manager, whose threads take namespaces of their
    /// own from the constellation) says yes to every one: the numbers of its threads are not
    /// known to it (follow-up F27 of `docs/design/process-broker.md`).
    pub fn may_make_numbers_in(&self, namespace: PipelineNamespaceId) -> bool {
        match self.held().own_namespace {
            Some(own) => own == namespace.0,
            None => true,
        }
    }

    /// The constellation made `dest` for a window that a page of `src` opened, and put the first
    /// page of it, `first`, into this process: the page may ask for the session storage of `src`
    /// to be copied into `dest`, once, and only while `first` is still a page of the process and
    /// still the page that `dest` shows (check 22). The permission ends when the process loses
    /// `first` ([`release_pipeline`](ProcessRecord::release_pipeline)) and when `dest` shows any
    /// other page
    /// ([`end_session_storage_copy_into`](ProcessRecord::end_session_storage_copy_into)).
    pub fn allow_session_storage_copy(&self, src: WebViewId, dest: WebViewId, first: PipelineId) {
        let mut held = self.held();
        if held
            .session_copies
            .iter()
            .any(|(from, to, _)| (*from, *to) == (src, dest))
        {
            return;
        }
        if held.session_copies.len() >= MOST_SESSION_COPIES {
            held.session_copies.pop_front();
        }
        held.session_copies.push_back((src, dest, first));
    }

    /// Whether the copy of the session storage of `src` into `dest` is one that the constellation
    /// allowed, that has not been made, and whose window still shows its first page in this
    /// process.
    pub fn may_copy_session_storage(&self, src: WebViewId, dest: WebViewId) -> bool {
        let held = self.held();
        held.session_copies.iter().any(|(from, to, first)| {
            (*from, *to) == (src, dest) && held.pipelines.contains_key(first)
        })
    }

    /// The copy is made: the permission is used up. Says whether there was one that could be.
    pub fn use_up_session_storage_copy(&self, src: WebViewId, dest: WebViewId) -> bool {
        let mut held = self.held();
        let position = held.session_copies.iter().position(|(from, to, first)| {
            (*from, *to) == (src, dest) && held.pipelines.contains_key(first)
        });
        match position {
            Some(index) => {
                held.session_copies.remove(index);
                true
            },
            None => false,
        }
    }

    /// The window `dest` shows another page than its first one: no copy of session storage may
    /// be made into it any more, however the first page is kept (a navigation that the process
    /// asks to be a push leaves the first page in the session history, and held).
    pub fn end_session_storage_copy_into(&self, dest: WebViewId) {
        self.held().session_copies.retain(|(_, to, _)| *to != dest);
    }

    /// Whether the process made the number `context` itself: the process makes one for each
    /// iframe of its pages.
    pub fn made_browsing_context(&self, context: BrowsingContextId) -> bool {
        self.held().own_namespace == Some(context.namespace_id.0)
    }

    fn knows_webview(held: &Held, webview: WebViewId) -> bool {
        held.pipelines
            .values()
            .any(|info| info.webview_id == webview) ||
            held.released.iter().any(|(_, view)| *view == webview)
    }

    /// Whether `pipeline`, of `webview`, is one that the constellation put into this process (and
    /// has not closed for long), or one that the process made for an iframe of its own: the pair
    /// that a message of the process names as its source.
    pub fn holds_pipeline_of(&self, pipeline: PipelineId, webview: WebViewId) -> bool {
        let held = self.held();
        match held.pipelines.get(&pipeline) {
            Some(info) => info.webview_id == webview,
            None => {
                held.released
                    .iter()
                    .any(|(id, view)| *id == pipeline && *view == webview) ||
                    (Self::made_by_process(&held, pipeline) &&
                        Self::knows_webview(&held, webview))
            },
        }
    }

    /// As [`holds_pipeline_of`](ProcessRecord::holds_pipeline_of), for a pipeline that painting
    /// names by WebRender's two numbers. A process may write any number, so this compares and
    /// does not convert (the conversion panics for an index of 0).
    pub fn holds_numbered_pipeline_of(
        &self,
        namespace: u32,
        index: u32,
        webview: WebViewId,
    ) -> bool {
        let number = ((namespace as u64) << 32) + index as u64;
        let held = self.held();
        held.pipelines
            .iter()
            .any(|(id, info)| u64::from(*id) == number && info.webview_id == webview) ||
            held.released
                .iter()
                .any(|(id, view)| u64::from(*id) == number && *view == webview) ||
            (held.own_namespace == Some(namespace) &&
                !held.given_away.iter().any(|id| u64::from(*id) == number) &&
                Self::knows_webview(&held, webview))
    }

    /// A page that the constellation put into the process, in `webview`, if there is one: the
    /// page that a message is for when the process asks about a page of another process that it
    /// can reach (its parent), see `constellation::rule`.
    pub fn a_pipeline_of(&self, webview: WebViewId) -> Option<PipelineId> {
        let held = self.held();
        held.pipelines
            .iter()
            .filter(|(_, info)| info.webview_id == webview)
            .map(|(id, _)| *id)
            .min()
    }

    /// One page that the constellation put into the process and has not closed, for each web view
    /// that the process holds a page of: the pages that a message of the process may be judged as
    /// sent by when the number that it speaks for is one that the constellation does not know yet
    /// and the web view that it names is none of the process's.
    pub fn a_pipeline_of_each_webview(&self) -> Vec<PipelineId> {
        let held = self.held();
        let mut each: HashMap<WebViewId, PipelineId> = HashMap::new();
        for (id, info) in &held.pipelines {
            each.entry(info.webview_id)
                .and_modify(|best| *best = (*best).min(*id))
                .or_insert(*id);
        }
        let mut pages: Vec<PipelineId> = each.into_values().collect();
        pages.sort();
        pages
    }

    /// Whether `pipeline` is one that the process holds, or made, whatever its web view.
    pub fn holds_pipeline(&self, pipeline: PipelineId) -> bool {
        let held = self.held();
        held.pipelines.contains_key(&pipeline) ||
            held.released.iter().any(|(id, _)| *id == pipeline) ||
            Self::made_by_process(&held, pipeline)
    }

    /// Whether the process holds a page of `webview`.
    pub fn holds_webview(&self, webview: WebViewId) -> bool {
        Self::knows_webview(&self.held(), webview)
    }

    /// Whether the process holds a page of a window whose painter is `painter` (the web views of
    /// a window share one).
    pub fn holds_painter(&self, painter: PainterId) -> bool {
        let held = self.held();
        held.pipelines
            .values()
            .any(|info| PainterId::from(info.webview_id) == painter) ||
            held.released
                .iter()
                .any(|(_, view)| PainterId::from(*view) == painter)
    }

    /// The network's answer to a navigation of the process for `pipeline` names `url`. It is the
    /// only word that the constellation takes for the address of a page that was redirected
    /// (`SetFinalUrl`, F10): what the process says is not believed.
    ///
    /// The page number in a navigation is the process's to write, so this is called only for a
    /// navigation that check 8 passed on, which is one that the constellation named an address
    /// for **for that page**, once (`ProcessRecord::name_page`), or a redirect that an answer to
    /// that page's navigation led to: the process cannot have an answer noted for a page that
    /// it was not given, or twice. Only `http` and `https` addresses are noted; a page that was
    /// not fetched is its named address.
    pub fn hold_answer_for_pipeline(&self, pipeline: PipelineId, url: &ServoUrl) {
        if !matches!(url.scheme(), "http" | "https") {
            return;
        }
        let key = navigation_key(url);
        if let Some(info) = self.held().pipelines.get_mut(&pipeline) &&
            !info.answered_urls.contains(&key)
        {
            // A chain of redirects is at most 20 long and a page is answered once; a process that
            // makes the network answer a pipeline again and again forgets its own older answers.
            if info.answered_urls.len() >= MOST_ANSWERED_PER_PIPELINE {
                info.answered_urls.remove(0);
            }
            info.answered_urls.push(key);
        }
    }

    /// Whether `url` may be said to be the final address of `pipeline`'s page: the address that
    /// the constellation put the page at, or one that the network's answer to its navigation
    /// named. (A page that was not fetched, an `about:blank` one or a `data:` one, is its named
    /// address.)
    pub fn may_be_final_url_of(&self, pipeline: PipelineId, url: &ServoUrl) -> bool {
        let key = navigation_key(url);
        self.held()
            .pipelines
            .get(&pipeline)
            .is_some_and(|info| info.named_url == key || info.answered_urls.contains(&key))
    }

    /// The addresses that `pipeline`'s page has been at, as the first process knows them: where
    /// the constellation put it, the ones that the network's answers to its navigation named, and
    /// the ones of its own history entries that were passed on.
    fn addresses_of(info: &HeldPipeline) -> impl Iterator<Item = &String> {
        std::iter::once(&info.named_url)
            .chain(info.answered_urls.iter())
            .chain(info.pushed_urls.iter())
    }

    /// Whether `pipeline`'s page may change its history entry to `url` (`PushHistoryState`,
    /// `ReplaceHistoryState`): the HTML standard allows only an address that is same-origin with
    /// the document's (for a `file:` page, any `file:` address of the same host), or the
    /// document's own address but for its fragment (`about:blank#x`, a `data:` address: they have
    /// no origin to compare, and the standard lets only the fragment change). The origin is
    /// that of an address that the page was at, not of a site that the process holds: a process
    /// that holds the bank's site, by a redirect, must not have its other page say it is at the
    /// bank's address.
    pub fn may_change_history_to(&self, pipeline: PipelineId, url: &ServoUrl) -> bool {
        let held = self.held();
        let Some(info) = held.pipelines.get(&pipeline) else {
            return false;
        };
        let key = navigation_key(url);
        Self::addresses_of(info).any(|known| *known == key || same_origin_for_history(known, url))
    }

    /// Whether `pipeline`'s page may navigate to the fragment of `url` (`NavigatedToFragment`):
    /// `url` is an address that the page was at, but for its fragment.
    pub fn may_navigate_to_fragment_of(&self, pipeline: PipelineId, url: &ServoUrl) -> bool {
        let key = navigation_key(url);
        let held = self.held();
        held.pipelines
            .get(&pipeline)
            .is_some_and(|info| Self::addresses_of(info).any(|known| *known == key))
    }

    /// A history message of `pipeline`'s page for `url` was passed on: the page is at `url` from
    /// now on, so a navigation to a fragment of it is one of the page's own.
    pub fn note_history_address(&self, pipeline: PipelineId, url: &ServoUrl) {
        let key = navigation_key(url);
        if let Some(info) = self.held().pipelines.get_mut(&pipeline) &&
            !Self::addresses_of(info).any(|known| *known == key)
        {
            if info.pushed_urls.len() >= MOST_PUSHED_PER_PIPELINE {
                info.pushed_urls.remove(0);
            }
            info.pushed_urls.push(key);
        }
    }

    /// Whether the constellation named `url` for `pipeline`, and the process has not fetched it
    /// yet.
    pub fn is_named(&self, pipeline: PipelineId, url: &ServoUrl) -> bool {
        let address = navigation_key(url);
        self.held()
            .named
            .iter()
            .any(|name| name.pipeline == pipeline && name.address == address)
    }

    /// The process fetches `url` as the navigation of `pipeline`: the name is used up. Says
    /// whether there was one.
    pub fn use_up_name(&self, pipeline: PipelineId, url: &ServoUrl) -> bool {
        let address = navigation_key(url);
        take_first(&mut self.held().named, |name| {
            name.pipeline == pipeline && name.address == address
        })
    }

    /// Whether the network has answered a navigation of `pipeline` at `response` with a redirect
    /// to `to`, and the process has not followed it yet.
    pub fn is_answered_with(
        &self,
        pipeline: PipelineId,
        response: &ServoUrl,
        to: &ServoUrl,
    ) -> bool {
        let (from, to) = (navigation_key(response), navigation_key(to));
        self.held()
            .answers
            .iter()
            .any(|answer| answer.pipeline == pipeline && answer.from == from && answer.to == to)
    }

    /// The process follows the redirect from `response` to `to` for `pipeline`: the answer is
    /// used up. Says whether there was one.
    pub fn use_up_answer(&self, pipeline: PipelineId, response: &ServoUrl, to: &ServoUrl) -> bool {
        let (from, to) = (navigation_key(response), navigation_key(to));
        take_first(&mut self.held().answers, |answer| {
            answer.pipeline == pipeline && answer.from == from && answer.to == to
        })
    }

    /// The first process starts a worker's manager process for `origin`: the process holds the
    /// site of that origin from now on. An opaque origin has no site, so nothing is held.
    pub fn hold_origin(&self, origin: &ImmutableOrigin) {
        if let Some(site) = site_of_origin(origin) {
            self.held().sites.insert(site);
        }
    }

    /// The registrable domains that this process holds, as text, sorted.
    pub fn sites(&self) -> Vec<String> {
        let mut sites: Vec<String> = self
            .held()
            .sites
            .iter()
            .map(|site| site.to_string())
            .collect();
        sites.sort();
        sites
    }

    /// Whether this process holds a page whose address is `file:`.
    pub fn holds_file_page(&self) -> bool {
        self.held().file_page
    }

    /// Whether a request for something at `url` may name it: an address with a site is the
    /// process's own only if the process holds that site. An address that has no site (a `data:`
    /// or `about:` address, a `file:` address) names no other site's data, so this says yes to it.
    pub fn holds_site_of_url(&self, url: &ServoUrl) -> bool {
        match registered_domain_name(url) {
            Some(site) => self.held().sites.contains(&site),
            None => true,
        }
    }

    /// The same for an origin. An opaque origin names no site, so it is held.
    pub fn holds_site_of_origin(&self, origin: &ImmutableOrigin) -> bool {
        match site_of_origin(origin) {
            Some(site) => self.held().sites.contains(&site),
            None => true,
        }
    }

    /// The same for an origin as a document writes it (`PermissionSource::origin`: scheme, host
    /// and port, or `null`). `null` is an opaque origin, which names no site, so it is held. Text
    /// that is not the serialisation of an origin (an address with a path, a name with
    /// capitals, junk) is not held: the embedder looks a stored answer up by this text, and text
    /// that is not canonical is a way to name an origin that the process does not hold.
    pub fn holds_site_of_serialised_origin(&self, text: &str) -> bool {
        if text == "null" {
            return true;
        }
        match ServoUrl::parse(text) {
            Ok(url) => {
                let origin = url.origin();
                origin.ascii_serialization() == text &&
                    matches!(origin, ImmutableOrigin::Tuple(..)) &&
                    self.holds_site_of_origin(&origin)
            },
            Err(_) => false,
        }
    }

    /// The constellation has forwarded an input event of the user (a key, a mouse button, a touch,
    /// text from an input method, or a clipboard command) to this process.
    pub fn note_user_action(&self) {
        self.note_user_action_at(Instant::now());
    }

    /// As [`note_user_action`](ProcessRecord::note_user_action), at a time that the caller says.
    pub fn note_user_action_at(&self, when: Instant) {
        self.held().last_user_action = Some(when);
    }

    /// Whether the user did something to this process within `window` before now.
    pub fn user_acted_within(&self, window: Duration) -> bool {
        self.held()
            .last_user_action
            .is_some_and(|when| when.elapsed() <= window)
    }

    /// The storage bottle `bottle_id` was handed to this process.
    pub fn grant_bottle(&self, bottle_id: i64) {
        self.held().bottles.insert(bottle_id);
    }

    pub fn holds_bottle(&self, bottle_id: i64) -> bool {
        self.held().bottles.contains(&bottle_id)
    }

    /// How many bottles this process was given.
    pub fn bottles_held(&self) -> usize {
        self.held().bottles.len()
    }

    /// **Check 26.** A request for a bottle starts a thread of the first process that waits for
    /// the answer ([`crate::storage`], `interpose`). Say that one more will start, if the process
    /// has not asked for more than [`MOST_PENDING_BOTTLE_REQUESTS`] that are still unanswered, and
    /// has not been given [`MOST_BOTTLES`] already. The caller must call
    /// [`end_bottle_request`](ProcessRecord::end_bottle_request) when the thread ends.
    pub(crate) fn begin_bottle_request(&self) -> Result<(), String> {
        let mut held = self.held();
        if held.pending_bottle_requests >= MOST_PENDING_BOTTLE_REQUESTS {
            return Err(format!(
                "it has {MOST_PENDING_BOTTLE_REQUESTS} requests for a bottle that are not answered yet"
            ));
        }
        if held.bottles.len() >= MOST_BOTTLES {
            return Err(format!("it was given {MOST_BOTTLES} bottles already"));
        }
        held.pending_bottle_requests += 1;
        Ok(())
    }

    pub(crate) fn end_bottle_request(&self) {
        let mut held = self.held();
        held.pending_bottle_requests = held.pending_bottle_requests.saturating_sub(1);
    }

    /// How many requests for a bottle are waiting for an answer, and so have a thread.
    pub fn pending_bottle_requests(&self) -> usize {
        self.held().pending_bottle_requests
    }

    /// The constellation tells the record which script event loop the process runs. It is the
    /// only one that the process may speak for to the hang monitor (check 27).
    pub fn set_event_loop(&self, event_loop: ScriptEventLoopId) {
        self.held().event_loop = Some(event_loop);
    }

    pub fn event_loop(&self) -> Option<ScriptEventLoopId> {
        self.held().event_loop
    }

    /// The constellation tells the record the number that the system gave the process, as soon
    /// as the process is started. The memory profiler's gate judges the process's reporter
    /// `system-content-<number>` by it (check 27).
    pub fn set_process_id(&self, process_id: u32) {
        self.held().process_id = Some(process_id);
        self.process_id_known.notify_all();
    }

    /// The number that the system gave the process, if the constellation has told the record.
    pub fn process_id(&self) -> Option<u32> {
        self.held().process_id
    }

    /// The number that the system gave the process. The process may send its first message
    /// before the constellation has returned from starting it and told the record, so this waits
    /// for it, for at most `timeout`; it returns `None` if the record is closed or the time is
    /// out (a process that was not started has none).
    pub(crate) fn wait_for_process_id(&self, timeout: Duration) -> Option<u32> {
        let deadline = Instant::now() + timeout;
        let mut held = self.held();
        loop {
            if let Some(process_id) = held.process_id {
                return Some(process_id);
            }
            if held.closed {
                return None;
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            held = self
                .process_id_known
                .wait_timeout(held, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// **Check 27.** Say that the process sent a hang alert now, if it has sent fewer than
    /// [`MOST_HANG_ALERTS`] in the last [`HANG_ALERT_WINDOW`].
    pub(crate) fn note_hang_alert(&self) -> Result<(), String> {
        let mut held = self.held();
        let now = Instant::now();
        while held
            .hang_alerts
            .front()
            .is_some_and(|when| now.duration_since(*when) > HANG_ALERT_WINDOW)
        {
            held.hang_alerts.pop_front();
        }
        if held.hang_alerts.len() >= MOST_HANG_ALERTS {
            return Err(format!(
                "it sent {MOST_HANG_ALERTS} hang alerts in the last {} seconds",
                HANG_ALERT_WINDOW.as_secs()
            ));
        }
        held.hang_alerts.push_back(now);
        Ok(())
    }

    /// **Check 27.** Whether the process may be given a pipeline namespace now, at `rate`. With
    /// `take`, it is counted as given when it may. `Err` says how long until it may.
    pub(crate) fn namespace_wait(&self, rate: NamespaceRate, take: bool) -> Result<(), Duration> {
        let mut held = self.held();
        let now = Instant::now();
        while held
            .namespaces_given
            .front()
            .is_some_and(|when| now.duration_since(*when) >= rate.window)
        {
            held.namespaces_given.pop_front();
        }
        if held.namespaces_given.len() >= rate.most.max(1) {
            // The oldest of those within the window leaves it at its time plus the window.
            let oldest = held.namespaces_given.front().copied().unwrap_or(now);
            return Err((oldest + rate.window).saturating_duration_since(now));
        }
        if take {
            held.namespaces_given.push_back(now);
        }
        Ok(())
    }

    /// Whether the process is gone, or going ([`ProcessRecord::close`] was called).
    pub fn is_closed(&self) -> bool {
        self.held().closed
    }

    /// **Check 27.** The memory reporters that this process registered, by name. Whether the name
    /// may be registered at all is [`crate::profilers`]'s.
    pub(crate) fn add_reporter(&self, name: &str) -> Result<(), String> {
        let mut held = self.held();
        if held.closed {
            return Err("the process has been collected".to_owned());
        }
        if held.reporters.len() >= MOST_REPORTERS {
            return Err(format!(
                "it has registered {MOST_REPORTERS} reporters already"
            ));
        }
        held.reporters.insert(name.to_owned());
        Ok(())
    }

    /// Take every reporter off the record and return the names. After [`ProcessRecord::close`]
    /// none is added again, so what this returns is all that the process had in the profiler.
    pub(crate) fn take_reporters(&self) -> Vec<String> {
        self.held().reporters.drain().collect()
    }

    /// Whether this process registered the reporter `name`; take it off the record if it did.
    pub(crate) fn take_reporter(&self, name: &str) -> bool {
        self.held().reporters.remove(name)
    }

    /// Whether this process registered the reporter `name` and has not taken it away.
    pub fn holds_reporter(&self, name: &str) -> bool {
        self.held().reporters.contains(name)
    }

    /// Keep the sending end of this process's client-storage gate.
    pub(crate) fn set_client_storage_gate(&self, gate: GenericSender<ClientStorageThreadMessage>) {
        self.held().client_storage_gate = Some(gate);
    }

    pub(crate) fn client_storage_gate(&self) -> Option<GenericSender<ClientStorageThreadMessage>> {
        self.held().client_storage_gate.clone()
    }

    /// The process is gone, or going: let go of what keeps its gates alive, and of the cookie
    /// listeners that it registered (they went with it).
    pub fn close(&self) {
        {
            let mut held = self.held();
            held.closed = true;
            held.client_storage_gate = None;
            held.token_gates = None;
        }
        self.process_id_known.notify_all();
        COOKIE_LISTENERS.release_all(self.owner);
    }

    // -----------------------------------------------------------------------------------------
    // What the process made or was given by a number: requests, listeners, history states, file
    // tokens (checks 19 to 21 and 24 of `docs/design/process-broker.md`).

    /// The process made the request `id`, and the first process passed it on (`Fetch`,
    /// `FetchRedirect`). It may cancel it, and set its backpressure, and no other request.
    pub fn note_request(&self, id: RequestId) {
        let mut held = self.held();
        if !held.request_set.insert(id) {
            return;
        }
        held.requests.push_back(id);
        if held.requests.len() > MOST_REQUESTS &&
            let Some(oldest) = held.requests.pop_front()
        {
            held.request_set.remove(&oldest);
        }
    }

    /// Whether the process made the request `id` (and it is not forgotten yet).
    pub fn made_request(&self, id: &RequestId) -> bool {
        self.held().request_set.contains(id)
    }

    /// The process registers the cookie listener `id`. Says whether it is the process's: it is not
    /// if another process registered it first.
    pub fn claim_cookie_listener(&self, id: CookieStoreId) -> bool {
        COOKIE_LISTENERS.claim(id, self.owner)
    }

    /// Whether another process has registered the cookie listener `id`.
    pub fn cookie_listener_is_taken(&self, id: &CookieStoreId) -> bool {
        COOKIE_LISTENERS.taken_by_another(id, self.owner)
    }

    /// Whether the process registered the cookie listener `id`.
    pub fn owns_cookie_listener(&self, id: &CookieStoreId) -> bool {
        COOKIE_LISTENERS.owns(id, self.owner)
    }

    /// Whether [`close`](ProcessRecord::close) was called. The process may still send its last
    /// messages: it ends after the constellation has let go of it.
    pub fn is_closed(&self) -> bool {
        self.held().closed
    }

    /// The process removes the cookie listener `id`.
    pub fn release_cookie_listener(&self, id: &CookieStoreId) {
        COOKIE_LISTENERS.release(id, self.owner);
    }

    /// The process sets the history state `id`. Says whether it is the process's: it is not if
    /// another process set it first.
    pub fn claim_history_state(&self, id: HistoryStateId) -> bool {
        HISTORY_STATES.claim(id, self.owner)
    }

    /// Whether another process has set the history state `id`.
    pub fn history_state_is_taken(&self, id: &HistoryStateId) -> bool {
        HISTORY_STATES.taken_by_another(id, self.owner)
    }

    /// Whether the process set the history state `id`.
    pub fn owns_history_state(&self, id: &HistoryStateId) -> bool {
        HISTORY_STATES.owns(id, self.owner)
    }

    /// The process removes the history state `id`.
    pub fn release_history_state(&self, id: &HistoryStateId) {
        HISTORY_STATES.release(id, self.owner);
    }

    /// The first process gave the process a token for the file or blob `blob`.
    pub fn grant_token(&self, blob: Uuid, token: Uuid) {
        self.held().file_tokens.insert(blob, token);
    }

    /// Whether the process was given `token` for `blob`, and has not revoked it.
    pub fn holds_token(&self, blob: Uuid, token: Uuid) -> bool {
        self.held().file_tokens.contains(blob, token)
    }

    /// Whether the process holds any token for `blob`.
    pub fn holds_a_token_of(&self, blob: Uuid) -> bool {
        self.held().file_tokens.holds_any_of(blob)
    }

    /// The process revokes `token` for `blob`.
    pub fn drop_token(&self, blob: Uuid, token: Uuid) {
        self.held().file_tokens.remove(blob, token);
    }

    /// The gates for this process's tokens: the ones that were made, or the ones that `make`
    /// makes now (the lock is held, so that two answers at once make one pair).
    pub(crate) fn token_gates_or_make(&self, make: impl FnOnce() -> TokenGates) -> TokenGates {
        self.held().token_gates.get_or_insert_with(make).clone()
    }

    /// Whether this is a test or WebDriver session, in which the file manager selects the files
    /// at the paths that a page names (the page's `accept_current_paths_for_testing`). Off unless
    /// the first process says so.
    pub fn allow_file_selection_for_testing(&self, allowed: bool) {
        self.held().file_selection_for_testing = allowed;
    }

    pub fn may_select_files_for_testing(&self) -> bool {
        self.held().file_selection_for_testing
    }

    /// Say that a message was not passed on: keep it, count it, and write it to the log.
    pub fn refuse(&self, channel: &'static str, message: &'static str, reason: String) {
        let refusal = Refusal {
            process: self.label.clone(),
            channel,
            message,
            reason,
        };
        let number = {
            let mut held = self.held();
            held.refused += 1;
            if held.refusals.len() < MOST_REFUSALS_KEPT {
                held.refusals.push(refusal.clone());
            }
            held.refused
        };
        if !self.log || number > MOST_REFUSALS_LOGGED + 1 {
            return;
        }
        // One write, so that a line is not cut in two by another process's line.
        let line = if number > MOST_REFUSALS_LOGGED {
            format!(
                "preck-broker: content process {}: {MOST_REFUSALS_LOGGED} refusals were logged, that is enough; the count goes on\n",
                self.label
            )
        } else {
            format!("{}\n", refusal.line())
        };
        let _ = std::io::stderr().lock().write_all(line.as_bytes());
    }

    /// How many messages of this process were not passed on.
    pub fn refused(&self) -> usize {
        self.held().refused
    }

    /// The first refusals of this process (up to 200).
    pub fn refusals(&self) -> Vec<Refusal> {
        self.held().refusals.clone()
    }
}

#[cfg(test)]
mod tests {
    // The list of public suffixes is read through the resource reader, as in the engine.
    use servo_default_resources as _;

    use super::*;

    fn url(text: &str) -> ServoUrl {
        ServoUrl::parse(text).expect("a test address")
    }

    #[test]
    fn a_process_holds_the_sites_of_its_pages_and_nothing_else() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("https://www.shop.example/basket"));
        assert_eq!(record.sites(), vec!["shop.example".to_owned()]);
        // Another host of the same site is the same site.
        assert!(record.holds_site_of_url(&url("https://pay.shop.example/")));
        assert!(!record.holds_site_of_url(&url("https://bank.example/")));
        // An address with no site names no other site's data.
        assert!(record.holds_site_of_url(&url("data:text/plain,hello")));
        assert!(record.holds_site_of_url(&url("about:blank")));
    }

    #[test]
    fn an_origin_is_held_through_its_site() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("http://a.example/"));
        assert!(record.holds_site_of_origin(&url("https://x.a.example:8443/").origin()));
        assert!(!record.holds_site_of_origin(&url("http://b.example/").origin()));
        assert!(record.holds_site_of_origin(&ImmutableOrigin::new_opaque()));
    }

    #[test]
    fn a_worker_manager_holds_the_site_of_its_origin_and_no_other() {
        let record = ProcessRecord::for_origin("worker", &url("https://sw.shop.example/").origin());
        assert_eq!(record.sites(), vec!["shop.example".to_owned()]);
        assert!(record.holds_site_of_url(&url("https://www.shop.example/basket")));
        assert!(!record.holds_site_of_url(&url("https://bank.example/")));
        assert!(!record.holds_file_page());
        // An opaque origin gives no site: the process holds nothing, and every address that has a
        // site is another's.
        let nothing = ProcessRecord::for_origin("worker", &ImmutableOrigin::new_opaque());
        assert!(nothing.sites().is_empty());
        assert!(!nothing.holds_site_of_url(&url("https://shop.example/")));
    }

    #[test]
    fn an_origin_as_text_is_held_through_its_site_and_only_in_its_own_form() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("https://a.example/"));
        assert!(record.holds_site_of_serialised_origin("https://a.example"));
        assert!(record.holds_site_of_serialised_origin("https://x.a.example:8443"));
        assert!(record.holds_site_of_serialised_origin("null"));
        assert!(!record.holds_site_of_serialised_origin("https://b.example"));
        // Not the serialisation of an origin: not held, though it parses to a held site.
        assert!(!record.holds_site_of_serialised_origin("https://a.example/path"));
        assert!(!record.holds_site_of_serialised_origin("HTTPS://A.EXAMPLE"));
        assert!(!record.holds_site_of_serialised_origin("https://a.example@b.example"));
        assert!(!record.holds_site_of_serialised_origin("a.example"));
        assert!(!record.holds_site_of_serialised_origin(""));
        // A `file:` address has an opaque origin, whose text is `null`, so it is the only form.
        assert!(!record.holds_site_of_serialised_origin("file:///tmp"));
    }

    #[test]
    fn an_origin_with_an_ip_host_is_held_by_the_host() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("http://127.0.0.1:8000/"));
        assert!(record.holds_site_of_origin(&url("http://127.0.0.1:9000/").origin()));
        assert!(!record.holds_site_of_origin(&url("http://127.0.0.2:8000/").origin()));
        assert!(!record.holds_site_of_origin(&url("http://[::1]:8000/").origin()));
        assert!(record.holds_site_of_url(&url("http://127.0.0.1/x")));
        assert!(!record.holds_site_of_url(&url("http://127.0.0.2/x")));
        assert_eq!(record.sites(), vec!["127.0.0.1".to_owned()]);
    }

    fn pipeline(index: u32) -> PipelineId {
        PipelineId {
            namespace_id: servo_base::id::PipelineNamespaceId(1),
            index: servo_base::id::Index::new(index).expect("an index"),
        }
    }

    #[test]
    fn a_name_is_for_one_pipeline_and_is_used_up_by_one_navigation() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("http://a.example/page.html#top"));
        // Holding a site names nothing.
        assert!(!record.is_named(pipeline(1), &url("http://a.example/page.html")));
        record.name_page(pipeline(1), &url("http://a.example/page.html#top"));
        // The fragment is not part of what is fetched.
        assert!(record.is_named(pipeline(1), &url("http://a.example/page.html")));
        assert!(record.is_named(pipeline(1), &url("http://a.example/page.html#other")));
        // The site is held, but the address is not named; and a name is for its own pipeline.
        assert!(record.holds_site_of_url(&url("http://a.example/other.html")));
        assert!(!record.is_named(pipeline(1), &url("http://a.example/other.html")));
        assert!(!record.is_named(pipeline(1), &url("http://b.example/")));
        assert!(!record.is_named(pipeline(2), &url("http://a.example/page.html")));
        assert!(!record.use_up_name(pipeline(2), &url("http://a.example/page.html")));
        // One navigation uses it up, and then there is none.
        assert!(record.use_up_name(pipeline(1), &url("http://a.example/page.html")));
        assert!(!record.is_named(pipeline(1), &url("http://a.example/page.html")));
        assert!(!record.use_up_name(pipeline(1), &url("http://a.example/page.html")));
        // Two names for one address (two pages that were put there) are two navigations.
        record.name_page(pipeline(3), &url("http://a.example/page.html"));
        record.name_page(pipeline(4), &url("http://a.example/page.html"));
        assert!(record.use_up_name(pipeline(4), &url("http://a.example/page.html")));
        assert!(record.use_up_name(pipeline(3), &url("http://a.example/page.html")));
        assert!(!record.use_up_name(pipeline(3), &url("http://a.example/page.html")));
    }

    #[test]
    fn an_answer_is_for_one_redirect_of_one_pipeline_and_is_followed_once() {
        let record = ProcessRecord::quiet("test");
        let (a, b) = (
            url("http://a.example/page.html"),
            url("http://b.example/landing"),
        );
        // The network's answer names the address that a redirect led to, and the site.
        record.hold_answer(pipeline(1), &a, Some(&b));
        assert!(record.holds_site_of_url(&url("http://b.example/other")));
        assert!(record.is_answered_with(pipeline(1), &a, &b));
        // It is the redirect from that address, for that pipeline, and no other.
        assert!(!record.is_answered_with(pipeline(2), &a, &b));
        assert!(!record.is_answered_with(pipeline(1), &b, &a));
        assert!(!record.is_answered_with(pipeline(1), &a, &url("http://b.example/other")));
        assert!(!record.use_up_answer(pipeline(2), &a, &b));
        // Following it uses it up. The address that it led to is not one to navigate to.
        assert!(record.use_up_answer(pipeline(1), &a, &b));
        assert!(!record.use_up_answer(pipeline(1), &a, &b));
        assert!(!record.is_named(pipeline(1), &b));
        // An answer with no redirect gives the site and nothing to follow.
        record.hold_answer(pipeline(1), &url("http://c.example/"), None);
        assert!(record.holds_site_of_url(&url("http://c.example/x")));
        assert!(!record.is_answered_with(pipeline(1), &url("http://c.example/"), &b));
    }

    #[test]
    fn an_answer_that_is_not_http_gives_no_file_page_and_no_redirect() {
        let record = ProcessRecord::quiet("test");
        let a = url("http://a.example/");
        record.hold_url(&a);
        for to in [url("file:///etc/passwd"), url("javascript:alert(1)")] {
            record.hold_answer(pipeline(1), &a, Some(&to));
            assert!(!record.is_answered_with(pipeline(1), &a, &to));
        }
        assert!(!record.holds_file_page());
    }

    #[test]
    fn an_initiator_is_named_for_one_page_and_is_not_the_site_of_the_process() {
        let record = ProcessRecord::quiet("test");
        let parent = url("http://a.example/").origin();
        let other = url("http://b.example/").origin();
        record.hold_url(&url("http://c.example/"));
        assert!(!record.is_initiator_of(pipeline(1), &parent));
        record.name_initiator(pipeline(1), &parent);
        assert!(record.is_initiator_of(pipeline(1), &parent));
        // It names the origin, for that page: not another origin, not another page, and not the
        // site (the process does not come to hold it).
        assert!(!record.is_initiator_of(pipeline(1), &other));
        assert!(!record.is_initiator_of(pipeline(2), &parent));
        assert!(!record.holds_site_of_origin(&parent));
        // A page has one initiator: naming another replaces it. An opaque origin names no site and
        // is not kept.
        record.name_initiator(pipeline(1), &other);
        assert!(!record.is_initiator_of(pipeline(1), &parent));
        assert!(record.is_initiator_of(pipeline(1), &other));
        let opaque = ImmutableOrigin::new_opaque();
        record.name_initiator(pipeline(3), &opaque);
        assert!(!record.is_initiator_of(pipeline(3), &opaque));
    }

    #[test]
    fn the_oldest_name_and_the_oldest_answer_are_forgotten_first() {
        let record = ProcessRecord::quiet("test");
        for number in 0..MOST_NAMED_PAGES + 10 {
            record.name_page(pipeline(1), &url(&format!("http://a.example/{number}")));
        }
        assert!(!record.is_named(pipeline(1), &url("http://a.example/0")));
        assert!(record.is_named(
            pipeline(1),
            &url(&format!("http://a.example/{}", MOST_NAMED_PAGES + 9))
        ));
        let from = url("http://a.example/");
        for number in 0..MOST_UNFOLLOWED_ANSWERS + 10 {
            record.hold_answer(
                pipeline(1),
                &from,
                Some(&url(&format!("http://a.example/{number}"))),
            );
        }
        assert!(!record.is_answered_with(pipeline(1), &from, &url("http://a.example/0")));
        assert!(record.is_answered_with(
            pipeline(1),
            &from,
            &url(&format!("http://a.example/{}", MOST_UNFOLLOWED_ANSWERS + 9))
        ));
    }

    #[test]
    fn a_file_page_is_held_only_when_the_constellation_put_one_in() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("http://a.example/"));
        assert!(!record.holds_file_page());
        record.hold_url(&url("file:///tmp/page.html"));
        assert!(record.holds_file_page());
    }

    #[test]
    fn a_user_action_counts_for_a_while() {
        let record = ProcessRecord::quiet("test");
        assert!(!record.user_acted_within(USER_ACTION_WINDOW));
        record.note_user_action();
        assert!(record.user_acted_within(USER_ACTION_WINDOW));
        record.note_user_action_at(Instant::now() - USER_ACTION_WINDOW - Duration::from_secs(1));
        assert!(!record.user_acted_within(USER_ACTION_WINDOW));
    }

    #[test]
    fn a_refusal_is_kept_counted_and_named() {
        let record = ProcessRecord::quiet("ScriptEventLoopId(7)");
        record.refuse("resource", "GetCookiesForUrl", "because".to_owned());
        assert_eq!(record.refused(), 1);
        assert_eq!(
            record.refusals()[0].line(),
            "preck-broker: content process ScriptEventLoopId(7): refused \
             resource::GetCookiesForUrl: because"
        );
    }
}
