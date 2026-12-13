// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The notifications that a page was allowed to show (issue #333, follow-up 9 of
//! `docs/design/ux/permission-prompts.md`).
//!
//! The engine hands the window a notification only for a page that was allowed to show them. The
//! window shows it in a card of its own, over the lower right corner of the page, and not through
//! the system's notifications: why is in the same document, section 15.1. The card names the host
//! that made the notification on its first line, in the window's words, so that a title cannot
//! pass for the window's own words; the title and the text are the page's, cut to a length that
//! fits, with no line breaks and no characters that change the direction of the text.
//!
//! One card is shown at a time, the oldest first, and the others wait behind it. A card stays
//! until the person closes it: a notification that went by on its own would be missed by anyone
//! who reads slowly, or who is looking at the page (WCAG 2.2, 2.2.1). The queue is short, so that
//! a page that sends notifications in a loop cannot fill the window. Nothing here knows about
//! Iced or the engine, so the tests need neither.

use std::collections::VecDeque;

use crate::permission::world::named_host;
use crate::strings::permission as words;

/// How many notifications are kept, the shown one included. A page that sends more while none is
/// closed has the later ones dropped.
pub const MAX_KEPT: usize = 10;
/// The longest title and the longest text that are shown, in characters.
pub const MAX_TITLE: usize = 80;
pub const MAX_BODY: usize = 240;

/// What the engine says of a notification that a page was allowed to show.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Incoming {
    /// The origin of the page that made it: the scheme, `://`, the host, and the port if there is
    /// one; `null` when it has no name.
    pub origin: String,
    pub title: String,
    pub body: String,
    /// A notification that has the same tag and host as one that is still kept takes its place.
    pub tag: String,
}

/// A notification as it is kept.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Kept {
    host: String,
    title: String,
    body: String,
    tag: String,
}

/// The notification that is shown, with what the window needs to draw and describe it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shown {
    /// The host that made it, as the question names it (`127.0.0.1:8731`, `example.org`).
    pub host: String,
    pub title: String,
    pub body: String,
    /// How many others wait behind it.
    pub waiting: usize,
}

impl Shown {
    /// The first line of the card, which names the site. It is the window's own sentence.
    pub fn from_line(&self) -> String {
        words::fill(words::N_FROM, &[("host", &self.host)])
    }

    /// The name of the card for an assistive tool.
    pub fn label(&self) -> String {
        self.from_line()
    }

    /// What a screen reader says when the card appears. The keyboard does not move.
    pub fn said_when_shown(&self) -> String {
        words::fill(
            words::N_SAID,
            &[("host", &self.host), ("title", &self.title)],
        )
    }

    /// The text of the card, for the description of its name: the title, the text if there is one,
    /// and how many wait.
    pub fn description(&self) -> String {
        let mut parts = vec![self.title.clone()];
        if !self.body.is_empty() {
            parts.push(self.body.clone());
        }
        if let Some(waiting) = self.waiting_line() {
            parts.push(waiting);
        }
        parts.join(" ")
    }

    /// "2 more notifications are waiting.", when some are.
    pub fn waiting_line(&self) -> Option<String> {
        match self.waiting {
            0 => None,
            1 => Some(words::N_WAITING_ONE.to_owned()),
            many => Some(words::fill(
                words::N_WAITING_MANY,
                &[("count", &many.to_string())],
            )),
        }
    }

    /// The name of the button for an assistive tool: the words on it say less than it does.
    pub fn close_name(&self) -> String {
        words::fill(words::N_CLOSE_NAME, &[("host", &self.host)])
    }
}

/// The notifications of the window, in the order they came.
#[derive(Clone, Debug, Default)]
pub struct Notifications {
    kept: VecDeque<Kept>,
}

impl Notifications {
    pub fn new() -> Notifications {
        Notifications::default()
    }

