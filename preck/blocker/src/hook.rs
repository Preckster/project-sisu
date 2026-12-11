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
//! Still not told by the engine: which document of the tab a request belongs to, and a service
//! worker's request (the feature is off, BQ10).

use std::sync::{Arc, Mutex};

use content_security_policy::Destination;
use servo::{WebResourceLoad, WebResourceRequest, WebResourceResponse};

use crate::blocker::Blocker;
use crate::policy::Cause;
use crate::request::{Answer, Question, RequestKind};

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

/// The blocker, as the window's delegate uses it.
#[derive(Clone)]
pub struct Hook {
    blocker: Blocker,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl Hook {
    pub fn new(blocker: Blocker) -> Hook {
        Hook {
            blocker,
            asked: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn blocker(&self) -> &Blocker {
        &self.blocker
    }

    /// Every question asked so far, in order.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Answers one load. Call it from `WebViewDelegate::load_web_resource` and from
    /// `ServoDelegate::load_web_resource`.
    pub fn intercept(&self, load: WebResourceLoad) -> Answer {
        let Some(question) = question_for(&load.request) else {
            // BQ5: the tab's own document; BQ12: a request that is already refused.
            return Answer::LetGo;
        };
        let answer = self.blocker.ask(&question);
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(Asked {
                question,
                answer,
                is_redirect: load.request.is_redirect,
                cause: cause_of(&load.request),
            });
        if answer == Answer::Stop {
            let url = load.request.url.clone().into_url();
            load.intercept(WebResourceResponse::new(url)).cancel();
        }
        answer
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
/// (BQ5), or a request that the engine has already refused (BQ12).
pub fn question_for(request: &WebResourceRequest) -> Option<Question> {
    if request.is_for_main_frame ||
        request.destination == Destination::Document ||
        request.is_already_refused
    {
        return None;
    }
    // A request that follows a redirect is asked about by the address the redirect points to
    // (the site button's rule SN6); its first address was asked about already.
    let address = match (&request.redirect_url, request.is_redirect) {
        (Some(target), true) => target.as_str(),
        _ => request.url.as_str(),
    };
    // The page that causes the request is its referrer. It can be empty, and then the request
    // is asked about as the request's own site's.
    let page = request
        .referrer_url
        .as_ref()
        .map(|url| url.as_str())
        .unwrap_or(address);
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
        Destination::IFrame | Destination::Frame => RequestKind::Frame,
        Destination::Style => RequestKind::Stylesheet,
        Destination::Font => RequestKind::Font,
        Destination::Audio | Destination::Video | Destination::Track => RequestKind::Media,
        Destination::Report => RequestKind::Report,
        // Nothing in the destination: a script's `fetch` or request in the background.
        Destination::None => RequestKind::Background,
        _ => RequestKind::Other,
    }
}
