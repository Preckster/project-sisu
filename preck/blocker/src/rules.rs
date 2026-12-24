// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The library's seat: the one module that names the matching library, `adblock` (Brave's
//! `adblock-rust`). To swap the library, replace this file and the `adblock` line of
//! `Cargo.toml`; nothing else in the crate, and nothing outside it, mentions the library. The
//! reasons for the choice, and the alternatives, are in `docs/decisions/0005-blocker-library.md`.
//!
//! What it asks of a library, and so of a replacement:
//!
//! - rules that stop a request, rules that let one go (`@@`), the options `third-party`, `domain`,
//!   a kind of request, `important` and `badfilter` (section 5.2 of the document);
//! - a rule it cannot read is ignored, and does not make the list unusable (BK2);
//! - a rule that hides, runs a script, changes an address or a page is not used (BK3). The library
//!   is asked for network rules only, so hiding rules are not even kept;
//! - a rule that stops and names a copy stops, and no copy is given (BK3);
//! - a request whose address does not begin with `http`, `https`, `ws` or `wss` is let go.

use adblock::Engine;
use adblock::lists::{FilterFormat, FilterSet, ParseOptions, ParsedLine, RuleTypes, parse_filter};
use adblock::request::Request;

use crate::conditions;
use crate::request::{Answer, Question};

/// The rules of the lists in use, built and ready to answer.
pub struct Rules {
    engine: Engine,
}

/// What building the rules left out, summed over the lists.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Built {
    pub skipped: conditions::Skipped,
}

impl Rules {
    /// Builds the rules from the text of the lists, in order. Conditions are worked out first
    /// (BK4). A line that cannot be read is skipped by the library (BK2).
    pub fn build<S: AsRef<str>>(texts: &[S]) -> (Rules, Built) {
        let mut set = FilterSet::new(false);
        let mut built = Built::default();
        for text in texts {
            let (kept, skipped) = conditions::prepare(text.as_ref());
            built.skipped.under_condition += skipped.under_condition;
            built.skipped.condition_lines += skipped.condition_lines;
            built.skipped.includes += skipped.includes;
            set.add_filter_list(kept, options());
        }
        let engine = Engine::new_with_filter_set(set);
        (Rules { engine }, built)
    }

    /// The answer for a question (BK1). The hook always names a page: `request::page_for` gives
    /// [`crate::request::UNKNOWN_PAGE`] when none is known. Only a question with an empty page is
    /// asked about as if the page were the request's own site.
    pub fn ask(&self, question: &Question) -> Answer {
        let page = if question.page.is_empty() {
            question.address.as_str()
        } else {
            question.page.as_str()
        };
        let request =
            match Request::new(&question.address, page, question.kind.library_word(), "GET") {
                Ok(request) => request,
                // An address the library cannot read is one no rule can name.
                Err(_) => return Answer::LetGo,
            };
        if self.engine.check_network_request(&request).should_block() {
            Answer::Stop
        } else {
            Answer::LetGo
        }
    }
}

fn options() -> ParseOptions {
    ParseOptions {
        format: FilterFormat::Standard,
        // BK3: only the rules that stop and let go. Hiding and scripts are not kept.
        rule_types: RuleTypes::NetworkOnly,
        ..ParseOptions::default()
    }
}

/// Whether at least one line of the texts is a rule that this version can read (BC8: "at least
/// one rule can be read"). It stops at the first.
pub fn any_rule_can_be_read<S: AsRef<str>>(texts: &[S]) -> bool {
    for text in texts {
        let (kept, _) = conditions::prepare(text.as_ref());
        for line in kept.lines() {
            if matches!(
                parse_filter(line, false, options()),
                Ok(ParsedLine::Network(_))
            ) {
                return true;
            }
        }
    }
    false
}