    /// Takes a notification. It is left out if its origin has no host that can be named (a page
    /// that has no name cannot say who it is, and the card must), or if too many are kept. One
    /// with the tag and host of a kept one replaces it where it stands. Returns whether it is
    /// kept.
    pub fn add(&mut self, incoming: Incoming) -> bool {
        let host = named_host(&incoming.origin);
        if host.is_empty() {
            return false;
        }
        let title = tidy(&incoming.title, MAX_TITLE);
        // A notification has to say something: an empty title is the host's alone.
        if title.is_empty() {
            return false;
        }
        let kept = Kept {
            host,
            title,
            body: tidy(&incoming.body, MAX_BODY),
            tag: tidy(&incoming.tag, MAX_TITLE),
        };
        if !kept.tag.is_empty() &&
            let Some(old) = self
                .kept
                .iter_mut()
                .find(|old| old.host == kept.host && old.tag == kept.tag)
        {
            *old = kept;
            return true;
        }
        if self.kept.len() >= MAX_KEPT {
            return false;
        }
        self.kept.push_back(kept);
        true
    }

    /// The card to show now, if there is one.
    pub fn shown(&self) -> Option<Shown> {
        let first = self.kept.front()?;
        Some(Shown {
            host: first.host.clone(),
            title: first.title.clone(),
            body: first.body.clone(),
            waiting: self.kept.len() - 1,
        })
    }

    /// Closes the card that is shown; the next one, if there is one, takes its place. Returns
    /// whether there was one.
    pub fn close(&mut self) -> bool {
        self.kept.pop_front().is_some()
    }

