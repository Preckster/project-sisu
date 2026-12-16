// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The script that a page is searched with (rules FP5, FP7 and FP9 of
//! `docs/design/ux/find-and-zoom.md`).
//!
//! The engine has no call for finding text, so the window runs a script in the page
//! (`WebView::evaluate_javascript`). The script reads the text that the page shows, finds the
//! query in it, selects the match that was asked for and scrolls to it, and answers two numbers:
//! how many matches there are and which one it selected. It has no network call and changes
//! nothing of the page but its selection and its scroll.

use super::{Answer, Ask};

/// The most matches counted. A page with more says as many as this (rule FP7).
pub const MOST_MATCHES: usize = 10_000;

/// The body of the script. `QUERY`, `CURRENT` and `STEP` are replaced by [`source`].
const BODY: &str = r#"(function (query, current, step, most) {
    var none = '0\n-1';
    var body = document.body;
    if (!body || !query) { return none; }
    var skipped = {
        SCRIPT: 1, STYLE: 1, NOSCRIPT: 1, TEMPLATE: 1, TEXTAREA: 1, SELECT: 1, OPTION: 1,
        HEAD: 1, TITLE: 1, IFRAME: 1, OBJECT: 1, CANVAS: 1
    };
    var blank = /\s/;
    function fold(letter) {
        var low = letter.toLowerCase();
        return low.length === 1 ? low : letter;
    }
    // The query as it is looked for: white space as one space, letters in lower case.
    var wanted = '';
    for (var q = 0; q < query.length; q++) {
        var l = query.charAt(q);
        if (blank.test(l)) {
            if (wanted.length && wanted.charAt(wanted.length - 1) !== ' ') { wanted += ' '; }
        } else {
            wanted += fold(l);
        }
    }
    wanted = wanted.replace(/ $/, '');
    if (!wanted) { return none; }

    // The text of the page in runs: the text nodes that stand one after another in one block,
    // so that a word split by a tag is one word, and a match never crosses two blocks.
    var displays = new Map();
    function display(element) {
        var known = displays.get(element);
        if (known === undefined) {
            known = window.getComputedStyle(element).display;
            displays.set(element, known);
        }
        return known;
    }
    var walker = document.createTreeWalker(body, 4, null);
    var runs = [];
    var run = null;
    var node;
    while ((node = walker.nextNode())) {
        var parent = node.parentElement;
        if (!parent) { continue; }
        var hidden = false;
        for (var up = parent; up; up = up.parentElement) {
            if (skipped[up.tagName]) { hidden = true; break; }
        }
        if (hidden) { continue; }
        if (parent.getClientRects().length === 0) { continue; }
        if (window.getComputedStyle(parent).visibility !== 'visible') { continue; }
        var block = parent;
        while (block && block !== body) {
            var kind = display(block);
            if (kind !== 'inline' && kind !== 'contents') { break; }
            block = block.parentElement;
        }
        if (!run || run.block !== block) {
            run = { block: block, text: [], nodes: [], offsets: [] };
            runs.push(run);
        }
        // A line break is not a space the page's text has, and no match crosses it.
        var before = node.previousSibling;
        if (before && before.nodeName === 'BR' && run.text.length) {
            run.text.push('\u0000');
            run.nodes.push(node);
            run.offsets.push(0);
        }
        var data = node.data;
        for (var i = 0; i < data.length; i++) {
            var c = data.charAt(i);
            if (blank.test(c)) {
                if (run.text.length && run.text[run.text.length - 1] === ' ') { continue; }
                run.text.push(' ');
            } else {
                run.text.push(fold(c));
            }
            run.nodes.push(node);
            run.offsets.push(i);
        }
    }

    // Every place the query is, in the order of the page.
    var found = [];
    for (var r = 0; r < runs.length && found.length < most; r++) {
        var haystack = runs[r].text.join('');
        var from = 0;
        for (;;) {
            var at = haystack.indexOf(wanted, from);
            if (at < 0) { break; }
            found.push({ run: runs[r], at: at });
            from = at + wanted.length;
            if (found.length >= most) { break; }
        }
    }
    var count = found.length;
    if (count === 0) { return none; }

    // The match to select: the first, or the one after or before the one that was current.
    var index = 0;
    if (step !== 0) {
        if (current === null || current < 0 || current >= count) {
            index = step > 0 ? 0 : count - 1;
        } else {
            index = (((current + step) % count) + count) % count;
        }
    }
    var match = found[index];
    var last = match.at + wanted.length - 1;
    var first = match.run.nodes[match.at];
    var end = match.run.nodes[last];
    var range = document.createRange();
    range.setStart(first, match.run.offsets[match.at]);
    range.setEnd(end, match.run.offsets[last] + 1);
    var selection = window.getSelection();
    if (selection) {
        selection.removeAllRanges();
        selection.addRange(range);
    }
    // Into view, in the middle of the page when it is not in view already.
    var place = first.parentElement;
    if (place && place.scrollIntoView) {
        place.scrollIntoView({ block: 'center', inline: 'nearest' });
    }
    return count + '\n' + index;
})"#;

