// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the count counts, and the list behind "Show" (sections 6 and 8 of
//! `docs/design/ux/site-button.md`: rules SN1 to SN9 and SL2 to SL7).
//!
//! The counter belongs to a tab. It is told what happens to the tab's page (a new document, a
//! switch, a request the blocker answered) and keeps, for the document on screen, how many
//! requests were stopped and, grouped by the site they were going to, which addresses. It is
//! kept in memory only and never sent anywhere (rule SN9, SL7).
//!
//! Which stops are counted is `preck_blocker::policy::counted` (BQ3, BQ6, BQ10); this file adds
//! them up. Nothing here knows about Iced or the engine.

use std::collections::BTreeMap;

use preck_blocker::policy::{Cause, counted};
use preck_blocker::{Answer, RequestKind};
use url::Url;

use crate::{site, strings};

/// At most this many different addresses are kept for a page (rule SL6). The count goes on.
pub const LISTED_AT_MOST: usize = 200;

/// What a request is for, in the words of the list (rule SL3).
pub fn kind_word(kind: RequestKind) -> &'static str {
    match kind {
        RequestKind::Script => "script",
        RequestKind::Image => "image",
        RequestKind::Frame => "frame",
        RequestKind::Stylesheet => "style sheet",
        RequestKind::Font => "font",
        RequestKind::Media => "media",
        RequestKind::Background => "background request",
        RequestKind::Connection => "connection",
        RequestKind::Report => "report",
        RequestKind::Other => "something else",
    }
}

/// An address that was asked for and stopped, once or more.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    pub kind: RequestKind,
    pub address: String,
    /// How many times it was asked for; shown when more than one (rule SL3).
    pub times: u32,
}

/// The requests that were going to one site (rule SL2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub site: String,
    pub count: u32,
    pub entries: Vec<Entry>,
}

/// What was blocked on the document on screen.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Page {
    count: u32,
    groups: Vec<Group>,
    /// How many different addresses are in `groups`.
    listed: usize,
    /// Requests for an address that is not listed, because the list was full (rule SL6).
    unlisted: u32,
}

impl Page {
    /// Adds a stop to the count and to the list.
    fn add(&mut self, on_page: u32, kind: RequestKind, address: &str) {
        self.count += on_page;
        let site = request_site(address);
        let at = match self.groups.iter().position(|group| group.site == site) {
            Some(at) => at,
            None => {
                self.groups.push(Group {
                    site,
                    count: 0,
                    entries: Vec::new(),
                });
                self.groups.len() - 1
            },
        };
        let group = &mut self.groups[at];
        group.count += on_page;
        if let Some(entry) = group
            .entries
            .iter_mut()
            .find(|entry| entry.kind == kind && entry.address == address)
        {
            entry.times += 1;
        } else if self.listed < LISTED_AT_MOST {
            group.entries.push(Entry {
                kind,
                address: address.to_owned(),
                times: 1,
            });
            self.listed += 1;
        } else {
            self.unlisted += 1;
        }
    }
}

/// Which document asked for something, as the engine numbers them.
pub type Document = (u32, u32);

/// The counter of one tab.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Counter {
    page: Page,
    /// The document of `page`, once one was named.
    document: Option<Document>,
    /// What was counted since for other documents, also in `page`: a new document's first
    /// requests can come before it is announced, and are then its count.
    early: BTreeMap<Document, Page>,
    /// Documents that were put aside whole, to be brought back as they were left (rule SN3).
    aside: Vec<Page>,
    /// Every stop that was counted, in every tab and in no tab (rule SN7).
    total: u64,
    /// Whether blocking is off for the site: then nothing is counted (rule SN8).
    off: bool,
}

impl Counter {
    pub fn new() -> Counter {
        Counter::default()
    }

    /// A new document replaces the one on screen: by a link, an address typed, or a reload (rule
    /// SN3). The count starts at nothing.
    pub fn new_document(&mut self) {
        self.page = Page::default();
        self.document = None;
        self.early.clear();
    }

    /// The same, where the new document is named: what was counted for it already stays.
    pub fn new_document_of(&mut self, document: Document) {
        let page = self.early.remove(&document).unwrap_or_default();
        self.new_document();
        self.page = page;
        self.document = Some(document);
    }

    /// The address changes and the document stays, as pages do when they change their own
    /// address. Nothing happens to the count (rule SN3).
    pub fn same_document(&mut self) {}