/// How many lines of the texts are rules that this version can read. Slower than
/// [`any_rule_can_be_read`], since it reads every line: for tests and for the measurement.
pub fn count_rules_that_can_be_read<S: AsRef<str>>(texts: &[S]) -> usize {
    let mut count = 0;
    for text in texts {
        let (kept, _) = conditions::prepare(text.as_ref());
        count += kept
            .lines()
            .filter(|line| {
                matches!(
                    parse_filter(line, false, options()),
                    Ok(ParsedLine::Network(_))
                )
            })
            .count();
    }
    count
}

/// A name for the library, for the lines of the report.
pub const LIBRARY: &str = "adblock 0.13.7";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::RequestKind;

    const CONDITIONS: &str =
        "!#if env_mobile\n||mobile-only.example^\n!#else\n||not-mobile.example^\n!#endif\n";

    fn question(host: &str) -> Question {
        Question::new(
            format!("https://{host}/x.js"),
            RequestKind::Script,
            "https://news.example/",
        )
    }

    #[test]
    fn the_library_takes_the_lines_of_conditions_for_comments() {
        // BK4: why the crate works conditions out before the library sees a list. The library,
        // given the text as it is, uses the rules on both sides of a condition. If a version of
        // the library learns to read conditions, this test fails, and `conditions.rs` and the
        // decision record have to be looked at again.
        let mut set = FilterSet::new(false);
        set.add_filter_list(CONDITIONS.to_owned(), options());
        let engine = Engine::new_with_filter_set(set);
        for host in ["mobile-only.example", "not-mobile.example"] {
            let request = Request::new(
                &question(host).address,
                "https://news.example/",
                "script",
                "GET",
            )
            .unwrap();
            assert!(
                engine.check_network_request(&request).should_block(),
                "{host}: the library read the condition itself"
            );
        }
    }

    #[test]
    fn the_crate_hands_the_library_only_what_holds() {
        let (rules, built) = Rules::build(&[CONDITIONS]);
        assert_eq!(rules.ask(&question("mobile-only.example")), Answer::LetGo);
        assert_eq!(rules.ask(&question("not-mobile.example")), Answer::Stop);
        assert_eq!(built.skipped.under_condition, 1);
    }

    #[test]
    fn a_rule_that_hides_is_not_a_rule_that_stops() {
        assert!(!any_rule_can_be_read(&[
            "##.ad-banner\nexample.org#@#.x\n! a comment\n"
        ]));
        assert!(any_rule_can_be_read(&["! a comment\n||ads.example^\n"]));
        assert_eq!(
            count_rules_that_can_be_read(&["||a.example^\n@@||b.example^\n##.x\n"]),
            2
        );
    }

    #[test]
    fn an_address_the_library_cannot_read_is_let_go() {
        let (rules, _) = Rules::build(&["||ads.example^\n"]);
        let odd = Question::new(
            "not an address",
            RequestKind::Other,
            "https://news.example/",
        );
        assert_eq!(rules.ask(&odd), Answer::LetGo);
        let no_page = Question::new("https://ads.example/a.js", RequestKind::Script, "");
        assert_eq!(rules.ask(&no_page), Answer::Stop);
    }

    #[test]
    fn a_third_party_rule_needs_the_page_and_a_question_with_no_page_at_all_is_not_one() {
        let (rules, _) = Rules::build(&["||widgets.example^$third-party\n"]);
        // The page is named (the hook gives the tab's address when the referrer is empty):
        // another site's request is a third party's, and is stopped.
        let named = Question::new(
            "https://widgets.example/w.js",
            RequestKind::Script,
            "https://news.example/story",
        );
        assert_eq!(rules.ask(&named), Answer::Stop);
        // An empty page is taken as the request's own site, which is not a third party.
        let own = Question::new("https://widgets.example/w.js", RequestKind::Script, "");
        assert_eq!(rules.ask(&own), Answer::LetGo);
        // No page is known: the hook does not send an empty one, and the request is stopped as
        // another site's (issue #787).
        let unknown = Question::new(
            "https://widgets.example/w.js",
            RequestKind::Script,
            crate::request::page_for(None, None, None),
        );
        assert_eq!(rules.ask(&unknown), Answer::Stop);
    }
}