/// The script for a question, as the text to give the engine.
pub fn source(ask: &Ask) -> String {
    format!(
        "{BODY}({}, {}, {}, {MOST_MATCHES})",
        // JSON writes a text as a string that JavaScript reads as the same text.
        serde_json::to_string(&ask.query).unwrap_or_else(|_| "\"\"".to_owned()),
        match ask.current {
            Some(index) => index.to_string(),
            None => "null".to_owned(),
        },
        ask.step,
    )
}

/// What the script answered: the count, a line break and the number of the match it selected
/// (-1 for none). Anything else is not an answer.
pub fn parse(answer: &str) -> Option<Answer> {
    let (total, index) = answer.split_once('\n')?;
    let total: usize = total.parse().ok()?;
    let index: i64 = index.parse().ok()?;
    let index = usize::try_from(index).ok();
    match (total, index) {
        (0, None) => Some(Answer { total, index: None }),
        (total, Some(index)) if index < total => Some(Answer {
            total,
            index: Some(index),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(query: &str, current: Option<usize>, step: i32) -> Ask {
        Ask {
            id: 1,
            query: query.to_owned(),
            current,
            step,
        }
    }

    #[test]
    fn the_answer_is_a_count_and_the_place_of_the_match() {
        assert_eq!(
            parse("3\n0"),
            Some(Answer {
                total: 3,
                index: Some(0)
            })
        );
        assert_eq!(
            parse("3\n2"),
            Some(Answer {
                total: 3,
                index: Some(2)
            })
        );
        assert_eq!(
            parse("0\n-1"),
            Some(Answer {
                total: 0,
                index: None
            })
        );
    }

    #[test]
    fn what_is_not_an_answer_is_refused() {
        for text in [
            "", "3", "3\n", "x\n1", "3\n3", "0\n0", "2\n-1", "-1\n0", "3 0", "3\n1\n", "\n",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_script_carries_the_query_as_a_string_whatever_it_holds() {
        let source = source(&ask("say \"hi\"\n</script>\u{2028}", Some(2), -1));
        assert!(source.ends_with(", 2, -1, 10000)"), "{source}");
        assert!(
            source.contains(r#"("say \"hi\"\n</script>"#),
            "the query is a JSON string"
        );
        assert!(source.starts_with("(function (query, current, step, most)"));
        let first = super::source(&ask("needle", None, 0));
        assert!(first.ends_with("(\"needle\", null, 0, 10000)"), "{first}");
    }

    #[test]
    fn the_script_sends_nothing_and_changes_only_the_selection_and_the_scroll() {
        // A check of the words of the script, since it cannot be run here: the page test
        // (`tests/find_page.rs`) runs it in the engine.
        for forbidden in [
            "fetch",
            "XMLHttpRequest",
            "WebSocket",
            "sendBeacon",
            "innerHTML",
            "textContent =",
            "appendChild",
            "insertBefore",
            "createElement",
            "document.write",
            "eval(",
            "localStorage",
            "cookie",
        ] {
            assert!(!BODY.contains(forbidden), "{forbidden}");
        }
        assert!(BODY.contains("removeAllRanges"));
    }
}
