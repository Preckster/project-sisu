// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The find bar as a machine (rules FP1 to FP8 of `docs/design/ux/find-and-zoom.md`): whether it
//! is open, the text, what the count says, and the questions to put to the page.
//!
//! It asks nothing itself. Each call that changes what is to be found answers the [`Ask`] to send
//! to the page, and [`Bar::arrived`] takes the answer.

use super::{Answer, Ask, Facts};
use crate::strings::find as words;

/// What the count says.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Count {
    /// There is nothing to count: the field is empty, or the bar is closed.
    #[default]
    Nothing,
    /// The page has no match.
    None,
    /// The match that is current, counted from 0, and how many there are.
    At { index: usize, total: usize },
}

/// The find bar of a window.
#[derive(Clone, Debug, Default)]
pub struct Bar {
    open: bool,
    /// What was typed. Kept after the bar is closed, so that it is there when the bar is opened
    /// again (rule FP6); never written anywhere.
    query: String,
    count: Count,
    /// The number of the last question asked, and of the one that comes next.
    asked: u64,
}

impl Bar {
    /// Whether the bar is shown.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// What was typed.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Opens the bar (Ctrl+F), or finds again if it was open. If there is text from the last time
    /// the page is searched for it at once (rule FP6); the field has the text selected.
    pub fn open(&mut self) -> Option<Ask> {
        self.open = true;
        self.ask(None, 0)
    }

    /// Closes the bar and forgets what it counted. The text stays (rule FP6).
    pub fn close(&mut self) {
        self.open = false;
        self.count = Count::Nothing;
        // An answer that is still on its way is for a bar that is not there.
        self.asked += 1;
    }

    /// The text of the field was changed: the page is searched again from the top (rule FP5).
    pub fn edit(&mut self, text: String) -> Option<Ask> {
        self.query = text;
        self.ask(None, 0)
    }

    /// Goes to the next match (`forward`) or the previous one; the bar is opened if it was
    /// closed (rule FP5). Nothing is asked of a field that has no text.
    pub fn step(&mut self, forward: bool) -> Option<Ask> {
        self.open = true;
        let current = match self.count {
            Count::At { index, .. } => Some(index),
            Count::Nothing | Count::None => None,
        };
        self.ask(current, if forward { 1 } else { -1 })
    }

    fn ask(&mut self, current: Option<usize>, step: i32) -> Option<Ask> {
        self.asked += 1;
        let query = collapse(&self.query);
        if query.is_empty() {
            self.count = Count::Nothing;
            return None;
        }
        Some(Ask {
            id: self.asked,
            query,
            current,
            step,
        })
    }

    /// Takes what the page answered. An answer to a question that is not the last is thrown away,
    /// and so is any answer when the bar is closed. `None` is a page that could not be searched
    /// (the script failed), which counts as no match.
    pub fn arrived(&mut self, id: u64, answer: Option<Answer>) {
        if !self.open || id != self.asked {
            return;
        }
        self.count = match answer {
            Some(Answer {
                total,
                index: Some(index),
            }) if index < total => Count::At { index, total },
            _ => Count::None,
        };
    }

    /// The words of the count: `2 of 3`, `No matches`, or nothing (rule FP3).
    pub fn count_text(&self) -> String {
        match self.count {
            Count::Nothing => String::new(),
            Count::None => words::NO_MATCHES.to_owned(),
            Count::At { index, total } => words::count(index + 1, total),
        }
    }

    /// What the window shows and the tree is made from, while the bar is open.
    pub fn facts(&self) -> Option<Facts> {
        self.open.then(|| Facts {
            query: self.query.clone(),
            count: self.count_text(),
        })
    }
}

