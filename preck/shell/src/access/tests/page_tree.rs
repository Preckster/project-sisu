// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of page tree in the accessibility tree.

use super::*;

#[test]
fn with_no_page_tree_the_page_group_is_empty() {
    let tree = read(&state(), &layout());
    let tree_state = tree.state();
    let page = tree_state
        .node_by_tree_local_id(PAGE, TreeId::ROOT)
        .expect("the page");
    assert_eq!(page.role(), Role::Group);
    assert_eq!(page.children().count(), 0);
    assert!(
        tree_state
            .node_by_tree_local_id(PAGE_GRAFT, TreeId::ROOT)
            .is_none()
    );
}

#[test]
fn a_page_tree_hangs_from_the_graft_below_the_page_group() {
    let mut state = state();
    state.page_tree = page_tree(false, true);
    let tree = read(&state, &layout());
    let tree_state = tree.state();
    let graft = tree_state
        .node_by_tree_local_id(PAGE_GRAFT, TreeId::ROOT)
        .expect("the graft");
    assert!(graft.is_graft());
    assert_eq!(
        graft.data().tree_id(),
        page_tree(false, true).map(|tree| tree.id)
    );
    let page = tree_state
        .node_by_tree_local_id(PAGE, TreeId::ROOT)
        .expect("the page");
    assert_eq!(page.role(), Role::Group);
    assert_eq!(page.label().as_deref(), Some("Page"));
    // Windows' own controls stay where they were, and the page is still the third.
    let roles: Vec<Role> = tree_state
        .root()
        .children()
        .map(|child| child.role())
        .collect();
    assert_eq!(
        roles,
        [
            Role::TabList,
            Role::TitleBar,
            Role::Toolbar,
            Role::Group,
            Role::Status
        ]
    );
    // The graft exists before the page's first tree: the engine's trees may follow at once.
    assert_eq!(
        missing_controls(&build(&state, &layout())),
        Vec::<&str>::new()
    );
}

#[test]
fn the_keyboard_goes_to_the_graft_only_when_the_page_has_it_and_its_tree_is_there() {
    let mut state = state();
    // The page's tree is asked for but has not arrived: the keyboard stays on the group.
    state.page_tree = page_tree(false, true);
    assert_eq!(focused(&state).0, PAGE);
    // Arrived: AccessKit would stop the program if the keyboard were on a graft with no tree,
    // which is why it was not put there before. Here nothing of the page is in the reader,
    // so the reader's focus is the graft's place; what matters is the id in the update.
    state.page_tree = page_tree(true, true);
    assert_eq!(build(&state, &layout()).focus, PAGE_GRAFT);
    // A window's own page is what is shown: the engine's blank page behind it has nothing
    // to give the keyboard to.
    state.page_tree = page_tree(true, false);
    assert_eq!(build(&state, &layout()).focus, PAGE);
    // Another control has it: it stays there.
    state.page_tree = page_tree(true, true);
    state.focus = Focus::Address;
    assert_eq!(build(&state, &layout()).focus, ADDRESS);
}

#[test]
fn the_graft_is_hidden_while_the_window_shows_one_of_its_own_pages() {
    let mut state = state();
    state.page_tree = page_tree(true, false);
    let tree = read(&state, &layout());
    let holder = tree
        .state()
        .node_by_tree_local_id(PAGE_HOLDER, TreeId::ROOT)
        .expect("the holder");
    assert!(holder.is_hidden());
    state.page_tree = page_tree(true, true);
    // The keyboard is not on the page here: AccessKit stops at a focused graft whose tree it
    // has not been given, and this test gives it none.
    state.focus = Focus::Address;
    let tree = read(&state, &layout());
    let holder = tree
        .state()
        .node_by_tree_local_id(PAGE_HOLDER, TreeId::ROOT)
        .expect("the holder");
    assert!(!holder.is_hidden());
}
