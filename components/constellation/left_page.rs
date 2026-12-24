// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which page `DiscardLeftPage` may discard. The message comes from a content process, so the
//! sender decides nothing but that it sent it.

/// The top-level page above the frame `sender`, if that page may be discarded: it is not the one
/// that its tab shows, nor about to be, and a `GET` request loaded it. A frame can therefore not
/// reload the page that a person is looking at, nor have a form sent again. A top-level page that
/// was left may ask for itself, when too many tasks are held for it (issue #795).
///
/// `named_tab` is the tab that the message names and `tab_of` the one that holds a page: they
/// have to agree, or the page would be noted for loading again in the history of another tab.
/// `parent_of` names the page that holds a frame's page, `current_of` the page that the browsing
/// context of a page shows now (`None` if that is not known, which refuses), and `coming` the
/// pages that are about to be shown.
pub(crate) fn left_page_to_discard<Id: Copy + PartialEq, Tab: PartialEq>(
    sender: Id,
    named_tab: Tab,
    tab_of: impl Fn(Id) -> Option<Tab>,
    parent_of: impl Fn(Id) -> Option<Id>,
    current_of: impl Fn(Id) -> Option<Id>,
    coming: impl IntoIterator<Item = Id>,
    loaded_with_get: impl Fn(Id) -> bool,
) -> Option<Id> {
    if tab_of(sender) != Some(named_tab) {
        return None;
    }
    let mut top = sender;
    while let Some(parent) = parent_of(top) {
        top = parent;
    }
    let is_left = current_of(top).is_some_and(|current| current != top);
    let is_coming = coming.into_iter().any(|page| page == top);
    (is_left && !is_coming && loaded_with_get(top)).then_some(top)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Page 1 holds the frame 2, which holds the frame 3.
    fn parent_of(page: u32) -> Option<u32> {
        match page {
            2 => Some(1),
            3 => Some(2),
            _ => None,
        }
    }

    /// Asked by a message that names the tab 5, which holds every page.
    fn asked(
        sender: u32,
        current_of: impl Fn(u32) -> Option<u32>,
        coming: &[u32],
        loaded_with_get: impl Fn(u32) -> bool,
    ) -> Option<u32> {
        left_page_to_discard(
            sender,
            5,
            |_| Some(5),
            parent_of,
            current_of,
            coming.iter().copied(),
            loaded_with_get,
        )
    }

    #[test]
    fn a_frame_may_discard_the_page_above_it_that_was_left() {
        for frame in [2, 3] {
            assert_eq!(asked(frame, |_| Some(9), &[], |_| true), Some(1));
        }
    }

    #[test]
    fn the_page_that_is_shown_is_not_discarded() {
        for frame in [2, 3] {
            assert_eq!(asked(frame, Some, &[], |_| true), None);
        }
    }

    #[test]
    fn the_page_that_is_about_to_be_shown_is_not_discarded() {
        assert_eq!(asked(3, |_| Some(9), &[7, 1], |_| true), None);
    }

    #[test]
    fn a_page_of_which_nothing_is_known_is_not_discarded() {
        assert_eq!(asked(3, |_| None, &[], |_| true), None);
    }

    #[test]
    fn a_top_level_page_that_was_left_may_discard_itself() {
        assert_eq!(asked(1, |_| Some(9), &[], |_| true), Some(1));
        assert_eq!(asked(1, Some, &[], |_| true), None);
    }

    #[test]
    fn a_page_that_a_form_was_sent_to_is_not_discarded() {
        assert_eq!(asked(3, |_| Some(9), &[], |page| page != 1), None);
    }

    #[test]
    fn a_message_that_names_another_tab_discards_nothing() {
        for tab_of_sender in [Some(6), None] {
            let top = left_page_to_discard(
                3,
                5,
                |_| tab_of_sender,
                parent_of,
                |_| Some(9),
                [],
                |_| true,
            );
            assert_eq!(top, None);
        }
    }
}
