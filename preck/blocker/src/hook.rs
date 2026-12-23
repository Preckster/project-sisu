// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The blocker joined to the engine's request path (BQ1, BQ2, BQ3, BQ5, BQ6, BQ8, BQ12).
//!
//! The engine asks the window about every request that passes through `main_fetch`, before it
//! hands the request on by its scheme (`components/net/request_interceptor.rs`): the window's
//! delegate gets a [`servo::WebResourceLoad`]. [`Hook::intercept`] is what the delegate's
//! `load_web_resource` calls. If the blocker stops the request, the load is cancelled, which is a
//! network error for the page and sends nothing: no connection, no lookup of the host's name, no
//! preflight (BQ8: `http_fetch` makes a preflight only after `main_fetch` has asked). If it lets
//! the request go, the load is dropped untouched and the engine goes on.
//!
//! What the engine tells the window about a request (`WebResourceRequest`, issue #249) is used
//! as follows:
//!
//! - `is_reading_ahead` and `is_background_refresh` give the [`Cause`] of the request, so a stop
//!   made while reading ahead or for a refresh is not counted (BQ3, BQ6);
//! - `redirect_url` is the address a redirect points to: for a request that follows a redirect,
//!   the blocker is asked about that address and not about the request's first one (the site
//!   button's rule SN6);
//! - `keeps_connection_open` makes the request one for a connection kept open (a WebSocket),
//!   whose address the engine turned into an `http` one;
//! - `is_already_refused` means that nothing will be sent whatever is answered: the blocker is
//!   not asked, and nothing is counted (BQ12).
//!
//! The page of a request is its referrer, and the address of the tab's page that the engine
//! gives (`page_url`) when the referrer is empty: the engine applies the page's referrer policy
//! first, so `no-referrer` (which a tracker can ask for itself) leaves the referrer empty, and a
//! rule `$third-party` or `$domain=` must still see another site's request as one. `page_url`
//! comes from the document that made the request, not from the tab: the tab's address is the
//! last that the window was told, and it names the previous page until the move to a new one is
//! reported (issue #389), so a request of the new page, asked about in that time, would be
//! judged against the old one. The tab's address is used only for a request that no document
//! made, which has no `page_url`.
//!
//! A request whose tab has been closed, or that names none, reaches the window through
//! `ServoDelegate::load_web_resource` and is asked about in the same way (issue #787). The tab's
//! address is then the one that the window remembered when the tab was closed. If no page is
//! known at all, the request is judged as another site's (`request::UNKNOWN_PAGE`). The
//! window's own download is not asked about (`is_own_download`): no page causes it.
//!
//! Still not told by the engine: that a request is a service worker's (the feature is off,
//! BQ10).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use content_security_policy::Destination;
use servo::{WebResourceLoad, WebResourceRequest, WebResourceResponse};

use crate::blocker::Blocker;
use crate::policy::Cause;
use crate::request::{Answer, Question, RequestKind, page_for, tab_page_for};

/// A question the hook has put to the blocker, with the answer. Kept for the page test and for
/// whoever has to find out why a request was stopped.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Asked {
    pub question: Question,
    pub answer: Answer,
    /// The engine says that the request follows a redirect, and the question is about the address
    /// the redirect points to.
    pub is_redirect: bool,
    pub cause: Cause,
}

/// How many questions the hook remembers: the last ones. A session of any length holds no more.
pub const ASKED_KEPT: usize = 512;

/// Says, for the address of the page that causes a request, whether blocking is off for it (the
/// site button's rules SW1 and SE4). It is called for every request that would be asked about.
pub type Exception = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// The blocker, as the window's delegate uses it.
#[derive(Clone)]
pub struct Hook {
    blocker: Blocker,
    asked: Arc<Mutex<VecDeque<Asked>>>,
    exception: Option<Exception>,
}

impl Hook {
    pub fn new(blocker: Blocker) -> Hook {
        Hook {
            blocker,
            asked: Arc::new(Mutex::new(VecDeque::new())),
            exception: None,
        }
    }

    /// The same hook, with a way to say that blocking is off for the page of the tab that
    /// causes a request: the tab's own page, not the page of a frame inside it (the site
    /// button's rule SW1). Such a request is not put to the blocker, which needs no notion of
    /// an exception for a site (rule SE4: the switch is carried out by not asking), and it is
    /// let go without a trace in [`Hook::asked`].
    pub fn with_exception(mut self, exception: Exception) -> Hook {
        self.exception = Some(exception);
        self
    }

    pub fn blocker(&self) -> &Blocker {
        &self.blocker
    }