    /// The document is put aside whole, and a new one stands in its place.
    pub fn leave(&mut self) {
        self.aside.push(std::mem::take(&mut self.page));
    }

    /// The engine brought back a document exactly as it was left: its count comes back with it
    /// (rule SN3).
    pub fn restore(&mut self) {
        self.page = self.aside.pop().unwrap_or_default();
    }

    /// Blocking was turned on or off for the site. Turning it off clears the count and the list
    /// of the page, also in a tab that is not reloaded (rule SN8).
    pub fn blocking(&mut self, on: bool) {
        self.off = !on;
        if !on {
            self.page = Page::default();
            self.early.clear();
        }
    }

    /// The blocker was asked about a request of the page, and answered. `cause` says why the
    /// request was made (BQ3, BQ6, BQ10). Only a stop that `counted` counts adds to anything.
    pub fn answered(&mut self, cause: Cause, answer: Answer, kind: RequestKind, address: &str) {
        self.answered_of(None, cause, answer, kind, address);
    }

    /// The same, for a request that names its document.
    pub fn answered_of(
        &mut self,
        document: Option<Document>,
        cause: Cause,
        answer: Answer,
        kind: RequestKind,
        address: &str,
    ) {
        if self.off {
            return;
        }
        let counted = counted(cause, answer);
        self.total += u64::from(counted.in_total);
        if counted.on_page == 0 {
            return;
        }
        self.page.add(counted.on_page, kind, address);
        if let Some(document) = document &&
            self.document != Some(document)
        {
            let page = self.early.entry(document).or_default();
            page.add(counted.on_page, kind, address);
        }
    }

    /// How many requests were blocked on this page.
    pub fn count(&self) -> u32 {
        self.page.count
    }

    /// The total across tabs, for the new tab page (rule SN7).
    pub fn total(&self) -> u64 {
        self.total
    }

    /// The list behind "Show", as it is now (section 8).
    pub fn list(&self) -> BlockedList {
        let mut groups = self.page.groups.clone();
        // Rule SL2: the largest number first, and equal numbers in the order of the alphabet.
        groups.sort_by(|one, other| {
            other
                .count
                .cmp(&one.count)
                .then_with(|| one.site.cmp(&other.site))
        });
        BlockedList {
            count: self.page.count,
            groups,
            unlisted: self.page.unlisted,
        }
    }
}

/// The site that a request was going to: its site name (rule SL2). The addresses of connections
/// kept open may begin with `wss:` or `ws:`, which the engine writes as `https:` and `http:`.
pub fn request_site(address: &str) -> String {
    Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        .map_or_else(|| address.to_owned(), |host| site::name_of_host(&host))
}

/// The list as it stood when it was opened (rule SL5: the rows do not move while they are read).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockedList {
    /// How many requests were blocked in all.
    pub count: u32,
    pub groups: Vec<Group>,
    /// Requests for addresses that are not in the list (rule SL6).
    pub unlisted: u32,
}

impl BlockedList {
    /// The sentence over the rows: "11 requests to 3 sites were blocked on this page."
    pub fn summary(&self) -> String {
        strings::blocked_summary(self.count, self.groups.len() as u32)
    }

    /// The line under the rows when the list was full: "and 312 more that are not listed".
    pub fn not_listed(&self) -> Option<String> {
        (self.unlisted > 0).then(|| strings::and_more_not_listed(self.unlisted))
    }

