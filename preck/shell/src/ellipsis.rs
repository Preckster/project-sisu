// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A title that does not fit its tab ends in "…". Iced 0.14 cannot do that itself, so the words
//! are measured and cut here, between characters as a person counts them, once for each title
//! and width. The whole title stays the tab's name and is in its tooltip.

use std::cell::RefCell;
use std::collections::HashMap;

use unicode_segmentation::UnicodeSegmentation;

const MARK: char = '…';

/// How many answers are kept before they are all forgotten and made again.
const KEPT: usize = 512;

/// What a title is cut for: the words, the room, and whether they are bold.
type Key = (String, u32, bool);

thread_local! {
    static ANSWERS: RefCell<HashMap<Key, Option<String>>> = RefCell::default();
}

/// `text` cut to fit `room` with the mark at its end, or `None` if the whole of it fits.
/// `width` says how wide some words are drawn.
pub fn cut(text: &str, room: f32, width: impl Fn(&str) -> f32) -> Option<String> {
    if width(text) <= room {
        return None;
    }
    let ends: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).collect();
    let shortened = |count: usize| {
        let end = ends.get(count).copied().unwrap_or(text.len());
        format!("{}{MARK}", text[..end].trim_end())
    };
    // The most characters that fit, found by halving.
    let (mut fits, mut too_many) = (0, ends.len());
    while too_many - fits > 1 {
        let middle = fits + (too_many - fits) / 2;
        if width(&shortened(middle)) <= room {
            fits = middle;
        } else {
            too_many = middle;
        }
    }
    Some(shortened(fits))
}

/// As [`cut`], asked only once for each title, width and weight.
pub fn cut_once(text: &str, room: f32, bold: bool, width: impl Fn(&str) -> f32) -> Option<String> {
    let key = (text.to_owned(), room.to_bits(), bold);
    if let Some(answer) = ANSWERS.with_borrow(|answers| answers.get(&key).cloned()) {
        return answer;
    }
    let answer = cut(text, room, width);
    ANSWERS.with_borrow_mut(|answers| {
        if answers.len() >= KEPT {
            answers.clear();
        }
        answers.insert(key, answer.clone());
    });
    answer
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Ten pixels for each character as a person counts them.
    fn ten(text: &str) -> f32 {
        10.0 * text.graphemes(true).count() as f32
    }

    #[test]
    fn a_title_that_fits_is_left_as_it_is() {
        assert_eq!(cut("Example", 70.0, ten), None);
        assert_eq!(cut("", 0.0, ten), None);
    }

    #[test]
    fn a_long_title_ends_in_the_mark_and_fits() {
        assert_eq!(cut("Example Domain", 110.0, ten).unwrap(), "Example Do…");
        // No space is left before the mark.
        assert_eq!(cut("Example Domain", 90.0, ten).unwrap(), "Example…");
        assert_eq!(cut("Example", 0.0, ten).unwrap(), "…");
    }

    #[test]
    fn a_character_of_several_parts_is_not_cut_in_two() {
        // A family is one character to a person, and five to the machine.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let text = format!("{family}{family}{family}");
        assert_eq!(cut(&text, 25.0, ten).unwrap(), format!("{family}…"));
        assert_eq!(
            cut("e\u{301}e\u{301}e\u{301}", 25.0, ten).unwrap(),
            "e\u{301}…"
        );
    }

    #[test]
    fn a_part_of_a_character_is_not_kept_although_it_would_fit() {
        // A width for each part, so that there is room for a part of the next character.
        let parts = |text: &str| 10.0 * text.chars().count() as f32;
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let text = format!("{family}{family}");
        assert_eq!(cut(&text, 75.0, parts).unwrap(), format!("{family}…"));
        assert_eq!(
            cut("e\u{301}e\u{301}e\u{301}", 45.0, parts).unwrap(),
            "e\u{301}…"
        );
    }

    #[test]
    fn a_title_is_measured_once_for_each_width() {
        let calls = Cell::new(0);
        let counted = |text: &str| {
            calls.set(calls.get() + 1);
            ten(text)
        };
        let first = cut_once("Measured once only", 80.0, false, counted);
        let made = calls.get();
        assert!(made > 0);
        assert_eq!(cut_once("Measured once only", 80.0, false, counted), first);
        assert_eq!(calls.get(), made);
        cut_once("Measured once only", 90.0, false, counted);
        assert!(calls.get() > made);
        let made = calls.get();
        cut_once("Measured once only", 80.0, true, counted);
        assert!(calls.get() > made);
    }
}
