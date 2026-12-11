// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The blocker joined to the engine's request path (BQ1, BQ2, BQ5, BQ8).
//!
//! The engine asks the window about every request that passes through `main_fetch`, before it
//! hands the request on by its scheme (`components/net/request_interceptor.rs`): the window's
//! delegate gets a [`servo::WebResourceLoad`]. [`Hook::intercept`] is what the delegate's
//! `load_web_resource` calls. If the blocker stops the request, the load is cancelled, which is a
//! network error for the page and sends nothing: no connection, no lookup of the host's name, no
//! preflight (BQ8: `http_fetch` makes a preflight only after `main_fetch` has asked). If it lets
//! the request go, the load is dropped untouched and the engine goes on.
//!
//! **What the engine does not tell the window yet** (issue #249; the document's section 11):
//!
//! - whether the request is reading ahead or a background refresh (BQ3, BQ6): every request is
//!   handed over as [`Cause::Page`], so these are stopped correctly and counted wrongly;
//! - the address a redirect points to: the window is handed the request's first address, so a
//!   redirect is asked about again with the address it started from (`is_redirect` says so);
//! - a mark for a request the engine has already refused (BQ12);
//! - a connection kept open (it arrives as a request for something else);
//! - which document of the tab the request belongs to, and the page of a request that has no
//!   referrer.
//!
//! Each of these is marked where it is used with `#249`.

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
    /// The engine says that the request is a redirect (`WebResourceRequest::is_redirect`).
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
            // BQ5: the tab's own document, and what the library cannot name, is let go.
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
                // #249: the engine does not say whether it is reading ahead or refreshing.
                cause: Cause::Page,
            });
        if answer == Answer::Stop {
            let url = load.request.url.clone().into_url();
            load.intercept(WebResourceResponse::new(url)).cancel();
        }
        answer
    }
}

/// The question for a request, or `None` if the blocker is not asked (BQ5: the tab's own
/// document).
pub fn question_for(request: &WebResourceRequest) -> Option<Question> {
    if request.is_for_main_frame || request.destination == Destination::Document {
        return None;
    }
    let address = request.url.as_str();
    // The page that causes the request is its referrer. It can be empty, and then the request
    // is asked about as the request's own site's (#249: "which document of the tab").
    let page = request
        .referrer_url
        .as_ref()
        .map(|url| url.as_str())
        .unwrap_or(address);
    Some(Question::new(address, kind_of(request.destination), page))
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
        // #249: a connection kept open arrives as one of these, with its scheme turned into
        // `http`; the window is not told that it is one.
        _ => RequestKind::Other,
    }
}
