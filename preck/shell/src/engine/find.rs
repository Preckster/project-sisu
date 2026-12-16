// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the engine does for the find bar (rules FP5 and FP9 of
//! `docs/design/ux/find-and-zoom.md`): the page is searched with a script
//! ([`crate::find::script`]), run in the page of the tab that is shown. The engine has no call
//! of its own for finding text, and none is added.

use std::rc::Rc;

use super::{Engine, JSValue};
use crate::find::{Answer, Ask, script};

impl Engine {
    /// Searches the page that is shown for what the question says, selects the match and scrolls
    /// to it. The answer comes with a later [`Engine::spin`], and is taken with
    /// [`Engine::take_found`].
    pub fn find(&self, ask: &Ask) {
        let view = self.view();
        let shared = Rc::downgrade(&view.shared);
        // An answer from a document that has been replaced since is for a page that is gone.
        let document = view.shared.document.get();
        let id = ask.id;
        view.webview
            .evaluate_javascript(script::source(ask), move |result| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                if shared.document.get() != document {
                    return;
                }
                let answer = match result {
                    Ok(JSValue::String(text)) => script::parse(&text),
                    _ => None,
                };
                shared.found.borrow_mut().push((id, answer));
                shared.changed();
            });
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
