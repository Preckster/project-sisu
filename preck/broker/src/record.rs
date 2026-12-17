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
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use net_traits::pub_domains::{reg_suffix, registered_domain_name};
use servo_base::generic_channel::GenericSender;
use servo_base::id::{BrowsingContextId, PainterId, PipelineId, PipelineNamespaceId, WebViewId};
use servo_url::{Host, ImmutableOrigin, ServoUrl};
use storage_traits::client_storage::ClientStorageThreadMessage;

/// How long after an input event of the user a content process may still read the clipboard. The
/// HTML standard's "transient activation" is of this order, and so is what the browsers use.
pub const USER_ACTION_WINDOW: Duration = Duration::from_secs(5);

/// The most refusals that a process has written to standard error. The count goes on; a process
/// that asks for what it may not, in a loop, must not fill the log of the first process.
pub const MOST_REFUSALS_LOGGED: usize = 100;

/// The most refusals that a record keeps, for the tests and for a report.
const MOST_REFUSALS_KEPT: usize = 200;

/// How many addresses that the constellation named a record remembers. A page is named when the
/// constellation puts it into the process, and fetched at once; the oldest is forgotten first.
const MOST_NAMED_ADDRESSES: usize = 1024;

/// How many addresses that the network has answered with a record remembers (the address of a
/// response and the one that it redirects to). A chain of redirects is at most 20 long and is
/// followed at once; the oldest is forgotten first. A process that makes the first process
/// remember more than this by asking for the same named page again and again forgets its own
/// older redirects, which costs it and no one else.
const MOST_ANSWERED_ADDRESSES: usize = 256;

/// How many closed pipelines a record still remembers. A message of a process can name a
/// pipeline that the constellation has just closed (the process has not heard yet): that is not
/// speaking for another's page, and must not be refused. The oldest is forgotten first.
const MOST_RELEASED_PIPELINES: usize = 1024;

/// How many addresses of answers a record remembers for one pipeline.
const MOST_ANSWERED_PER_PIPELINE: usize = 64;

/// What the first process knows of a pipeline that it put into a process.
struct HeldPipeline {
    webview_id: WebViewId,
    /// The address that the constellation put the page at ([`navigation_key`]).
    named_url: String,
    /// The addresses that the network's answers to this pipeline's navigation named: the address
    /// of each response and the one that a redirect leads to.
    answered_urls: Vec<String>,
}

/// A bounded memory of addresses, the oldest forgotten first.
struct Addresses {
    most: usize,
    order: VecDeque<String>,
    set: HashSet<String>,
}

impl Addresses {
    fn new(most: usize) -> Addresses {
        Addresses {
            most,
            order: VecDeque::new(),
            set: HashSet::new(),
        }
    }

    fn insert(&mut self, address: String) {
        if self.set.contains(&address) {
            return;
        }
        if self.order.len() >= self.most &&
            let Some(oldest) = self.order.pop_front()
        {
            self.set.remove(&oldest);
        }
        self.set.insert(address.clone());
        self.order.push_back(address);
    }

    fn contains(&self, address: &str) -> bool {
        self.set.contains(address)
    }
}

impl Default for Addresses {
    fn default() -> Addresses {
        Addresses::new(MOST_ANSWERED_ADDRESSES)
    }
}

/// An address as navigations are compared: without its fragment, which the network does not
/// fetch and which a redirect may carry over from the address that led to it.
pub fn navigation_key(url: &ServoUrl) -> String {
    let text = url.as_str();
    text.split_once('#')
        .map_or(text, |(before, _)| before)
        .to_owned()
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
    refusals: Vec<Refusal>,
    refused: usize,
    /// The addresses of the pages that the constellation has put into this process. A
    /// navigation of the process is for one of these, or for one that the network's answer led
    /// to ([`answered`](Held::answered)), and for no other (check 8).
    named: Addresses,
    /// The addresses that the network said a navigation of this process was for or led to: the
    /// address of a response (`final_url`) and the one it redirects to (`location_url`). The
    /// network's word, not the process's.
    answered: Addresses,
    /// The pipelines that the constellation has put into this process and has not closed.
    pipelines: HashMap<PipelineId, HeldPipeline>,
    /// The ones that it closed lately, with their web views, the oldest first.
    released: VecDeque<(PipelineId, WebViewId)>,
    /// The namespace of the pipeline and browsing context numbers that the process makes for
    /// itself, for the iframes of its own pages. No other process has it.
    own_namespace: Option<u32>,
}

impl Default for Held {
    fn default() -> Held {
        Held {
            sites: HashSet::new(),
            file_page: false,
            last_user_action: None,
            bottles: HashSet::new(),
            client_storage_gate: None,
            refusals: Vec::new(),
            refused: 0,
            named: Addresses::new(MOST_NAMED_ADDRESSES),
            answered: Addresses::default(),
            pipelines: HashMap::new(),
            released: VecDeque::new(),
            own_namespace: None,
        }
    }
}

/// The record of one content process. Made when the process is made; dropped with it.
pub struct ProcessRecord {
    label: String,
    held: Mutex<Held>,
    /// Whether refusals are written to standard error. Tests that refuse on purpose in a
    /// program that is also run by hand may turn it off.
    log: bool,
}

impl ProcessRecord {
    /// A record for the content process that `label` names. It holds nothing yet.
    pub fn new(label: impl Into<String>) -> Arc<ProcessRecord> {
        Arc::new(ProcessRecord {
            label: label.into(),
            held: Mutex::default(),
            log: true,
        })
    }

