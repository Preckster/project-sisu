// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which stops are counted on the site button (BQ3, BQ6, BQ10 and the last two columns of
//! section 9.4 of `docs/design/blocker-lists.md`).
//!
//! The blocker is asked about more requests than the person's page asked for: the engine reads
//! ahead, refreshes a kept copy in the background, and a service worker fetches between visits.
//! Every one of them is stopped when the lists say so, and not every one of them is counted.
//! This is the whole policy; the site button counts what it says.
//!
//! The engine does not tell the window which of the causes a request has: the fields that say so
//! are issue #249's. Until they exist, `hook` hands every request over as [`Cause::Page`], which
//! is right for the page's own requests and counts too much for the other two (the document's
//! section 11, second row: "both are stopped correctly and counted wrongly").

use crate::request::Answer;

/// Why a request was made.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cause {
    /// The page asked for it, or the engine asked for the page: the file it names, its icon, a
    /// report, a connection (BQ2).
    Page,
    /// The engine read ahead in the page's text and fetches what the page will need (BQ3).
    ReadAhead,
    /// The engine fetches a fresh copy of a kept file in the background (BQ6).
    Refresh,
    /// A service worker fetches between visits (BQ10).
    ServiceWorker,
}

/// What a stop adds to the site button's numbers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counted {
    /// "Blocked on this page".
    pub on_page: u32,
    /// "The total of all tabs".
    pub in_total: u32,
}

/// What the answer to a question adds to the numbers.
pub fn counted(cause: Cause, answer: Answer) -> Counted {
    match (answer, cause) {
        (Answer::LetGo, _) => Counted::default(),
        // BQ3: when the page comes to ask for itself, that stop is the one that counts.
        // BQ6: the page asked once, and was answered.
        (Answer::Stop, Cause::ReadAhead | Cause::Refresh) => Counted::default(),
        (Answer::Stop, Cause::Page) => Counted {
            on_page: 1,
            in_total: 1,
        },
        // BQ10, and the site button's rules SN4 and SN7: in no tab, and in the total.
        (Answer::Stop, Cause::ServiceWorker) => Counted {
            on_page: 0,
            in_total: 1,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_that_is_let_go_counts_for_nothing() {
        for cause in [
            Cause::Page,
            Cause::ReadAhead,
            Cause::Refresh,
            Cause::ServiceWorker,
        ] {
            assert_eq!(counted(cause, Answer::LetGo), Counted::default());
        }
    }

    #[test]
    fn a_stop_counts_by_its_cause() {
        assert_eq!(
            counted(Cause::Page, Answer::Stop),
            Counted {
                on_page: 1,
                in_total: 1
            }
        );
        assert_eq!(counted(Cause::ReadAhead, Answer::Stop), Counted::default());
        assert_eq!(counted(Cause::Refresh, Answer::Stop), Counted::default());
        assert_eq!(
            counted(Cause::ServiceWorker, Answer::Stop),
            Counted {
                on_page: 0,
                in_total: 1
            }
        );
    }
}
