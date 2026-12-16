// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the typed text is in the text of the page (rules FP5, FP7 and FP9 of
//! `docs/design/ux/find-and-zoom.md`).
//!
//! This is done in the window, in Rust, and not in the page: the script that reads the page
//! ([`super::script::collect_source`]) takes no argument and gives back the text that the page
//! shows, run by run, and the script that selects a match ([`super::script::select_source`])
//! is given only the number of a run and two numbers in it. What the person typed never enters
//! the page, so a page that has replaced a function of the language cannot read it.
//!
//! Places are counted in UTF-16 units, which is how the page counts the characters of its
//! text.

/// Where one match is: in which run of text, from which unit, and how many units.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place {
    /// The number of the run, counted from 0 in the order of the page.
    pub run: usize,
    pub start: usize,
    pub len: usize,
    /// The length of the whole run, which the page checks against its own when it selects, so
    /// that a page that changed in between is not selected in the wrong place.
    pub of: usize,
}

/// The characters that the language of the page calls white space (`\s` of a regular
/// expression). The script collapses runs of them in the page's text to one space, so the typed
/// text has to be collapsed with the same set: a character that one of the two treats as a space
/// and the other does not would never be found.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{000B}'
            | '\u{000C}'
            | '\r'
            | ' '
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// The text with runs of white space made one space and no space at either end.
pub fn collapse(text: &str) -> String {
    text.split(is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// One unit of text as it is compared: a letter in lower case, if that is one unit; anything else
/// as it is, so that places stay the same length.
fn fold(unit: u16) -> u16 {
    let Some(letter) = char::from_u32(u32::from(unit)) else {
        // Half of a pair of units: no letter by itself.
        return unit;
    };
    let mut lower = letter.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(one), None) => u16::try_from(u32::from(one)).unwrap_or(unit),
        _ => unit,
    }
}

fn folded(text: &str) -> Vec<u16> {
    text.encode_utf16().map(fold).collect()
}

/// Every place the query is in the text of the page, in the order of the page, at most `most`.
/// `runs` is what the script of the page answered: the text of each run, one after the other,
/// with a line feed between them (white space in a run has been made one space, so a run has no
/// line feed of its own). A match never crosses two runs, nor the `\0` that the script puts
/// where the page has a line break. Matches do not overlap.
pub fn search(runs: &str, query: &str, most: usize) -> Vec<Place> {
    let wanted = folded(&collapse(query));
    if wanted.is_empty() || wanted.contains(&0) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (run, text) in runs.split('\n').enumerate() {
        let haystack = folded(text);
        let mut from = 0;
        while found.len() < most {
            let Some(at) = find_from(&haystack, &wanted, from) else {
                break;
            };
            found.push(Place {
                run,
                start: at,
                len: wanted.len(),
                of: haystack.len(),
            });
            from = at + wanted.len();
        }
        if found.len() >= most {
            break;
        }
    }
    found
}

/// The first place at or after `from` where `needle` is in `haystack`.
fn find_from(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    (from..=haystack.len() - needle.len()).find(|&at| haystack[at..at + needle.len()] == *needle)
}

