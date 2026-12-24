// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How a page that is loaded into a frame goes into the history. The message that asks for the
//! load comes from the content process of the page that holds the frame, so it does not say which
//! page the frame shows: the constellation knows.

use servo_constellation_traits::NavigationHistoryBehavior;

/// What becomes of `asked`, how the process wants the load to go into the history, when the frame
/// shows the page `shown`: that page is replaced if it has not completely loaded.
/// `completely_loaded` says whether a page has, `None` for one that is gone.
///
/// <https://html.spec.whatwg.org/multipage/#the-iframe-element:completely-loaded>
pub(crate) fn history_handling<Id>(
    asked: NavigationHistoryBehavior,
    shown: Id,
    completely_loaded: impl Fn(Id) -> Option<bool>,
) -> NavigationHistoryBehavior {
    if completely_loaded(shown) == Some(false) {
        return NavigationHistoryBehavior::Replace;
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Page 1 has completely loaded, page 2 has not, and any other is gone.
    fn completely_loaded(page: u32) -> Option<bool> {
        match page {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }

    #[test]
    fn check_17_a_frame_is_replaced_while_the_page_that_it_shows_is_loading() {
        use NavigationHistoryBehavior::{Auto, Push, Replace};
        assert_eq!(history_handling(Auto, 2, completely_loaded), Replace);
        assert_eq!(history_handling(Push, 2, completely_loaded), Replace);
        for shown in [1, 3] {
            assert_eq!(history_handling(Auto, shown, completely_loaded), Auto);
            assert_eq!(history_handling(Push, shown, completely_loaded), Push);
            assert_eq!(history_handling(Replace, shown, completely_loaded), Replace);
        }
    }
}
