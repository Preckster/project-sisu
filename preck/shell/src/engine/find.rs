// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the engine does for the find bar (rules FP5 and FP9 of
//! `docs/design/ux/find-and-zoom.md`): the page is searched with a script
//! ([`crate::find::script`]), run in the page of the tab that is shown. The engine has no call
//! of its own for finding text, and none is added.

use std::rc::{Rc, Weak};

use super::{Engine, JSValue, Shared, WebView};
use crate::find::{Answer, Ask, matcher, script};

impl Engine {
    /// Searches the page that is shown for what the question says, selects the match and scrolls
    /// to it. The answer comes with a later [`Engine::spin`], and is taken with
    /// [`Engine::take_found`].
    ///
    /// The typed text stays in the window (rule FP9): a first script reads the text of the page,
    /// the text is found in that here, and a second script is given only the place of the match
    /// to select.
    pub fn find(&self, ask: &Ask) {
        let view = self.view();
        // An answer from a document that has been replaced since is for a page that is gone.
        let document = view.shared.document.get();
        read_text(
            view.webview.clone(),
            Rc::downgrade(&view.shared),
            document,
            ask.clone(),
            true,
        );
    }

    /// The answers to the questions of [`Engine::find`] that the page of the shown tab has given
    /// since the last call, with the number of the question each answers, in the order they came.
    pub fn take_found(&self) -> Vec<(u64, Option<Answer>)> {
        self.view().shared.found.take()
    }

    /// Runs a script in the page that is shown and keeps its answer, as text, for
    /// [`Engine::take_read`]. For the page tests, which read back what the script of the find
    /// bar did to the page (the selection and the scroll) and the zoom that the page has; the
    /// window does not use it.
    pub fn read(&self, script: &str) {
        let view = self.view();
        let shared = Rc::downgrade(&view.shared);
        view.webview.evaluate_javascript(script, move |result| {
            let Some(shared) = shared.upgrade() else {
                return;
            };
            let text = match result {
                Ok(JSValue::String(text)) => text,
                Ok(JSValue::Number(number)) => number.to_string(),
                Ok(JSValue::Boolean(flag)) => flag.to_string(),
                other => format!("{other:?}"),
            };
            shared.read.borrow_mut().push(text);
            shared.changed();
        });
    }

    /// The answers of [`Engine::read`] since the last call, in order.
    pub fn take_read(&self) -> Vec<String> {
        self.view().shared.read.take()
    }
}

/// Gives the answer to a question to the window, unless the document it was asked of is gone.
fn answer_with(shared: &Weak<Shared>, document: u64, id: u64, answer: Option<Answer>) {
    let Some(shared) = shared.upgrade() else {
        return;
    };
    if shared.document.get() != document {
        return;
    }
    shared.found.borrow_mut().push((id, answer));
    shared.changed();
}

/// The first step of a search: the page is asked for its text, with a script that has nothing of
/// the question in it. The text is searched here; with a match, the second step selects it.
fn read_text(webview: WebView, shared: Weak<Shared>, document: u64, ask: Ask, may_retry: bool) {
    let next = webview.clone();
    webview.evaluate_javascript(script::collect_source(), move |result| {
        let Some(live) = shared.upgrade() else {
            return;
        };
        if live.document.get() != document {
            return;
        }
        drop(live);
        let Ok(JSValue::String(text)) = result else {
            answer_with(&shared, document, ask.id, None);
            return;
        };
        let found = matcher::search(&text, &ask.query, script::MOST_MATCHES);
        if found.is_empty() {
            let none = Answer {
                total: 0,
                index: None,
            };
            answer_with(&shared, document, ask.id, Some(none));
            return;
        }
        let index = matcher::choose(found.len(), ask.current, ask.step);
        let total = found.len();
        select(next, shared, document, ask, found[index], (index, total), may_retry);
    });
}

/// The second step: the match is selected by its place, which is all that the page is told.
fn select(
    webview: WebView,
    shared: Weak<Shared>,
    document: u64,
    ask: Ask,
    place: matcher::Place,
    (index, total): (usize, usize),
    may_retry: bool,
) {
    let again = webview.clone();
    webview.evaluate_javascript(script::select_source(&place), move |result| {
        let selected = match result {
            Ok(JSValue::String(text)) => script::parse_selected(&text),
            _ => script::Selected::No,
        };
        match selected {
            script::Selected::Yes => {
                let answer = Answer {
                    total,
                    index: Some(index),
                };
                answer_with(&shared, document, ask.id, Some(answer));
            },
            // The page changed between the two scripts: read it once more.
            script::Selected::Stale if may_retry => {
                read_text(again, shared, document, ask, false);
            },
            script::Selected::Stale | script::Selected::No => {
                answer_with(&shared, document, ask.id, None);
            },
        }
    });
}
