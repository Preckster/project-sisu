// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which page `DiscardLeftPage` may discard. The message comes from a content process, so the
//! sender decides nothing but that it sent it.

/// The top-level page above the frame `sender`, if that page may be discarded: it is not the one
/// that its tab shows, nor about to be. A frame can therefore not reload the page that a person
/// is looking at. A top-level page cannot discard itself with this either.
///
/// `parent_of` names the page that holds a frame's page, `current_of` the page that the browsing
/// context of a page shows now (`None` if that is not known, which refuses), and `coming` the
/// pages that are about to be shown.
pub(crate) fn left_page_to_discard<Id: Copy + PartialEq>(
    sender: Id,
    parent_of: impl Fn(Id) -> Option<Id>,
    current_of: impl Fn(Id) -> Option<Id>,
    coming: impl IntoIterator<Item = Id>,
) -> Option<Id> {
    let mut top = sender;
    while let Some(parent) = parent_of(top) {
        top = parent;
    }
    let is_left = current_of(top).is_some_and(|current| current != top);
    let is_coming = coming.into_iter().any(|page| page == top);
    (top != sender && is_left && !is_coming).then_some(top)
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

    #[test]
    fn a_frame_may_discard_the_page_above_it_that_was_left() {
        for frame in [2, 3] {
            let top = left_page_to_discard(frame, parent_of, |_| Some(9), []);
            assert_eq!(top, Some(1));
        }
    }

    #[test]
    fn the_page_that_is_shown_is_not_discarded() {
        for frame in [2, 3] {
            let top = left_page_to_discard(frame, parent_of, Some, []);
            assert_eq!(top, None);
        }
    }

    #[test]
    fn the_page_that_is_about_to_be_shown_is_not_discarded() {
        let top = left_page_to_discard(3, parent_of, |_| Some(9), [7, 1]);
        assert_eq!(top, None);
    }

    #[test]
    fn a_page_of_which_nothing_is_known_is_not_discarded() {
        let top = left_page_to_discard(3, parent_of, |_| None, []);
        assert_eq!(top, None);
    }

    #[test]
    fn a_top_level_page_does_not_discard_itself() {
        let top = left_page_to_discard(1, parent_of, |_| Some(9), []);
        assert_eq!(top, None);
    }
}
