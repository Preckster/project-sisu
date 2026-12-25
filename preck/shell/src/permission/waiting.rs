// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What waits for the window goes by the document that it is of. A page's script can ask for
//! something before the engine has announced its document: the request then waits for the
//! announcement, so that it is not judged by what the window keeps of the document before, nor
//! refused when that is cleared.

use std::collections::HashSet;
use std::hash::Hash;

/// The requests that the window has not taken yet, in the order they came.
pub struct Waiting<D, T> {
    requests: Vec<(Option<D>, T)>,
    announced: HashSet<D>,
}

impl<D, T> Default for Waiting<D, T> {
    fn default() -> Self {
        Waiting {
            requests: Vec::new(),
            announced: HashSet::new(),
        }
    }
}

impl<D: Copy + Eq + Hash, T> Waiting<D, T> {
    /// A request of the page itself names its document. A frame's names none: a frame that the
    /// constellation makes is made after the page it is in was announced.
    pub fn push(&mut self, document: Option<D>, request: T) {
        self.requests.push((document, request));
    }

    /// The engine announced this document.
    pub fn announce(&mut self, document: D) {
        self.announced.insert(document);
    }

    /// Takes the requests of frames and of announced documents. The others stay.
    pub fn take_ready(&mut self) -> Vec<T> {
        let (ready, early): (Vec<_>, Vec<_>) = std::mem::take(&mut self.requests)
            .into_iter()
            .partition(|(document, _)| {
                document.is_none_or(|document| self.announced.contains(&document))
            });
        self.requests = early;
        ready.into_iter().map(|(_, request)| request).collect()
    }
}

/// Takes from `items` those of other documents than `document`, which has just been announced.
/// Those of `document` itself stay, also when they came before the announcement.
pub fn take_of_others<D: PartialEq, T>(
    items: &mut Vec<T>,
    document: D,
    of: impl Fn(&T) -> D,
) -> Vec<T> {
    let (kept, others) = std::mem::take(items)
        .into_iter()
        .partition(|item| of(item) == document);
    *items = kept;
    others
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_that_came_before_its_document_waits_for_it() {
        let mut waiting = Waiting::default();
        waiting.announce('a');
        waiting.push(Some('b'), "of the new page");
        waiting.push(Some('a'), "of the old page");
        waiting.push(None, "of a frame");
        assert_eq!(waiting.take_ready(), ["of the old page", "of a frame"]);
        assert!(waiting.take_ready().is_empty());
        waiting.announce('b');
        assert_eq!(waiting.take_ready(), ["of the new page"]);
    }

    #[test]
    fn a_request_of_a_document_that_was_left_does_not_wait() {
        let mut waiting = Waiting::default();
        waiting.announce('a');
        waiting.announce('b');
        waiting.push(Some('a'), "late");
        assert_eq!(waiting.take_ready(), ["late"]);
    }

    #[test]
    fn a_new_document_keeps_its_own_watches_and_ends_the_others() {
        let mut watches = vec![('a', 1), ('b', 2)];
        let ended = take_of_others(&mut watches, 'b', |watch| watch.0);
        assert_eq!(ended, [('a', 1)]);
        assert_eq!(watches, [('b', 2)]);
    }
}