/// The match to select, counted from 0: the first for a new search (`step` 0), otherwise the one
/// after or before the current one, round the ends (rule FP5). `count` is more than 0.
pub fn choose(count: usize, current: Option<usize>, step: i32) -> usize {
    if count == 0 {
        return 0;
    }
    if step == 0 {
        return 0;
    }
    match current {
        Some(current) if current < count => {
            let count = i64::try_from(count).unwrap_or(i64::MAX);
            let current = i64::try_from(current).unwrap_or(0);
            let moved = (current + i64::from(step)).rem_euclid(count);
            usize::try_from(moved).unwrap_or(0)
        },
        _ if step > 0 => 0,
        _ => count - 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(runs: &str, query: &str) -> Vec<(usize, usize, usize)> {
        search(runs, query, 100)
            .into_iter()
            .map(|place| (place.run, place.start, place.len))
            .collect()
    }

    #[test]
    fn a_word_is_found_in_every_run_in_the_order_of_the_page_whatever_its_case() {
        let runs = "The needle\nA Needle in it, and NEEDLE\nnothing";
        assert_eq!(
            places(runs, "needle"),
            [(0, 4, 6), (1, 2, 6), (1, 27, 6)],
            "{runs:?}"
        );
        assert_eq!(places(runs, "zebra"), []);
        assert_eq!(places(runs, ""), []);
        assert_eq!(places(runs, "   "), []);
    }

    #[test]
    fn a_match_carries_the_length_of_its_run() {
        let found = search("ab needle\nneedle", "needle", 10);
        assert_eq!(
            found,
            [
                Place {
                    run: 0,
                    start: 3,
                    len: 6,
                    of: 9
                },
                Place {
                    run: 1,
                    start: 0,
                    len: 6,
                    of: 6
                },
            ]
        );
    }

    #[test]
    fn matches_do_not_overlap_and_do_not_cross_runs_or_line_breaks() {
        assert_eq!(places("aaaa", "aa"), [(0, 0, 2), (0, 2, 2)]);
        assert_eq!(places("nee\ndle", "needle"), []);
        assert_eq!(places("nee\u{0}dle", "needle"), []);
        assert_eq!(places("nee\u{0}dle", "nee\u{0}dle"), [], "no typed text has a break");
    }

    #[test]
    fn white_space_in_the_typed_text_is_one_space_whatever_kind_it_is() {
        let runs = "two words after a break";
        assert_eq!(places(runs, "two  words"), [(0, 0, 9)]);
        assert_eq!(places(runs, "two\t\u{a0}\u{feff}words"), [(0, 0, 9)]);
        assert_eq!(places(runs, "  words after  "), [(0, 4, 11)]);
        // The next-line character is not white space of the page, and is not made a space.
        assert_eq!(places("a\u{85}b", "a b"), []);
        assert_eq!(places("a\u{85}b", "a\u{85}b"), [(0, 0, 3)]);
        assert_eq!(collapse("  two \t words\n"), "two words");
        assert_eq!(collapse("\u{feff}"), "");
    }

    #[test]
    fn places_are_counted_in_units_of_the_pages_own_text() {
        // The face is two units in the page's text; the match after it starts at 3.
        let runs = "\u{1F600} needle";
        assert_eq!(places(runs, "needle"), [(0, 3, 6)]);
        assert_eq!(places(runs, "\u{1F600} N"), [(0, 0, 4)]);
        // Letters that change case in more than one unit are compared as they are.
        assert_eq!(places("\u{130}stanbul", "stanbul"), [(0, 1, 7)]);
        assert_eq!(places("STRASSE", "strasse"), [(0, 0, 7)]);
        assert_eq!(places("\u{c9}COLE", "\u{e9}cole"), [(0, 0, 5)]);
    }

    #[test]
    fn no_more_than_the_most_asked_for_are_found() {
        let runs = "a a a a a a\na a a a";
        assert_eq!(search(runs, "a", 4).len(), 4);
        assert_eq!(search(runs, "a", 100).len(), 10);
        assert_eq!(search(runs, "a", 0).len(), 0);
    }

    #[test]
    fn next_and_previous_go_round_the_ends() {
        assert_eq!(choose(3, None, 0), 0);
        assert_eq!(choose(3, Some(2), 0), 0, "a new search starts at the top");
        assert_eq!(choose(3, Some(0), 1), 1);
        assert_eq!(choose(3, Some(2), 1), 0, "after the last is the first");
        assert_eq!(choose(3, Some(0), -1), 2, "before the first is the last");
        assert_eq!(choose(3, None, 1), 0);
        assert_eq!(choose(3, None, -1), 2);
        assert_eq!(choose(3, Some(7), -1), 2, "a current match that is gone");
        assert_eq!(choose(1, Some(0), 1), 0);
        assert_eq!(choose(0, None, 1), 0);
    }
}
