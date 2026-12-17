// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bookmarks that the address field suggests as a person types (rule BK11 of
//! `docs/design/ux/bookmarks.md`, and rules G2 to G10 of `docs/design/ux/address-field.md` for
//! the one kind of row that exists so far). Nothing here sends anything: the rows are made from
//! what is kept, with no request, no name lookup and no icon (rule G2).

use url::Url;

use super::model::{Bookmarks, Item, Path, matches_all, same_page_key, words_of};

/// The most rows there are. With no history and no open tabs to take places, bookmarks may have
/// all seven (rules G5 and G6).
pub const MAX_ROWS: usize = 7;

/// A suggested bookmark.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    pub path: Path,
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
        format!("{}, {}{secure}, bookmark", self.title, self.shown)
    }
}

/// The address as a row shows it.
pub fn resting_form(address: &str) -> String {
    let shown = address
        .trim()
        .strip_prefix("https://")
        .or_else(|| address.trim().strip_prefix("http://"))
        .unwrap_or_else(|| address.trim());
    shown.strip_suffix('/').unwrap_or(shown).to_owned()
}

/// Where the first word is found (rule G7): 0 at the start of the host (not counting `www.`), 1
/// at the start of a word of the title or of a part of the path, 2 anywhere else.
pub(crate) fn rank(word: &str, title: &str, address: &str) -> u8 {
    let lower_title = title.to_lowercase();
    let (host, path) = match Url::parse(address) {
        Ok(url) => (
            url.host_str().unwrap_or_default().to_lowercase(),
            url.path().to_lowercase(),
        ),
        Err(_) => (String::new(), String::new()),
    };
    if host.strip_prefix("www.").unwrap_or(&host).starts_with(word) {
        return 0;
    }
    let starts_a_piece = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|piece| piece.starts_with(word))
    };
    if starts_a_piece(&lower_title) || starts_a_piece(&path) {
        return 1;
    }
    2
}

/// The rows for what is typed: the bookmarks that have every word of it, a page once, in the
/// order of rule G7, at most [`MAX_ROWS`]. Typed text with no word gives no rows.
pub fn suggest(bookmarks: &Bookmarks, typed: &str) -> Vec<Row> {
    let mut rows = all(bookmarks, typed);
    rows.truncate(MAX_ROWS);
    rows
}

/// Every bookmark that has all the words typed, in the order of rule G7, with no limit: the
/// address field takes as many as the other kinds of row leave room for (`crate::suggest`).
pub fn all(bookmarks: &Bookmarks, typed: &str) -> Vec<Row> {
    let words = words_of(typed);
    let Some(first) = words.first() else {
        return Vec::new();
    };
    let mut found: Vec<(u8, u64, Row)> = Vec::new();
    for (path, _, item) in bookmarks.walk() {
        let Item::Link(link) = item else {
            continue;
        };
        if !matches_all(&words, &link.title, &link.url) {
            continue;
        }
        // A page appears once (rule G8): the first one kept stays.
        if found
            .iter()
            .any(|(_, _, row)| same_page_key(&row.url) == same_page_key(&link.url))
        {
            continue;
        }
        found.push((
            rank(first, &link.title, &link.url),
            link.added,
            Row {
                path,
                title: link.title.clone(),
                url: link.url.clone(),
                shown: resting_form(&link.url),
                not_secure: link.url.starts_with("http://"),
            },
        ));
    }
    // Better rank first; then the one added last; then the address, so that a test always gets
    // the same list.
    found.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(b.1.cmp(&a.1))
            .then_with(|| a.2.url.cmp(&b.2.url))
    });
    found.into_iter().map(|(_, _, row)| row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(list: &[(&str, &str, u64)]) -> Bookmarks {
        let mut bookmarks = Bookmarks::default();
        for (title, url, added) in list {
            bookmarks.add_link(&[], title, url, *added);
        }
        bookmarks
    }

    fn titles(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn nothing_typed_gives_no_rows_and_every_word_must_be_found() {
        let bookmarks = kept(&[
            ("The Rust Book", "https://doc.rust-lang.org/book/", 1),
            (
                "Rust by Example",
                "https://doc.rust-lang.org/rust-by-example/",
                2,
            ),
        ]);
        assert!(suggest(&bookmarks, "").is_empty());
        assert!(suggest(&bookmarks, "   ").is_empty());
        assert_eq!(suggest(&bookmarks, "rust").len(), 2);
        assert_eq!(titles(&suggest(&bookmarks, "rust BOOK")), ["The Rust Book"]);
        assert!(suggest(&bookmarks, "rust python").is_empty());
    }

    #[test]
    fn the_start_of_the_host_comes_before_the_start_of_a_word_before_anywhere() {
        let bookmarks = kept(&[
            ("Notes on an example", "https://notes.test/x", 3),
            ("Something", "https://www.example.org/", 1),
            ("Big counterexample", "https://other.test/y", 2),
        ]);
        let rows = suggest(&bookmarks, "example");
        assert_eq!(
            titles(&rows),
            ["Something", "Notes on an example", "Big counterexample"]
        );
    }

    #[test]
    fn a_tie_goes_to_the_page_kept_last_and_then_to_the_address() {
        let bookmarks = kept(&[
            ("Alpha one", "https://b.test/", 5),
            ("Alpha two", "https://a.test/", 5),
            ("Alpha three", "https://c.test/", 9),
        ]);
        let rows = suggest(&bookmarks, "alpha");
        assert_eq!(titles(&rows), ["Alpha three", "Alpha two", "Alpha one"]);
    }

    #[test]
    fn there_are_seven_rows_at_most_and_a_page_is_there_once() {
        let mut bookmarks = Bookmarks::default();
        for number in 0..12 {
            bookmarks.add_link(
                &[],
                &format!("Page {number}"),
                &format!("https://p.test/{number}"),
                1,
            );
        }
        assert_eq!(suggest(&bookmarks, "page").len(), MAX_ROWS);
        let twice = kept(&[
            ("One", "https://same.test/a#top", 1),
            ("Two", "https://same.test/a", 2),
        ]);
        assert_eq!(titles(&suggest(&twice, "same")), ["One"]);
    }

    #[test]
    fn a_row_shows_the_address_without_the_scheme_and_names_its_kind() {
        let bookmarks = kept(&[
            ("Plain", "http://example.org/a/", 1),
            ("Safe", "https://example.org/", 2),
        ]);
        let rows = suggest(&bookmarks, "example");
        let safe = rows.iter().find(|row| row.title == "Safe").unwrap();
        assert_eq!(safe.shown, "example.org");
        assert_eq!(safe.name(), "Safe, example.org, bookmark");
        let plain = rows.iter().find(|row| row.title == "Plain").unwrap();
        assert_eq!(plain.shown, "example.org/a");
        assert!(plain.not_secure);
        assert_eq!(plain.name(), "Plain, example.org/a, not secure, bookmark");
    }
}
