// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the sidebar of the four pages in the accessibility tree.

use super::*;
use crate::sidebar::{Current, Entry, Sidebar};

fn with_sidebar(current: Current) -> State {
    State {
        side: Some(Sidebar {
            current,
            bookmarks: 24,
            downloads: 2,
            version: "1.4.3".to_owned(),
        }),
        ..plain_state()
    }
}

fn node(update: &TreeUpdate, id: NodeId) -> &Node {
    let (_, node) = update
        .nodes
        .iter()
        .find(|(other, _)| *other == id)
        .unwrap_or_else(|| panic!("no node {id:?}"));
    node
}

#[test]
fn the_sidebar_is_a_navigation_of_two_lists_of_links_before_the_page() {
    let update = build(&with_sidebar(Current::History), &Layout::default());
    assert_eq!(node(&update, PAGE).children().first(), Some(&SIDE_NAV));
    let nav = node(&update, SIDE_NAV);
    assert_eq!(nav.role(), Role::Navigation);
    let lists: Vec<_> = nav.children().iter().map(|id| node(&update, *id)).collect();
    assert_eq!(
        lists
            .iter()
            .map(|list| (list.label().unwrap(), list.children().len()))
            .collect::<Vec<_>>(),
        [("Library", 3), ("Settings", 7)]
    );
    let history = node(&update, side_node(Entry::History));
    assert_eq!(history.role(), Role::Link);
    assert_eq!(history.aria_current(), Some(AriaCurrent::Page));
    let bookmarks = node(&update, side_node(Entry::Bookmarks));
    assert_eq!(bookmarks.aria_current(), None);
    assert_eq!(bookmarks.description(), Some("24"));
    assert!(bookmarks.supports_action(Action::Click));
    assert!(bookmarks.supports_action(Action::Focus));
}

#[test]
fn on_settings_the_sidebar_holds_the_library_only() {
    let update = build(&with_sidebar(Current::Settings), &Layout::default());
    assert_eq!(node(&update, SIDE_NAV).children().len(), 1);
}

#[test]
fn a_page_without_a_sidebar_has_none_in_the_tree() {
    let update = build(&plain_state(), &Layout::default());
    assert!(update.nodes.iter().all(|(id, _)| *id != SIDE_NAV));
}

#[test]
fn the_keyboard_on_an_entry_is_said_and_read_back() {
    let entry = Entry::Downloads;
    let state = State {
        focus: Focus::Side(entry),
        ..with_sidebar(Current::Bookmarks)
    };
    assert_eq!(
        focused(&state),
        (side_node(entry), Some("Downloads".to_owned()))
    );
    assert_eq!(focus_of(side_node(entry), 1), Some(Focus::Side(entry)));
    assert_eq!(side_entry_of(side_node(entry)), Some(entry));
    assert_eq!(side_entry_of(SIDE_NAV), None);
}
