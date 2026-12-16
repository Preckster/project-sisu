// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rows that the address field suggests as a person types, from the bookmarks and the
//! history (rules G1 to G10 of `docs/design/ux/address-field.md`, rule BK11 of
//! `docs/design/ux/bookmarks.md` and rule HI7 of `docs/design/ux/history.md`). There are no open
//! tabs to offer yet. Nothing here sends anything: the rows are made from what is kept on this
//! computer, with no request, no name lookup and no icon (rule G2).

use std::cmp::Reverse;

use crate::bookmarks::model::{Bookmarks, Path, same_page_key, words_of};
use crate::bookmarks::suggest::{self as bookmark_suggest, rank, resting_form};
use crate::history::model::History;
use crate::strings::{bookmarks as bookmark_words, history as history_words};

/// The most rows there are (rule G5).
pub const MAX_ROWS: usize = 7;
/// The rows that bookmarks have of their own (rule G6); the places that no other kind uses go to
/// history first, then to bookmarks.
const BOOKMARK_ROOM: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Bookmark,
    History,
}

impl Kind {
    /// The kind in words, which ends a row (rule G9).
    pub fn words(self) -> &'static str {
        match self {
            Kind::Bookmark => bookmark_words::KIND_BOOKMARK,
            Kind::History => history_words::KIND_HISTORY,
        }
    }
}

/// A suggested page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    pub kind: Kind,
    /// The place of the bookmark, for a row of bookmarks.
    pub path: Option<Path>,
    pub title: String,
    /// The address to load.
    pub url: String,
    /// The address as the row shows it: no scheme, no closing slash (rule G10).
    pub shown: String,
    /// Whether the page was not fetched over an encrypted connection: the row says so in words.
    pub not_secure: bool,
}

impl Row {
    /// The name of the row for a screen reader (rule A4): the title, the address, and the kind
    /// last, with "not secure" before it when it applies.
    pub fn name(&self) -> String {
        let secure = if self.not_secure { ", not secure" } else { "" };
        format!(
            "{}, {}{secure}, {}",
            self.title,
            self.shown,
            self.kind.words().to_lowercase()
        )
    }

    /// Whether Shift+Delete may take the row away (rule HI7): a page of the history, and no
    /// other kind.
    pub fn can_forget(&self) -> bool {
        self.kind == Kind::History
    }
}

fn from_bookmark(row: bookmark_suggest::Row) -> Row {
    Row {
        kind: Kind::Bookmark,
        path: Some(row.path),
        title: row.title,
        url: row.url,
        shown: row.shown,
        not_secure: row.not_secure,
    }
}

