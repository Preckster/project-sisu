// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the engine does for the find bar (rules FP5 and FP9 of
//! `docs/design/ux/find-and-zoom.md`): the page is searched with two scripts
//! ([`crate::find::script`]), run in the page of the tab that is shown. The engine has no call
//! of its own for finding text, and none is added.
//!
//! A script's answer comes while the engine is spinning, and the engine cannot be given another
//! script then (it is borrowed). So the step that follows an answer is put in a queue
//! ([`Step`]) and is run when [`Engine::spin`] has come back.

use std::rc::{Rc, Weak};

use super::{Engine, JSValue, Shared, WebView};
use crate::find::matcher::Place;
use crate::find::{Answer, Ask, matcher, script};

/// What is to be done next for a question, after an answer of the page.
pub(super) enum Step {
    /// Read the text of the page and look for the typed text in it.
    Read {
        webview: WebView,
        document: u64,
        ask: Ask,
        /// Whether the page may be read again if it has changed in between.
        may_retry: bool,
    },
    /// Select the match, which the page is told only by its place.
    Select {
        webview: WebView,
        document: u64,
        ask: Ask,
        place: Place,
        /// The number of the match that is selected, and how many there are.
        index: usize,
        total: usize,
        may_retry: bool,
    },
}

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

    /// Runs the steps that answers of the page have asked for. Called when the engine has
    /// spun, which is when it can be given a script again.
    pub(super) fn run_find_steps(&self) {
        for view in &self.views {
            let steps = view.shared.find_steps.take();
            for step in steps {
                let shared = Rc::downgrade(&view.shared);
                match step {
                    Step::Read {
                        webview,
                        document,
                        ask,
                        may_retry,
                    } => read_text(webview, shared, document, ask, may_retry),
                    Step::Select {
                        webview,
                        document,
                        ask,
                        place,
                        index,
                        total,
                        may_retry,
                    } => select(
                        webview,
                        shared,
                        document,
                        ask,
                        place,
                        (index, total),
                        may_retry,
                    ),
                }
            }
        }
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

/// Puts the next step in the queue, unless the document it is for is gone.
fn then(shared: &Weak<Shared>, document: u64, step: Step) {
    let Some(shared) = shared.upgrade() else {
        return;
    };
    if shared.document.get() != document {
        return;
    }
    shared.find_steps.borrow_mut().push(step);
    shared.changed();
}

/// The first step of a search: the page is asked for its text, with a script that has nothing of
/// the question in it. The text is searched here; with a match, the second step selects it.
fn read_text(webview: WebView, shared: Weak<Shared>, document: u64, ask: Ask, may_retry: bool) {
    let next = webview.clone();
    webview.evaluate_javascript(script::collect_source(), move |result| {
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
        let place = found[index];
        let total = found.len();
        let step = Step::Select {
            webview: next,
            document,
            ask,
            place,
            index,
            total,
            may_retry,
        };
        then(&shared, document, step);
    });
}

/// The second step: the match is selected by its place, which is all that the page is told.
fn select(
    webview: WebView,
    shared: Weak<Shared>,
    document: u64,
    ask: Ask,
    place: Place,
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
                let step = Step::Read {
                    webview: again,
                    document,
                    ask,
                    may_retry: false,
                };
                then(&shared, document, step);
            },
            script::Selected::Stale | script::Selected::No => {
                answer_with(&shared, document, ask.id, None);
            },
        }
    });
}
