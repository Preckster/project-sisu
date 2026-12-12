// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is decided before a file is read or fetched: which file a start uses (BC9), and whether
//! a file that the index names is fetched at all (BC1, BC7, BC10; section 7.4 of the document).
//!
//! Nothing here fetches. The updater (#221) asks [`worth_fetching`] before it makes request O2 of
//! `docs/design/own-requests.md`.

use std::collections::HashSet;

use crate::file::{Limits, Named};

/// What the browser holds: the date and SHA-256 of the lists in use.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Held {
    pub date: String,
    pub sha256: String,
}

/// Whether the index's file is fetched, and why (section 7.4). `held` is `None` when no lists are
/// in use. `unusable` holds the SHA-256 of files that arrived as the index names them and failed a
/// later check (BC10).
pub fn worth_fetching(
    named: &Named,
    held: Option<&Held>,
    unusable: &HashSet<String>,
    limits: &Limits,
) -> (bool, &'static str) {
    if held.is_some_and(|held| named.sha256 == held.sha256) {
        return (false, "it is the file the browser holds");
    }
    if named.length > limits.file {
        return (
            false,
            "the index names it as larger than a lists file may be (BC1)",
        );
    }
    if held.is_some_and(|held| named.date < held.date) {
        return (
            false,
            "the index names it as older than the lists in use (BC7)",
        );
    }
    if unusable.contains(&named.sha256) {
        return (
            false,
            "it arrived once as the index names it, and this version could not use it (BC10)",
        );
    }
    (
        true,
        "it is another file than the one the browser holds, and not older",
    )
}

/// BC9: of the files that passed, the newest. Of two of the same day, the first in the list, so
/// the caller puts the file in the profile before the file inside the browser. `None` if none
/// passed: the blocker cannot start (the site button's rule SE6).
pub fn newest<T>(passed: Vec<(String, T)>) -> Option<(String, T)> {
    let mut best: Option<(String, T)> = None;
    for (date, item) in passed {
        match &best {
            Some((best_date, _)) if *best_date >= date => {},
            _ => best = Some((date, item)),
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_of_two_and_the_first_of_a_tie() {
        let pick = |a: &str, b: &str| {
            newest(vec![(a.to_owned(), "profile"), (b.to_owned(), "inside")])
                .unwrap()
                .1
        };
        assert_eq!(pick("2027-03-09", "2027-03-02"), "profile");
        assert_eq!(pick("2027-03-02", "2027-03-20"), "inside");
        assert_eq!(pick("2027-03-02", "2027-03-02"), "profile");
        assert!(newest::<()>(Vec::new()).is_none());
    }
}