    /// How many are kept, the shown one included.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}

/// Whether a character may stay in a title or a text: not a control character, and not one of
/// those that change which way the text runs, which can make a line read differently from how it
/// was written.
fn plain(character: char) -> bool {
    !character.is_control() &&
        !matches!(
            character,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

/// A page's words for the card: one line (white space, line breaks included, becomes one space),
/// with no control characters and no characters that change the direction of the text, and at
/// most `max` characters; a text that was cut ends in "…".
pub fn tidy(text: &str, max: usize) -> String {
    let mut one_line = String::new();
    let mut space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            space = !one_line.is_empty();
        } else if plain(character) {
            if space {
                one_line.push(' ');
                space = false;
            }
            one_line.push(character);
        }
    }
    if one_line.chars().count() <= max {
        return one_line;
    }
    let mut cut: String = one_line.chars().take(max.saturating_sub(1)).collect();
    while cut.ends_with(' ') {
        cut.pop();
    }
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    fn incoming(origin: &str, title: &str, body: &str, tag: &str) -> Incoming {
        Incoming {
            origin: origin.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            tag: tag.to_owned(),
        }
    }

    fn one(title: &str) -> Incoming {
        incoming("https://example.org", title, "", "")
    }

    #[test]
    fn a_notification_names_the_host_of_its_origin() {
        let mut list = Notifications::new();
        assert!(list.add(incoming("http://127.0.0.1:8731", "Hello", "World", "")));
        let shown = list.shown().expect("one is shown");
        assert_eq!(shown.host, "127.0.0.1:8731");
        assert_eq!(shown.from_line(), "Notification from 127.0.0.1:8731");
        assert_eq!(shown.title, "Hello");
        assert_eq!(shown.body, "World");
        assert_eq!(shown.waiting, 0);
        assert_eq!(
            shown.said_when_shown(),
            "127.0.0.1:8731 shows a notification: Hello"
        );
        assert_eq!(
            shown.close_name(),
            "Close the notification from 127.0.0.1:8731"
        );
    }

    #[test]
    fn a_page_that_has_no_name_shows_nothing() {
        let mut list = Notifications::new();
        for origin in ["null", "", "file://", "about:blank", "data:text/html,hi"] {
            assert!(!list.add(incoming(origin, "Hello", "", "")), "{origin}");
        }
        assert!(list.is_empty());
        assert!(list.shown().is_none());
    }

    #[test]
    fn a_notification_with_no_title_shows_nothing() {
        let mut list = Notifications::new();
        assert!(!list.add(one("   \n\t ")));
        assert!(list.is_empty());
    }

    #[test]
    fn the_oldest_is_shown_and_the_others_wait_until_it_is_closed() {
        let mut list = Notifications::new();
        for title in ["first", "second", "third"] {
            assert!(list.add(one(title)));
        }
        let shown = list.shown().expect("shown");
        assert_eq!((shown.title.as_str(), shown.waiting), ("first", 2));
        assert_eq!(
            shown.waiting_line().as_deref(),
            Some("2 more notifications are waiting.")
        );
        assert!(list.close());
        let shown = list.shown().expect("shown");
        assert_eq!((shown.title.as_str(), shown.waiting), ("second", 1));
        assert_eq!(
            shown.waiting_line().as_deref(),
            Some("1 more notification is waiting.")
        );
        assert!(list.close());
        assert_eq!(list.shown().expect("shown").waiting_line(), None);
        assert!(list.close());
        assert!(!list.close(), "nothing is left to close");
        assert!(list.shown().is_none());
    }

    #[test]
    fn a_page_cannot_fill_the_window() {
        let mut list = Notifications::new();
        let kept = (0..MAX_KEPT + 5)
            .filter(|number| list.add(one(&format!("n{number}"))))
            .count();
        assert_eq!(kept, MAX_KEPT);
        assert_eq!(list.len(), MAX_KEPT);
        // Closing one makes room.
        assert!(list.close());
        assert!(list.add(one("later")));
    }

    #[test]
    fn the_same_tag_of_the_same_host_takes_the_place_of_the_old_one() {
        let mut list = Notifications::new();
        assert!(list.add(incoming("https://example.org", "1 message", "", "mail")));
        assert!(list.add(incoming("https://example.org", "other", "", "")));
        assert!(list.add(incoming("https://example.org", "2 messages", "", "mail")));
        assert_eq!(list.len(), 2);
        assert_eq!(list.shown().expect("shown").title, "2 messages");
        // Another host with the same tag does not replace it.
        assert!(list.add(incoming("https://example.com", "3 messages", "", "mail")));
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn the_pages_words_are_one_short_line_of_plain_characters() {
        assert_eq!(tidy("a\nb\r\n\tc", 80), "a b c");
        assert_eq!(tidy("  spaced   out  ", 80), "spaced out");
        // The direction marks and the bell are left out.
        assert_eq!(tidy("pay\u{202e}dab\u{7}\u{2066}x", 80), "paydabx");
        assert_eq!(tidy("abcdef", 6), "abcdef");
        assert_eq!(tidy("abcdefg", 6), "abcde…");
        // A cut does not end in a space, and does not cut a character in two.
        assert_eq!(tidy("ab cdefgh", 4), "ab…");
        assert_eq!(tidy("ééééééé", 4), "ééé…");
    }

    #[test]
    fn long_words_are_cut_when_the_notification_is_kept() {
        let mut list = Notifications::new();
        assert!(list.add(incoming(
            "https://example.org",
            &"t".repeat(500),
            &"b ".repeat(500),
            ""
        )));
        let shown = list.shown().expect("shown");
        assert_eq!(shown.title.chars().count(), MAX_TITLE);
        assert_eq!(shown.body.chars().count(), MAX_BODY);
        assert!(shown.title.ends_with('…') && shown.body.ends_with('…'));
    }

    #[test]
    fn the_description_has_the_title_the_text_and_how_many_wait() {
        let mut list = Notifications::new();
        list.add(incoming("https://example.org", "Title", "Text", ""));
        list.add(one("Next"));
        assert_eq!(
            list.shown().expect("shown").description(),
            "Title Text 1 more notification is waiting."
        );
    }
}
