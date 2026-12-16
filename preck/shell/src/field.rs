// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the address field's text is counted, and where its caret is.
//!
//! A screen reader reads the field by character and by word, and moves its caret by asking for
//! "the character before this one". For the tree (`access.rs`) and Iced's text field to agree on
//! what *a character* is, both must count the same way. Iced's text field counts grapheme
//! clusters (what a person calls a letter: `e` and the accent after it are one), with the
//! `unicode-segmentation` crate, and so does this file. The caret's place is a count of those
//! characters from the start of the text, never a number of bytes.
//!
//! Nothing here knows about Iced, Windows or the engine, so the tests need none of them.
//! `docs/design/accessibility-route.md`, section 5.3, calls this piece 4; `watch.rs` is the part
//! that reads the caret out of Iced.

use unicode_segmentation::UnicodeSegmentation;

/// The longest character that AccessKit can describe: it keeps the length of each character in
/// one byte.
const LONGEST: usize = u8::MAX as usize;

/// Where the caret of the address field is, in characters from the start of the text. With a
/// selection, `anchor` is the end that stays and `focus` the end that moves; without one, they
/// are equal. (A screen reader says the character at the `focus`.)
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Caret {
    pub anchor: usize,
    pub focus: usize,
}

impl Caret {
    /// A caret with nothing selected, before the character with this number.
    pub fn at(position: usize) -> Caret {
        Caret {
            anchor: position,
            focus: position,
        }
    }

    /// Whether nothing is selected.
    pub fn is_collapsed(self) -> bool {
        self.anchor == self.focus
    }

    /// The first selected character, or the caret's place.
    pub fn start(self) -> usize {
        self.anchor.min(self.focus)
    }

    /// The place after the last selected character, or the caret's place.
    pub fn end(self) -> usize {
        self.anchor.max(self.focus)
    }

    /// The same caret in a text of `length` characters: neither end can be after the text.
    pub fn within(self, length: usize) -> Caret {
        Caret {
            anchor: self.anchor.min(length),
            focus: self.focus.min(length),
        }
    }
}

/// The length in bytes of each character of `text`.
///
/// One character that is longer than AccessKit can describe (255 bytes: a letter with hundreds
/// of accents on it) is described as several, cut between its code points, and so is counted as
/// several by a screen reader. Iced counts it as one. That only moves the caret's number for
/// the text after such a character, and no address that anyone has typed has one.
pub fn characters(text: &str) -> Vec<u8> {
    let mut lengths = Vec::with_capacity(text.len());
    for cluster in text.graphemes(true) {
        if cluster.len() <= LONGEST {
            lengths.push(cluster.len() as u8);
            continue;
        }
        let mut piece = 0;
        for code_point in cluster.chars() {
            if piece + code_point.len_utf8() > LONGEST {
                lengths.push(piece as u8);
                piece = 0;
            }
            piece += code_point.len_utf8();
        }
        lengths.push(piece as u8);
    }
    lengths
}

/// How many characters `text` has.
pub fn length(text: &str) -> usize {
    characters(text).len()
}

/// `text` as one line: a text put in the field from outside may have line breaks, which a
/// single line cannot show. They are left out.
pub fn one_line(text: &str) -> String {
    text.chars()
        .filter(|character| !matches!(character, '\n' | '\r'))
        .collect()
}

/// The text of the characters from the one with number `start` up to, but not including, the
/// one with number `end`.
pub fn slice(text: &str, start: usize, end: usize) -> String {
    let mut offset = 0;
    let mut chosen = String::new();
    for (index, length) in characters(text).into_iter().enumerate() {
        let next = offset + usize::from(length);
        if (start..end).contains(&index) {
            chosen.push_str(text.get(offset..next).unwrap_or_default());
        }
        offset = next;
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_with_an_accent_is_one_character() {
        // "e" and a combining acute accent, then "x": two characters, of three and one bytes.
        assert_eq!(characters("e\u{301}x"), [3, 1]);
        assert_eq!(length("e\u{301}x"), 2);
        // An emoji made of several code points is one character.
        assert_eq!(length("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"), 1);
        assert_eq!(length(""), 0);
        assert_eq!(characters("http://a/é"), [1, 1, 1, 1, 1, 1, 1, 1, 1, 2]);
    }

    #[test]
    fn the_lengths_add_up_to_the_text() {
        for text in [
            "",
            "about:blank",
            "é/é/é",
            "a\u{301}\u{302}\u{303}b",
            "日本語",
        ] {
            let bytes: usize = characters(text).iter().map(|l| usize::from(*l)).sum();
            assert_eq!(bytes, text.len(), "{text:?}");
        }
    }

    #[test]
    fn a_character_too_long_for_accesskit_is_cut_between_code_points() {
        // A letter with 200 combining accents of two bytes each: one cluster, 401 bytes.
        let long = format!("a{}", "\u{301}".repeat(200));
        let lengths = characters(&long);
        assert!(lengths.len() > 1);
        assert_eq!(
            lengths.iter().map(|l| usize::from(*l)).sum::<usize>(),
            long.len()
        );
        // Every piece ends where a code point ends.
        let mut offset = 0;
        for length in lengths {
            offset += usize::from(length);
            assert!(long.is_char_boundary(offset));
        }
    }

    #[test]
    fn a_caret_is_kept_inside_the_text() {
        let caret = Caret {
            anchor: 3,
            focus: 40,
        };
        assert_eq!(
            caret.within(10),
            Caret {
                anchor: 3,
                focus: 10
            }
        );
        assert_eq!(caret.start(), 3);
        assert_eq!(caret.end(), 40);
        assert!(!caret.is_collapsed());
        assert!(Caret::at(5).is_collapsed());
        // A caret that moves backwards: the end that moves is before the end that stays.
        let backwards = Caret {
            anchor: 15,
            focus: 8,
        };
        assert_eq!((backwards.start(), backwards.end()), (8, 15));
    }

    #[test]
    fn a_text_put_in_from_outside_is_one_line() {
        assert_eq!(one_line("a\r\nb\nc"), "abc");
        assert_eq!(one_line("https://example.org/"), "https://example.org/");
        assert_eq!(one_line(""), "");
    }

    #[test]
    fn a_slice_is_counted_in_characters() {
        assert_eq!(slice("https://example.org/", 8, 15), "example");
        assert_eq!(slice("e\u{301}xy", 1, 2), "x");
        assert_eq!(slice("e\u{301}xy", 0, 1), "e\u{301}");
        assert_eq!(slice("abc", 2, 99), "c");
        assert_eq!(slice("abc", 2, 2), "");
    }
}
