/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Where an unquoted `url(` that is not valid ends (issue #948). The CSS standard skips an
//! escaped character in it, so `\)` does not end it and `\\)` does. cssparser 0.38.0 read the
//! two the other way round when the escape comes right after a space; our fork has the correction.
//! The style sheets go through Stylo, so this also fails if Stylo gets a copy of its own.

use servo_arc::Arc;
use style::context::QuirksMode;
use style::media_queries::MediaList;
use style::shared_lock::{SharedRwLock, ToCssWithGuard};
use style::stylesheets::{AllowImportRules, Origin, Stylesheet, StylesheetInDocument};
use url::Url;

/// The rules that are left of a style sheet, as text.
fn rules(css: &str) -> Vec<String> {
    let lock = SharedRwLock::new();
    let media = Arc::new(lock.wrap(MediaList::empty()));
    let sheet = Stylesheet::from_str(
        css,
        Url::parse("about:blank").unwrap().into(),
        Origin::Author,
        media,
        lock.clone(),
        None,
        None,
        QuirksMode::NoQuirks,
        AllowImportRules::Yes,
    );
    let guard = lock.read();
    sheet
        .contents(&guard)
        .rules(&guard)
        .iter()
        .map(|rule| rule.to_css_string(&guard).to_string())
        .collect()
}

#[test]
fn test_escaped_parenthesis_does_not_end_a_bad_url() {
    assert_eq!(
        rules(r"p { background: url(foo \) ; color: red; } ) ; color: green; } q { color: blue; }"),
        ["p { color: green; }", "q { color: blue; }"],
    );
}

#[test]
fn test_parenthesis_after_an_escaped_backslash_ends_a_bad_url() {
    assert_eq!(
        rules(r"p { background: url(foo \\) ; color: green; } q { color: blue; }"),
        ["p { color: green; }", "q { color: blue; }"],
    );
}