/// The rows for what is typed (rules G6 to G8): bookmarks first, then history, a page once, under
/// the first kind that has it; seven rows at most. Typed text with no word gives no rows. `now`
/// is the time, in seconds since 1 January 1970, that the visits of the last 90 days are counted
/// to (rule G7).
pub fn suggest(bookmarks: &Bookmarks, history: &History, typed: &str, now: u64) -> Vec<Row> {
    let words = words_of(typed);
    let Some(first) = words.first() else {
        return Vec::new();
    };
    let kept = bookmark_suggest::all(bookmarks, typed);
    let mut visited: Vec<(u8, usize, u64, Row)> = history
        .search(typed)
        .into_iter()
        .filter(|entry| {
            !kept
                .iter()
                .any(|row| same_page_key(&row.url) == same_page_key(&entry.url))
        })
        .map(|entry| {
            (
                rank(first, &entry.title, &entry.url),
                entry.recent_visits(now),
                entry.last(),
                Row {
                    kind: Kind::History,
                    path: None,
                    title: entry.name().to_owned(),
                    url: entry.url.clone(),
                    shown: resting_form(&entry.url),
                    not_secure: entry.url.starts_with("http://"),
                },
            )
        })
        .collect();
    // Where the first word is found, then the visits of the last 90 days, then the latest visit,
    // then the address, so that a test always gets the same list (rule G7).
    visited.sort_by(|a, b| {
        (a.0, Reverse(a.1), Reverse(a.2), &a.3.url).cmp(&(
            b.0,
            Reverse(b.1),
            Reverse(b.2),
            &b.3.url,
        ))
    });
    let take_visited = visited.len().min(MAX_ROWS - kept.len().min(BOOKMARK_ROOM));
    let take_kept = kept.len().min(MAX_ROWS - take_visited);
    kept.into_iter()
        .take(take_kept)
        .map(from_bookmark)
        .chain(
            visited
                .into_iter()
                .take(take_visited)
                .map(|(_, _, _, row)| row),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn bookmarked(list: &[(&str, &str)]) -> Bookmarks {
        let mut bookmarks = Bookmarks::default();
        for (title, url) in list {
            bookmarks.add_link(&[], title, url, 1);
        }
        bookmarks
    }

    fn visited(list: &[(&str, &str, u64)]) -> History {
        let mut history = History::default();
        for (title, url, ago) in list {
            history.visit(url, Some(title), NOW - ago);
        }
        history
    }

    fn titles(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn nothing_typed_gives_no_rows_and_every_word_must_be_found_in_a_visited_page() {
        let history = visited(&[
            ("The Rust Book", "https://doc.rust-lang.org/book/", 100),
            ("Python", "https://python.org/", 50),
        ]);
        let none = Bookmarks::default();
        assert!(suggest(&none, &history, "", NOW).is_empty());
        assert!(suggest(&none, &history, "  ", NOW).is_empty());
        assert_eq!(
            titles(&suggest(&none, &history, "RUST book", NOW)),
            ["The Rust Book"]
        );
        assert!(suggest(&none, &history, "rust python", NOW).is_empty());
    }

    #[test]
    fn a_visited_page_is_a_row_that_says_history_and_may_be_forgotten() {
        let history = visited(&[("Plain", "http://example.org/a/", 10)]);
        let rows = suggest(&Bookmarks::default(), &history, "plain", NOW);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].kind, Kind::History);
        assert_eq!(rows[0].shown, "example.org/a");
        assert!(rows[0].not_secure);
        assert!(rows[0].can_forget());
        assert_eq!(rows[0].name(), "Plain, example.org/a, not secure, history");
    }

    #[test]
    fn a_page_that_is_a_bookmark_and_was_visited_is_offered_as_the_bookmark_only() {
        let bookmarks = bookmarked(&[("Kept", "https://example.org/a#top")]);
        let history = visited(&[
            ("Kept", "https://example.org/a", 10),
            ("Other kept page", "https://example.org/b", 20),
        ]);
        let rows = suggest(&bookmarks, &history, "example", NOW);
        assert_eq!(titles(&rows), ["Kept", "Other kept page"]);
        assert_eq!(rows[0].kind, Kind::Bookmark);
        assert!(!rows[0].can_forget());
        assert_eq!(rows[0].name(), "Kept, example.org/a#top, bookmark");
        assert_eq!(rows[1].kind, Kind::History);
    }

    #[test]
    fn history_is_ordered_by_where_the_word_is_found_then_by_visits_in_ninety_days_then_by_recency()
    {
        let mut history = History::default();
        history.visit("https://notes.test/x", Some("Notes on an example"), NOW - 5);
        history.visit("https://example.org/", Some("Home"), NOW - 1000);
        history.visit("https://example.net/", Some("Busy"), NOW - 3000);
        history.visit("https://example.net/", Some("Busy"), NOW - 2000);
        history.visit("https://counterexample.test/", Some("Big"), NOW - 1);
        let rows = suggest(&Bookmarks::default(), &history, "example", NOW);
        // Host first (the page with more visits before the one with more recent), then the start
        // of a word, then anywhere.
        assert_eq!(
            titles(&rows),
            ["Busy", "Home", "Notes on an example", "Big"]
        );
    }

    #[test]
    fn bookmarks_have_two_rows_of_their_own_and_history_the_rest_and_the_places_left_go_to_history_first()
     {
        let many_bookmarks: Vec<(String, String)> = (0..10)
            .map(|number| (format!("Mark {number}"), format!("https://m.test/{number}")))
            .collect();
        let pairs: Vec<(&str, &str)> = many_bookmarks
            .iter()
            .map(|(title, url)| (title.as_str(), url.as_str()))
            .collect();
        let many_visits: Vec<(String, String, u64)> = (0..10)
            .map(|number| {
                (
                    format!("Visit {number}"),
                    format!("https://v.test/{number}"),
                    number + 1,
                )
            })
            .collect();
        let visits: Vec<(&str, &str, u64)> = many_visits
            .iter()
            .map(|(title, url, ago)| (title.as_str(), url.as_str(), *ago))
            .collect();
        let bookmarks = bookmarked(&pairs);
        let history = visited(&visits);
        let count = |rows: &[Row], kind: Kind| rows.iter().filter(|row| row.kind == kind).count();
        // Both full: two and five.
        let rows = suggest(&bookmarks, &history, ".test", NOW);
        assert_eq!(rows.len(), MAX_ROWS);
        assert_eq!(
            (count(&rows, Kind::Bookmark), count(&rows, Kind::History)),
            (2, 5)
        );
        // Little history: bookmarks take the places.
        let rows = suggest(&bookmarks, &visited(&visits[..1]), ".test", NOW);
        assert_eq!(
            (count(&rows, Kind::Bookmark), count(&rows, Kind::History)),
            (6, 1)
        );
        // One bookmark: history takes the places.
        let rows = suggest(&bookmarked(&pairs[..1]), &history, ".test", NOW);
        assert_eq!(
            (count(&rows, Kind::Bookmark), count(&rows, Kind::History)),
            (1, 6)
        );
        // Bookmarks come first.
        assert_eq!(rows[0].kind, Kind::Bookmark);
    }
}
