// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of keyboard in the accessibility tree.

use super::*;

#[test]
fn the_tree_says_where_the_keyboard_is() {
    // A window opens with the keyboard on the page.
    let tree = read(&state(), &layout());
    let focus = tree.state().focus().expect("a focused node");
    assert_eq!(focus.role(), Role::Group);
    assert_eq!(focus.label().as_deref(), Some("Page"));
}

#[test]
fn the_node_that_has_the_keyboard_follows_the_control_that_has_it() {
    let mut state = state();
    state.tabs = vec!["Page one".to_owned(), "New tab".to_owned()];
    state.can_go_forward = true;
    let expected = [
        (Focus::Tab(0), "Page one"),
        (Focus::Tab(1), "New tab"),
        (Focus::Button(Command::NewTab), "Open a new tab"),
        (Focus::Window(WindowButton::Minimise), "Minimize"),
        (Focus::Window(WindowButton::Maximise), "Maximize"),
        (Focus::Window(WindowButton::Close), "Close"),
        (Focus::Button(Command::Back), "Back"),
        (Focus::Button(Command::Forward), "Forward"),
        (Focus::Button(Command::Reload), "Reload"),
        (Focus::Site, "Site information"),
        (Focus::Address, "Address"),
        (Focus::Button(Command::ShowBookmarks), "Bookmarks"),
        (Focus::Button(Command::ShowHistory), "History"),
        (Focus::Button(Command::OpenSettings), "Settings"),
        (Focus::Page, "Page"),
    ];
    // Every control that Tab visits is there, and each is reported as the one that has the
    // keyboard when it has it.
    assert_eq!(
        Focus::order(&state),
        expected.map(|(focus, _)| focus).to_vec()
    );
    for (focus, name) in expected {
        state.focus = focus;
        let (node, label) = focused(&state);
        assert_eq!(node, node_of(focus), "{focus:?}");
        assert_eq!(label.as_deref(), Some(name), "{focus:?}");
        assert_eq!(focus_of(node, state.tabs.len()), Some(focus));
    }
}

#[test]
fn the_window_describes_the_title_bar_it_draws() {
    let mut state = state();
    // With the system's title bar there is nothing of ours to say.
    state.window_buttons = None;
    let tree = read(&state, &layout());
    assert!(
        tree.state()
            .node_by_tree_local_id(TITLE_BAR, TreeId::ROOT)
            .is_none()
    );
    assert!(!Focus::order(&state).contains(&Focus::Window(WindowButton::Close)));

    state.window_buttons = Some(false);
    let order = Focus::order(&state);
    let new_tab = order
        .iter()
        .position(|focus| *focus == Focus::Button(Command::NewTab))
        .expect("the button that opens a tab");
    assert_eq!(
        order[new_tab + 1..new_tab + 4],
        WindowButton::ALL.map(Focus::Window)
    );
    let outline = outline(&build(&state, &layout()));
    for name in ["System", "Minimize", "Maximize", "Close"] {
        assert!(outline.contains(name), "{name} in {outline}");
    }
    let tree = read(&state, &layout());
    for button in WindowButton::ALL {
        let node = tree
            .state()
            .node_by_tree_local_id(window_button_node(button), TreeId::ROOT)
            .expect("a button");
        assert_eq!(node.role(), Role::Button);
        assert_eq!(node.label().as_deref(), Some(button.name(false)));
        assert!(node.data().supports_action(Action::Click));
        assert!(node.data().supports_action(Action::Focus));
        assert_eq!(
            focus_of(window_button_node(button), 1),
            Some(Focus::Window(button))
        );
    }
    state.window_buttons = Some(true);
    state.focus = Focus::Window(WindowButton::Maximise);
    let (node, name) = focused(&state);
    assert_eq!(node, window_button_node(WindowButton::Maximise));
    assert_eq!(name.as_deref(), Some("Restore"));
}

#[test]
fn every_control_that_can_take_the_keyboard_says_so() {
    let mut state = state();
    state.can_go_forward = true;
    state.window_buttons = Some(false);
    let tree = read(&state, &layout());
    let tree_state = tree.state();
    for focus in Focus::order(&state) {
        let node = tree_state
            .node_by_tree_local_id(node_of(focus), TreeId::ROOT)
            .expect("a node");
        assert!(node.data().supports_action(Action::Focus), "{focus:?}");
    }
    // A button that cannot be pressed does not, and Tab does not stop there.
    state.can_go_forward = false;
    let tree = read(&state, &layout());
    let tree_state = tree.state();
    let forward = tree_state
        .node_by_tree_local_id(FORWARD, TreeId::ROOT)
        .expect("the Forward button");
    assert!(!forward.data().supports_action(Action::Focus));
    assert!(!Focus::order(&state).contains(&Focus::Button(Command::Forward)));
}

#[test]
fn a_node_that_is_not_a_control_does_not_take_the_keyboard() {
    for node in [WINDOW, TAB_LIST, TOOLBAR, STATUS, STATUS_TEXT, PANEL] {
        assert_eq!(focus_of(node, 1), None, "{node:?}");
    }
    assert_eq!(focus_of(NodeId(ADDRESS_TEXT), 1), None);
    // The second tab is not there in a window that has one.
    assert_eq!(focus_of(NodeId(TAB_FIRST + 1), 1), None);
}

#[test]
fn the_keyboard_is_never_reported_on_a_node_that_is_not_there() {
    // A button that was disabled while it had the keyboard: the tree reports the control
    // that took its place, and AccessKit's own reader accepts the tree.
    let mut state = state();
    state.can_go_back = false;
    state.focus = Focus::Button(Command::Back);
    assert_eq!(focused(&state).0, ADDRESS);
    // And a tab that has gone.
    state.focus = Focus::Tab(7);
    assert_eq!(focused(&state).0, NodeId(TAB_FIRST));
}

#[test]
fn the_keyboard_moving_makes_a_tree_that_a_second_update_accepts() {
    let mut state = state();
    let mut tree = read(&state, &layout());
    for focus in Focus::order(&state) {
        state.focus = focus;
        tree.update_and_process_changes(build(&state, &layout()), &mut NoChanges);
        let tree_state = tree.state();
        assert_eq!(
            tree_state.focus().expect("a focused node").locate().0,
            node_of(focus)
        );
    }
}

#[test]
fn the_keyboard_is_on_the_item_of_the_page_that_has_it() {
    let state = settings_state();
    let (node, label) = focused(&state);
    assert_eq!(label.as_deref(), Some("Search settings"));
    let keyboard = state
        .settings
        .as_ref()
        .and_then(|settings| settings.keyboard)
        .expect("an item has the keyboard");
    assert_eq!(node, settings_node(keyboard));
}
