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

use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use net_traits::pub_domains::{reg_suffix, registered_domain_name};
use servo_base::generic_channel::GenericSender;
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
