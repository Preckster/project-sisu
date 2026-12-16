// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The scripts that a page is searched with (rules FP5, FP7 and FP9 of
//! `docs/design/ux/find-and-zoom.md`).
//!
//! The engine has no call for finding text, so the window runs scripts in the page
//! (`WebView::evaluate_javascript`), and they run in the page's own world. **What the person
//! typed is never put into either of them.** The first script takes no argument: it reads the text
//! that the page shows and gives it back in runs. The window finds the typed text in those runs
//! ([`super::matcher`]). The second script is given the number of a run and two places in it and
//! selects those characters and scrolls to them. Neither has a network call, and neither changes
//! anything of the page but its selection and its scroll.

use super::matcher::Place;

/// The most matches counted. A page with more says as many as this (rule FP7).
pub const MOST_MATCHES: usize = 10_000;

/// Reads the text that the page shows into runs, in the same way for both scripts, so that the
/// number of a run and a place in it mean the same in the second as in the first. Defines `runs`:
/// each has the text as a list of units (white space of any kind as one space), and for each unit
/// the text node and the place in it.
const WALK: &str = r#"var body = document.body;
    var runs = [];
    if (body) {
        var skipped = {
            SCRIPT: 1, STYLE: 1, NOSCRIPT: 1, TEMPLATE: 1, TEXTAREA: 1, SELECT: 1, OPTION: 1,
            HEAD: 1, TITLE: 1, IFRAME: 1, OBJECT: 1, CANVAS: 1
        };
        var blank = /\s/;
        // The text of the page in runs: the text nodes that stand one after another in one
        // block, so that a word split by a tag is one word, and a match never crosses two blocks.
        var displays = new Map();
        var display = function (element) {
            var known = displays.get(element);
            if (known === undefined) {
                known = window.getComputedStyle(element).display;
                displays.set(element, known);
            }
            return known;
        };
        var walker = document.createTreeWalker(body, 4, null);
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
                    run.text.push(c);
                }
                run.nodes.push(node);
                run.offsets.push(i);
            }
        }
    }"#;

/// What the first script does with the runs: the text of each, one after the other, with a line
/// feed between them (white space has been made one space, so a run has none of its own).
const COLLECT: &str = r#"var texts = [];
    for (var r = 0; r < runs.length; r++) { texts.push(runs[r].text.join('')); }
    return texts.join('\n');"#;

/// What the second script does: selects the characters from `start` for `len` units of run
/// number `which`, if the run is still as long as it was (`total`), and scrolls to them.
const SELECT: &str = r#"var r = runs[which];
    if (!r || r.text.length !== total || len < 1 || start < 0 || start + len > total) {
        return 'stale';
    }
    var last = start + len - 1;
    var first = r.nodes[start];
    var range = document.createRange();
    range.setStart(first, r.offsets[start]);
    range.setEnd(r.nodes[last], r.offsets[last] + 1);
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
    return 'selected';"#;

/// The first script, as the text to give the engine. It has no argument: nothing that was typed
/// is in it. It answers the text of the page, run by run, with a line feed between runs.
pub fn collect_source() -> String {
    format!("(function () {{\n    {WALK}\n    {COLLECT}\n}})()")
}

/// The second script. It is given the place of a match (numbers only) and selects it.
pub fn select_source(place: &Place) -> String {
    format!(
        "(function (which, start, len, total) {{\n    {WALK}\n    {SELECT}\n}})({}, {}, {}, {})",
        place.run, place.start, place.len, place.of
    )
}

/// What the second script answered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Selected {
    /// The match is selected.
    Yes,
    /// The page is not as it was when its text was read; the window reads it again.
    Stale,
    /// Anything else: the script failed, or a page tampered with the answer.
    No,
}

/// Reads the answer of the second script.
pub fn parse_selected(answer: &str) -> Selected {
    match answer {
        "selected" => Selected::Yes,
        "stale" => Selected::Stale,
        _ => Selected::No,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_script_has_no_argument_and_the_second_only_numbers() {
        let first = collect_source();
        assert!(first.starts_with("(function () {"), "{first}");
        assert!(first.ends_with("})()"), "{first}");
        let second = select_source(&Place {
            run: 4,
            start: 17,
            len: 6,
            of: 90,
        });
        assert!(second.starts_with("(function (which, start, len, total) {"));
        assert!(second.ends_with("})(4, 17, 6, 90)"), "{second}");
        // Nothing else comes in: no word of the typed text can be in a script, since a script
        // is made from constants and four numbers.
        assert_eq!(
            second.matches("})(").count(),
            1,
            "one call with the numbers"
        );
    }

    #[test]
    fn what_the_second_script_said_is_read_strictly() {
        assert_eq!(parse_selected("selected"), Selected::Yes);
        assert_eq!(parse_selected("stale"), Selected::Stale);
        for text in ["", "Selected", "selected ", "undefined", "3\n0", "0"] {
            assert_eq!(parse_selected(text), Selected::No, "{text:?}");
        }
    }

    #[test]
    fn the_scripts_send_nothing_and_change_only_the_selection_and_the_scroll() {
        // A check of the words of the scripts, since they cannot be run here: the page test
        // (`tests/find_page.rs`) runs them in the engine.
        for source in [WALK, COLLECT, SELECT] {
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
                "query",
            ] {
                assert!(!source.contains(forbidden), "{forbidden}");
            }
        }
        assert!(SELECT.contains("removeAllRanges"));
    }
}