    /// The last [`ASKED_KEPT`] questions asked, in order.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    /// Answers one load. `tab` is the address of the tab's document: it is the page of a request
    /// whose referrer the engine left empty. Call it from `WebViewDelegate::load_web_resource`,
    /// and from `ServoDelegate::load_web_resource`, which is asked about the requests of a page
    /// whose tab has been closed (`tab` is then the page it showed last, if remembered) and
    /// about those that name no tab.
    pub fn intercept(&self, load: WebResourceLoad, tab: Option<&str>) -> Answer {
        self.intercept_asked(load, tab)
            .map_or(Answer::LetGo, |asked| asked.answer)
    }

    /// Like [`Hook::intercept`], and says what was asked and answered, so that the window can
    /// count the stops (the site button's rule SE3). `None` if the blocker was not asked: the
    /// tab's own document (BQ5), a request that is already refused (BQ12), the window's own
    /// download, or a page for which blocking is off ([`Hook::with_exception`]).
    pub fn intercept_asked(&self, load: WebResourceLoad, tab: Option<&str>) -> Option<Asked> {
        // BQ5: the tab's own document; BQ12: a request that is already refused.
        let question = question_for(&load.request, tab)?;
        // The switch follows the tab's own page (the site button's rule SW1): a frame of another
        // site inside the page is stopped or let go with the page, not with the frame's site.
        // `question.page` is the referrer, which is the blocker's own business (the
        // third-party test); the exception asks about the tab, or about the referrer if the
        // tab's address is not known.
        // The tab's page is the one that the document that made the request names (`page_url`),
        // and the tab's address only if none did: the tab's address is the previous page's while
        // the tab moves to a new one (issue #389), and a switch that is off for the previous
        // page must not decide for the new one.
        let page_url = load.request.page_url.as_ref().map(|url| url.as_str());
        if self
            .exception
            .as_ref()
            .is_some_and(|off| off(tab_page_for(page_url, tab, &question.page)))
        {
            return None;
        }
        let answer = self.blocker.ask(&question);
        let entry = Asked {
            question,
            answer,
            is_redirect: load.request.is_redirect,
            cause: cause_of(&load.request),
        };
        {
            let mut asked = self
                .asked
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if asked.len() >= ASKED_KEPT {
                asked.pop_front();
            }
            asked.push_back(entry.clone());
        }
        if answer == Answer::Stop {
            let url = load.request.url.clone().into_url();
            load.intercept(WebResourceResponse::new(url)).cancel();
        }
        Some(entry)
    }
}

/// Why the request was made (BQ3, BQ6).
pub fn cause_of(request: &WebResourceRequest) -> Cause {
    if request.is_reading_ahead {
        Cause::ReadAhead
    } else if request.is_background_refresh {
        Cause::Refresh
    } else {
        // A service worker's request is not told apart; the feature is off.
        Cause::Page
    }
}

/// The question for a request, or `None` if the blocker is not asked: the tab's own document
/// (BQ5), a request that the engine has already refused (BQ12), or the window's own download.
///
/// Whether it is the tab's own document is the engine's word (`is_for_main_frame`: a navigation
/// of the tab's page). `destination` is not enough: a frame that follows a link is for a document
/// too, and so is any request of a process that says so.
pub fn question_for(request: &WebResourceRequest, tab: Option<&str>) -> Option<Question> {
    if request.is_for_main_frame || request.is_already_refused || request.is_own_download {
        return None;
    }
    // A request that follows a redirect is asked about by the address the redirect points to
    // (the site button's rule SN6); its first address was asked about already.
    let address = match (&request.redirect_url, request.is_redirect) {
        (Some(target), true) => target.as_str(),
        _ => request.url.as_str(),
    };
    // The page that causes the request is its referrer. The engine leaves it empty under some
    // referrer policies, and then the page is the one that the document says (`page_url`), and
    // only for a request that no document made, the tab's address (`page_for`).
    let page = page_for(
        request.referrer_url.as_ref().map(|url| url.as_str()),
        request.page_url.as_ref().map(|url| url.as_str()),
        tab,
    );
    let kind = if request.keeps_connection_open {
        RequestKind::Connection
    } else {
        kind_of(request.destination)
    };
    Some(Question::new(address, kind, page))
}

/// What a request is for, from the engine's word for it (the site button's rule SE1 and BQ11).
pub fn kind_of(destination: Destination) -> RequestKind {
    if destination.is_script_like() {
        return RequestKind::Script;
    }
    match destination {
        Destination::Image => RequestKind::Image,
        // A document that is not the tab's own is a frame's: one that followed a link in it.
        Destination::IFrame | Destination::Frame | Destination::Document => RequestKind::Frame,
        Destination::Style => RequestKind::Stylesheet,
        Destination::Font => RequestKind::Font,
        Destination::Audio | Destination::Video | Destination::Track => RequestKind::Media,
        Destination::Report => RequestKind::Report,
        // Nothing in the destination: a script's `fetch` or request in the background.
        Destination::None => RequestKind::Background,
        _ => RequestKind::Other,
    }
}