    /// The list as plain text, for the button that copies it (rule SL4).
    pub fn as_text(&self) -> String {
        let mut text = self.summary();
        text.push('\n');
        for group in &self.groups {
            text.push_str(&format!("{}   {}\n", group.site, group.count));
            for entry in &group.entries {
                text.push_str(&format!(
                    "    {}   {}{}\n",
                    kind_word(entry.kind),
                    entry.address,
                    if entry.times > 1 {
                        format!("   {}", strings::times(entry.times))
                    } else {
                        String::new()
                    }
                ));
            }
        }
        if let Some(line) = self.not_listed() {
            text.push_str(&line);
            text.push('\n');
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One event of a tab's history, as the model's examples write them.
    enum Event {
        Load,
        Reload,
        SameDocument,
        Leave,
        Return,
        Switch(bool),
        /// What the blocker answered, and why the request was made.
        Request(Cause, Answer, RequestKind, String),
        /// The engine stopped it as mixed content, or the page's own rules did: the blocker is
        /// not involved, so nothing reaches the counter (rule SN2).
        Other,
    }
    use Event::*;

    const AD: &str = "https://ads.example.net/banner.js";

    fn stop(address: &str, kind: RequestKind) -> Event {
        Request(Cause::Page, Answer::Stop, kind, address.to_owned())
    }
    fn ad() -> Event {
        stop(AD, RequestKind::Script)
    }
    fn pixel(n: u32) -> Event {
        stop(
            &format!("https://tracker.example/pixel.gif?n={n}"),
            RequestKind::Image,
        )
    }
    fn beacon() -> Event {
        stop("https://tracker.example/collect", RequestKind::Background)
    }
    /// A stop that gave the page a harmless local copy: it counts as any stop.
    fn stand_in() -> Event {
        stop(
            "https://stats.example.com/analytics.js",
            RequestKind::Script,
        )
    }
    fn passed() -> Event {
        Request(
            Cause::Page,
            Answer::LetGo,
            RequestKind::Stylesheet,
            "https://example.org/style.css".to_owned(),
        )
    }

    fn run(events: Vec<Event>) -> Counter {
        let mut counter = Counter::new();
        for event in events {
            match event {
                Load | Reload => counter.new_document(),
                SameDocument => counter.same_document(),
                Leave => {
                    counter.leave();
                },
                Return => counter.restore(),
                Switch(on) => counter.blocking(on),
                Request(cause, answer, kind, address) => {
                    counter.answered(cause, answer, kind, &address);
                },
                Other => {},
            }
        }
        counter
    }

    #[test]
    fn every_row_of_the_table_of_section_6_3() {
        // On this page, and added to the total of all tabs.
        let table: Vec<(&str, Vec<Event>, u32, u64)> = vec![
            (
                "nothing the blocker stops",
                vec![Load, passed(), passed()],
                0,
                0,
            ),
            (
                "two stopped, one let through",
                vec![Load, ad(), passed(), pixel(1)],
                2,
                2,
            ),
            (
                "the same address three times",
                vec![Load, beacon(), beacon(), beacon()],
                3,
                3,
            ),
            ("a stand-in copy", vec![Load, stand_in()], 1, 1),
            (
                "sent with part of its address removed",
                vec![Load, passed()],
                0,
                0,
            ),
            ("stopped as mixed content", vec![Load, Other], 0, 0),
            (
                // A frame and a worker of the page are the page's: the engine does not say
                // which, and each is an ordinary stop.
                "from a frame and from a worker",
                vec![Load, ad(), ad(), ad()],
                3,
                3,
            ),
            (
                "from a service worker, which belongs to no tab",
                vec![
                    Load,
                    ad(),
                    Request(
                        Cause::ServiceWorker,
                        Answer::Stop,
                        RequestKind::Script,
                        AD.to_owned(),
                    ),
                ],
                1,
                2,
            ),
            (
                "reload: the count starts again",
                vec![Load, ad(), pixel(1), Reload, ad()],
                1,
                3,
            ),
            ("a link to another page", vec![Load, ad(), Load], 0, 1),
            (
                "the address changes, the document stays",
                vec![Load, ad(), SameDocument, pixel(1)],
                2,
                2,
            ),
            (
                "back to a document that was kept as it was left",
                vec![Load, ad(), pixel(1), Leave, Load, ad(), Return],
                2,
                3,
            ),
            (
                "blocking turned off for the site, and the page reloaded",
                vec![Load, ad(), pixel(1), Switch(false), Reload, ad(), pixel(2)],
                0,
                2,
            ),
        ];
        assert_eq!(table.len(), 13);
        for (what, events, on_page, in_total) in table {
            let counter = run(events);
            assert_eq!(counter.count(), on_page, "{what}: on this page");
            assert_eq!(counter.total(), in_total, "{what}: the total");
        }
    }

    #[test]
    fn a_stop_made_while_reading_ahead_or_for_a_refresh_counts_nothing() {
        // Rule SN5: the page asks for the file itself when it comes to the place, and that stop
        // counts; the stop made while reading ahead does not.
        let counter = run(vec![
            Load,
            Request(
                Cause::ReadAhead,
                Answer::Stop,
                RequestKind::Script,
                AD.to_owned(),
            ),
            Request(
                Cause::Refresh,
                Answer::Stop,
                RequestKind::Script,
                AD.to_owned(),
            ),
            Request(
                Cause::Page,
                Answer::Stop,
                RequestKind::Script,
                AD.to_owned(),
            ),
        ]);
        assert_eq!(counter.count(), 1);
        assert_eq!(counter.total(), 1);
    }

    #[test]
    fn turning_blocking_off_clears_the_list_and_turning_it_on_counts_again() {
        let mut counter = run(vec![Load, ad(), pixel(1)]);
        counter.blocking(false);
        assert_eq!(counter.count(), 0);
        assert!(counter.list().groups.is_empty());
        // Nothing is counted while it is off.
        counter.answered(Cause::Page, Answer::Stop, RequestKind::Script, AD);
        assert_eq!(counter.count(), 0);
        counter.blocking(true);
        counter.new_document();
        counter.answered(Cause::Page, Answer::Stop, RequestKind::Script, AD);
        assert_eq!(counter.count(), 1);
    }

    #[test]
    fn the_list_of_section_8_2() {
        let counter = run(vec![
            Load,
            ad(),
            pixel(1),
            pixel(2),
            beacon(),
            beacon(),
            beacon(),
            stand_in(),
            ad(),
            passed(),
            stop("https://cdn.example.net/track.js", RequestKind::Script),
            stop("wss://live.tracker.example/socket", RequestKind::Connection),
            stop("https://ads.example.net/frame.html", RequestKind::Frame),
        ]);
        assert_eq!(counter.count(), 11);
        let list = counter.list();
        assert_eq!(
            list.summary(),
            "11 requests to 3 sites were blocked on this page."
        );
        let rows: Vec<String> = list.as_text().lines().map(str::to_owned).collect();
        let expected = "\
11 requests to 3 sites were blocked on this page.
tracker.example   6
    image   https://tracker.example/pixel.gif?n=1
    image   https://tracker.example/pixel.gif?n=2
    background request   https://tracker.example/collect   3 times
    connection   wss://live.tracker.example/socket
example.net   4
    script   https://ads.example.net/banner.js   2 times
    script   https://cdn.example.net/track.js
    frame   https://ads.example.net/frame.html
example.com   1
    script   https://stats.example.com/analytics.js";
        let expected: Vec<&str> = expected.lines().collect();
        assert_eq!(rows, expected);
        let one = run(vec![Load, ad()]).list();
        assert_eq!(
            one.summary(),
            "1 request to 1 site was blocked on this page."
        );
    }

    #[test]
    fn equal_counts_are_in_the_order_of_the_alphabet() {
        let counter = run(vec![
            Load,
            stop("https://b.example/x.js", RequestKind::Script),
            stop("https://a.example/x.js", RequestKind::Script),
            stop("https://c.example/x.js", RequestKind::Script),
            stop("https://c.example/y.js", RequestKind::Script),
        ]);
        let sites: Vec<String> = counter.list().groups.into_iter().map(|g| g.site).collect();
        assert_eq!(sites, ["c.example", "a.example", "b.example"]);
    }

    #[test]
    fn the_list_has_an_end_and_the_count_goes_on() {
        let mut counter = Counter::new();
        counter.new_document();
        for n in 0..(LISTED_AT_MOST + 12) {
            counter.answered(
                Cause::Page,
                Answer::Stop,
                RequestKind::Image,
                &format!("https://tracker.example/{n}.gif"),
            );
        }
        // An address that is listed goes on being counted, and one that is not is counted as not
        // listed, however often it is asked for.
        counter.answered(
            Cause::Page,
            Answer::Stop,
            RequestKind::Image,
            "https://tracker.example/0.gif",
        );
        counter.answered(
            Cause::Page,
            Answer::Stop,
            RequestKind::Image,
            &format!("https://tracker.example/{}.gif", LISTED_AT_MOST + 11),
        );
        assert_eq!(counter.count() as usize, LISTED_AT_MOST + 14);
        let list = counter.list();
        assert_eq!(
            list.groups[0].entries.len(),
            LISTED_AT_MOST,
            "at most 200 different addresses are kept"
        );
        assert_eq!(list.unlisted, 13);
        assert_eq!(
            list.not_listed().as_deref(),
            Some("and 13 more that are not listed")
        );
    }

    #[test]
    fn a_list_of_a_page_with_nothing_blocked_is_empty() {
        let list = run(vec![Load, passed()]).list();
        assert!(list.groups.is_empty());
        assert_eq!(list.not_listed(), None);
    }
}
