// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What to do with a load that the page of a frame asks for. It is asked when the load is asked
//! for and again when the parent's event loop answers, as the page may have been left by then.

use script_traits::DocumentActivity;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum FrameLoad {
    /// The frame has left the page that asked: nothing is loaded.
    Drop,
    /// The parent's event loop is asked for the number of the new page, and told nothing else.
    AskParent,
    /// The parent's event loop is sent the load, as it is.
    SendToParent,
}

/// `parent_loop` says whether the page that asks runs in the parent's event loop, `source` is the
/// activity of that page, and `never_asked_for` says whether the address is one that a page of
/// another event loop has no load of: a `javascript:` URL (a page runs it itself and asks for the
/// load of what it gave, at its own address) or `about:srcdoc` (a network error for any
/// navigation but that of the `srcdoc` attribute). Neither is handed to the parent's event loop.
pub(crate) fn route_frame_load(
    parent_loop: bool,
    source: DocumentActivity,
    never_asked_for: bool,
) -> FrameLoad {
    if parent_loop {
        FrameLoad::SendToParent
    } else if source == DocumentActivity::Inactive || never_asked_for {
        FrameLoad::Drop
    } else {
        FrameLoad::AskParent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_was_left_loads_nothing_from_another_event_loop() {
        for never_asked_for in [false, true] {
            assert_eq!(
                route_frame_load(false, DocumentActivity::Inactive, never_asked_for),
                FrameLoad::Drop
            );
        }
    }

    #[test]
    fn a_frame_of_another_event_loop_asks_its_parent_for_a_number() {
        // `Active` is also what a frame inside a page that is kept in the history has.
        for source in [DocumentActivity::Active, DocumentActivity::FullyActive] {
            assert_eq!(route_frame_load(false, source, false), FrameLoad::AskParent);
        }
    }

    #[test]
    fn an_address_that_is_never_asked_for_is_not_handed_to_the_parent() {
        assert_eq!(
            route_frame_load(false, DocumentActivity::FullyActive, true),
            FrameLoad::Drop
        );
    }

    #[test]
    fn a_load_of_the_parents_event_loop_is_sent_to_it() {
        for source in [DocumentActivity::Inactive, DocumentActivity::FullyActive] {
            assert_eq!(
                route_frame_load(true, source, false),
                FrameLoad::SendToParent
            );
        }
    }
}