    /// A record whose refusals are kept and counted but not written to standard error.
    pub fn quiet(label: impl Into<String>) -> Arc<ProcessRecord> {
        Arc::new(ProcessRecord {
            label: label.into(),
            held: Mutex::default(),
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
    /// that address from now on, and a `file:` page if the address is one, and the address is
    /// **named**: the process may navigate to it (check 8). This is the only way that a process
    /// is given an address to navigate to, other than the network's answer to one of those
    /// ([`hold_answer`](ProcessRecord::hold_answer)).
    pub fn hold_url(&self, url: &ServoUrl) {
        let mut held = self.held();
        held.named.insert(navigation_key(url));
        Self::hold_site(&mut held, url);
    }

    /// The network's answer to a navigation of this process names `url`: the address of the
    /// response, or the one that it redirects to. The process holds the site of that address
    /// from now on, and may follow the redirect to it. What is answered is the network's word:
    /// a process cannot make it up, because only a navigation to an address that the
    /// constellation named, or that an earlier answer named, is passed on to the network.
    ///
    /// Only `http` and `https` addresses count. A redirect is a server's to send, and a server
    /// can send any address, a `file:` one included: that gives the process no `file:` page (the
    /// constellation alone puts one into a process, with [`hold_url`](ProcessRecord::hold_url)),
    /// and no address that a redirect may be followed to.
    pub fn hold_answer(&self, url: &ServoUrl) {
        if !matches!(url.scheme(), "http" | "https") {
            return;
        }
        let mut held = self.held();
        held.answered.insert(navigation_key(url));
        if let Some(site) = registered_domain_name(url) {
            held.sites.insert(site);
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
            });
    }

    /// The constellation closed `pipeline`. The process may still name it for a while (it has
    /// not heard yet), and then no longer.
    pub fn release_pipeline(&self, pipeline: PipelineId) {
        let mut held = self.held();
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
        held.own_namespace == Some(pipeline.namespace_id.0)
    }

    /// Whether the process made the number `pipeline` itself: it is in the process's own
    /// namespace. A page of an iframe that the process makes has one.
    pub fn made_pipeline(&self, pipeline: PipelineId) -> bool {
        Self::made_by_process(&self.held(), pipeline)
    }

    /// The same for a browsing context: the process makes one for each iframe of its pages.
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
            (held.own_namespace == Some(namespace) && Self::knows_webview(&held, webview))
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
    pub fn hold_answer_for_pipeline(&self, pipeline: PipelineId, url: &ServoUrl) {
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

    /// Whether a navigation of this process may be for `url`: the constellation put a page at
    /// that address into the process, or the network's answer to such a navigation named it.
    pub fn may_navigate_to(&self, url: &ServoUrl) -> bool {
        let key = navigation_key(url);
        let held = self.held();
        held.named.contains(&key) || held.answered.contains(&key)
    }

    /// Whether the network has answered a navigation of this process with a redirect to `url`
    /// (or with a response at that address).
    pub fn was_answered_with(&self, url: &ServoUrl) -> bool {
        self.held().answered.contains(&navigation_key(url))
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

    /// Keep the sending end of this process's client-storage gate.
    pub(crate) fn set_client_storage_gate(&self, gate: GenericSender<ClientStorageThreadMessage>) {
        self.held().client_storage_gate = Some(gate);
    }

    pub(crate) fn client_storage_gate(&self) -> Option<GenericSender<ClientStorageThreadMessage>> {
        self.held().client_storage_gate.clone()
    }

    /// The process is gone, or going: let go of what keeps its gates alive.
    pub fn close(&self) {
        self.held().client_storage_gate = None;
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

    #[test]
    fn a_navigation_is_for_a_named_address_or_one_that_the_network_named() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("http://a.example/page.html#top"));
        // The fragment is not part of what is fetched.
        assert!(record.may_navigate_to(&url("http://a.example/page.html")));
        assert!(record.may_navigate_to(&url("http://a.example/page.html#other")));
        // The site is held, but the address is not named.
        assert!(record.holds_site_of_url(&url("http://a.example/other.html")));
        assert!(!record.may_navigate_to(&url("http://a.example/other.html")));
        assert!(!record.may_navigate_to(&url("http://b.example/")));
        // The network's answer names the address that a redirect led to, and the site.
        record.hold_answer(&url("http://b.example/landing"));
        assert!(record.may_navigate_to(&url("http://b.example/landing")));
        assert!(record.was_answered_with(&url("http://b.example/landing")));
        assert!(!record.was_answered_with(&url("http://a.example/page.html")));
        assert!(record.holds_site_of_url(&url("http://b.example/other")));
        assert!(!record.may_navigate_to(&url("http://b.example/other")));
    }

    #[test]
    fn an_answer_that_is_not_http_gives_no_file_page_and_no_address() {
        let record = ProcessRecord::quiet("test");
        record.hold_url(&url("http://a.example/"));
        record.hold_answer(&url("file:///etc/passwd"));
        record.hold_answer(&url("javascript:alert(1)"));
        assert!(!record.holds_file_page());
        assert!(!record.may_navigate_to(&url("file:///etc/passwd")));
        assert!(!record.was_answered_with(&url("file:///etc/passwd")));
    }

    #[test]
    fn the_oldest_address_is_forgotten_first() {
        let record = ProcessRecord::quiet("test");
        for number in 0..MOST_ANSWERED_ADDRESSES + 10 {
            record.hold_answer(&url(&format!("http://a.example/{number}")));
        }
        assert!(!record.was_answered_with(&url("http://a.example/0")));
        assert!(record.was_answered_with(&url(&format!(
            "http://a.example/{}",
            MOST_ANSWERED_ADDRESSES + 9
        ))));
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
