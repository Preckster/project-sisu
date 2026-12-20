// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of find in the accessibility tree.

use super::*;

/// A page of the web with the find bar open and the page zoomed to 150%
/// (`docs/design/ux/find-and-zoom.md`, rules FP3 and PZ5).
fn find_state() -> State {
    State {
        title: "Find page - Preck".to_owned(),
        tabs: vec!["Find page".to_owned()],
        address: "http://127.0.0.1:8733/find.html".to_owned(),
        focus: Focus::Find,
        find: Some(FindFacts {
            query: "needle".to_owned(),
            count: "2 of 3".to_owned(),
        }),
        zoom: Some(ZoomIndicator {
            percent: 150,
            default_percent: 100,
        }),
        ..plain_state()
    }
}

#[test]
fn the_find_bar_and_the_zoom_indicator_are_in_the_tree() {
    let update = build(&find_state(), &Layout::default());
    let text = uia_lines(&update);
    let expected = include_str!("../../../uia-expected-find-tree.txt")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    assert_eq!(
        text, expected,
        "the tree of the find bar differs from preck/shell/uia-expected-find-tree.txt; \
         this is what the tree says:\n{text}"
    );
    // The zoom button says what it does, the field has the keyboard, and the count is a
    // polite status.
    let found = build(&find_state(), &Layout::default());
    let zoom = node_named(&found, Role::Button, "Zoom 150%");
    assert_eq!(zoom.description(), Some("Press to go back to 100%"));
    assert_eq!(keyboard_node(&find_state()), FIND_FIELD);
    let count = node_named(&found, Role::Status, strings_find::COUNT);
    assert_eq!(count.live(), Some(Live::Polite));
    // With no text typed there is nothing to count and the steps cannot be pressed.
    let mut empty = find_state();
    empty.find = Some(FindFacts::default());
    let tree = build(&empty, &Layout::default());
    assert!(node_named(&tree, Role::Button, strings_find::NEXT).is_disabled());
    assert!(!node_named(&tree, Role::Button, strings_find::CLOSE).is_disabled());
    assert_eq!(
        Focus::order(&empty)
            .into_iter()
            .filter(|focus| matches!(focus, Focus::Find | Focus::Button(_)))
            .collect::<Vec<_>>(),
        [
            Focus::Button(Command::NewTab),
            Focus::Button(Command::ZoomReset),
            Focus::Button(Command::ShowBookmarks),
            Focus::Button(Command::ShowHistory),
            Focus::Button(Command::OpenSettings),
            Focus::Find,
            Focus::Button(Command::FindClose),
        ]
    );
    // Closed again, neither is in the tree.
    let none = build(&plain_state(), &Layout::default());
    assert!(
        none.nodes
            .iter()
            .all(|(id, _)| *id != FIND_BAR && *id != ZOOM)
    );
}