/// The text with runs of white space made one space and no space at either end, which is what
/// the window looks for in the text of the page (rule FP7). White space is what the page's own
/// language calls so ([`super::matcher::is_space`]).
pub fn collapse(text: &str) -> String {
    super::matcher::collapse(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(total: usize, index: usize) -> Option<Answer> {
        Some(Answer {
            total,
            index: Some(index),
        })
    }

    #[test]
    fn a_closed_bar_shows_nothing_and_opening_it_shows_an_empty_field() {
        let mut bar = Bar::default();
        assert!(!bar.is_open());
        assert_eq!(bar.facts(), None);
        assert_eq!(bar.open(), None);
        assert!(bar.is_open());
        assert_eq!(
            bar.facts(),
            Some(Facts {
                query: String::new(),
                count: String::new()
            })
        );
    }

    #[test]
    fn typing_asks_for_the_first_match_and_the_count_reads_when_the_answer_comes() {
        let mut bar = Bar::default();
        bar.open();
        let ask = bar.edit("needle".to_owned()).expect("a question");
        assert_eq!(ask.query, "needle");
        assert_eq!((ask.current, ask.step), (None, 0));
        // Nothing is said until the page answers.
        assert_eq!(bar.count_text(), "");
        bar.arrived(ask.id, answer(3, 0));
        assert_eq!(bar.count_text(), "1 of 3");
    }

    #[test]
    fn next_and_previous_step_from_the_current_match_and_the_page_wraps() {
        let mut bar = Bar::default();
        bar.open();
        let first = bar.edit("needle".to_owned()).unwrap();
        bar.arrived(first.id, answer(3, 0));
        let next = bar.step(true).unwrap();
        assert_eq!((next.current, next.step), (Some(0), 1));
        bar.arrived(next.id, answer(3, 1));
        assert_eq!(bar.count_text(), "2 of 3");
        let back = bar.step(false).unwrap();
        assert_eq!((back.current, back.step), (Some(1), -1));
        bar.arrived(back.id, answer(3, 0));
        // Before the first is the last: the page says so by its answer, and the count follows.
        let wrapped = bar.step(false).unwrap();
        assert_eq!((wrapped.current, wrapped.step), (Some(0), -1));
        bar.arrived(wrapped.id, answer(3, 2));
        assert_eq!(bar.count_text(), "3 of 3");
    }

    #[test]
    fn a_word_that_is_not_there_says_so_and_an_empty_field_says_nothing() {
        let mut bar = Bar::default();
        bar.open();
        let ask = bar.edit("zebra".to_owned()).unwrap();
        bar.arrived(
            ask.id,
            Some(Answer {
                total: 0,
                index: None,
            }),
        );
        assert_eq!(bar.count_text(), "No matches");
        // Stepping with no match asks again, from nowhere.
        let again = bar.step(true).unwrap();
        assert_eq!(again.current, None);
        assert_eq!(bar.edit(String::new()), None);
        assert_eq!(bar.count_text(), "");
        assert_eq!(bar.step(true), None);
    }

    #[test]
    fn an_answer_to_an_old_question_or_to_a_closed_bar_is_thrown_away() {
        let mut bar = Bar::default();
        bar.open();
        let old = bar.edit("nee".to_owned()).unwrap();
        let new = bar.edit("needle".to_owned()).unwrap();
        bar.arrived(old.id, answer(9, 0));
        assert_eq!(bar.count_text(), "");
        bar.arrived(new.id, answer(3, 0));
        assert_eq!(bar.count_text(), "1 of 3");
        let last = bar.step(true).unwrap();
        bar.close();
        bar.arrived(last.id, answer(3, 1));
        assert_eq!(bar.count_text(), "");
        assert!(!bar.is_open());
    }

    #[test]
    fn closing_keeps_the_text_and_opening_searches_for_it_again() {
        let mut bar = Bar::default();
        bar.open();
        let ask = bar.edit("needle".to_owned()).unwrap();
        bar.arrived(ask.id, answer(3, 1));
        bar.close();
        assert_eq!(bar.query(), "needle");
        let again = bar.open().expect("the old text is searched for");
        assert_eq!(
            (again.query.as_str(), again.current, again.step),
            ("needle", None, 0)
        );
    }

    #[test]
    fn stepping_with_the_bar_closed_opens_it() {
        let mut bar = Bar::default();
        bar.open();
        bar.edit("needle".to_owned());
        bar.close();
        let ask = bar.step(true).expect("a question");
        assert!(bar.is_open());
        assert_eq!(ask.step, 1);
    }

    #[test]
    fn runs_of_white_space_are_one_space_and_the_ends_are_trimmed() {
        assert_eq!(collapse("  two \t words\n"), "two words");
        assert_eq!(collapse("   "), "");
        let mut bar = Bar::default();
        bar.open();
        assert_eq!(bar.edit("   ".to_owned()), None);
    }

    #[test]
    fn an_answer_that_does_not_make_sense_is_no_match() {
        let mut bar = Bar::default();
        bar.open();
        let ask = bar.edit("needle".to_owned()).unwrap();
        bar.arrived(ask.id, None);
        assert_eq!(bar.count_text(), "No matches");
        let ask = bar.edit("needles".to_owned()).unwrap();
        bar.arrived(ask.id, answer(2, 5));
        assert_eq!(bar.count_text(), "No matches");
    }
}
