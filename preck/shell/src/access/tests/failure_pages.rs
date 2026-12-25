// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of failure pages in the accessibility tree.

use super::*;
use crate::page::PageState;

const CONNECT: &str = "client error (Connect)";

/// A node below another, as (role, name, value, description).
type Child = (Role, Option<String>, Option<String>, Option<String>);

/// The nodes below a node.
fn children_of(tree: &Tree, id: NodeId) -> Vec<Child> {
    let tree_state = tree.state();
    let node = tree_state
        .node_by_tree_local_id(id, TreeId::ROOT)
        .expect("a node");
    node.children()
        .map(|child| {
            let name = if child.label_comes_from_value() {
                child.value()
            } else {
                child.label()
            };
            (child.role(), name, child.value(), child.description())
        })
        .collect()
}

#[test]
fn the_page_for_a_crash_is_said_when_it_comes() {
    let page = PageState {
        url: Some("https://example.org/".to_owned()),
        crashed: Some("gone".to_owned()),
        ..PageState::default()
    };
    let screen = notice::State::default()
        .screen(&page)
        .expect("a page of ours");
    let crashed = State {
        ours: Some(screen),
        page_tree: page_tree(true, false),
        ..state()
    };
    let update = build(&crashed, &layout());
    let document = node_named(&update, Role::Document, "This page stopped working");
    assert_eq!(document.live(), Some(Live::Polite));

    // The page for a load that failed is told by the tab's new title instead.
    let failed = page_of_ours(
        &failure(
            crate::page::LoadFailureKind::Error,
            "https://example.org/",
            CONNECT,
        ),
        false,
        false,
    );
    let update = build(&failed, &layout());
    let document = node_named(&update, Role::Document, "This page could not be loaded");
    assert_eq!(document.live(), None);
}

#[test]
fn the_line_is_a_status_between_the_toolbar_and_the_page() {
    let mut state = state();
    state.line = Some(row(&[line::Button::Copy, line::Button::Close], false));
    let tree = read(&state, &layout());
    let roles: Vec<Role> = tree
        .state()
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
            Role::Status,
            Role::Group,
            Role::Status
        ]
    );
    let update = build(&state, &layout());
    let line_node = node_named(&update, Role::Status, "Message");
    assert_eq!(line_node.live(), Some(Live::Polite));
    // The sentence as text, then the buttons; "Close" is named for what it closes.
    let found = children_of(&tree, LINE);
    assert_eq!(
        found
            .iter()
            .map(|(role, name, ..)| (*role, name.as_deref()))
            .collect::<Vec<_>>(),
        [
            (Role::Label, Some("This browser cannot open ftp addresses.")),
            (Role::Button, Some("Copy the address")),
            (Role::Button, Some("Close this message")),
        ]
    );
    let tree_state = tree.state();
    for index in 0..2 {
        let button = tree_state
            .node_by_tree_local_id(line_button_node(index), TreeId::ROOT)
            .expect("a button of the line");
        assert!(button.data().supports_action(Action::Click));
        assert!(button.data().supports_action(Action::Focus));
    }
}

#[test]
fn the_line_says_copied_after_the_address_was_copied() {
    let mut state = state();
    state.line = Some(row(&[line::Button::Copy, line::Button::Close], true));
    let tree = read(&state, &layout());
    let found = children_of(&tree, LINE);
    assert_eq!(found.len(), 4);
    assert_eq!(found[3].0, Role::Label);
    assert_eq!(found[3].1.as_deref(), Some("Copied."));
    // The plain line has no "Copy the address".
    state.line = Some(row(&[line::Button::Close], false));
    let found = children_of(&read(&state, &layout()), LINE);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].1.as_deref(), Some("Close this message"));
}

#[test]
fn the_line_does_not_take_the_keyboard_and_its_buttons_can_have_it() {
    let mut state = state();
    state.line = Some(row(&[line::Button::Copy, line::Button::Close], false));
    // The keyboard is still on the page when the line appears.
    assert_eq!(focused(&state).0, PAGE);
    state.focus = Focus::Line(1);
    let (node, name) = focused(&state);
    assert_eq!(node, line_button_node(1));
    assert_eq!(name.as_deref(), Some("Close this message"));
    assert_eq!(focus_of(node, 1), Some(Focus::Line(1)));
    assert_eq!(focus_of(line_button_node(0), 1), Some(Focus::Line(0)));
}

#[test]
fn a_page_for_a_failed_load_is_a_document_named_by_its_heading() {
    let state = page_of_ours(
        &failure(
            crate::page::LoadFailureKind::Error,
            "https://example.org/",
            CONNECT,
        ),
        false,
        false,
    );
    let screen = state.ours.clone().expect("a page");
    let tree = read(&state, &layout());
    let roles: Vec<Role> = tree
        .state()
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
            Role::Document,
            Role::Status
        ]
    );
    let tree_state = tree.state();
    let document = tree_state
        .node_by_tree_local_id(OURS, TreeId::ROOT)
        .expect("the document");
    assert_eq!(
        document.label().as_deref(),
        Some("This page could not be loaded")
    );
    // The sentences are its description (NA2), and also text inside it.
    assert_eq!(
        document.description().as_deref(),
        Some(screen.description().as_str())
    );
    let found = children_of(&tree, OURS);
    assert_eq!(
        found.iter().map(|(role, ..)| *role).collect::<Vec<_>>(),
        [
            Role::Label,
            Role::Label,
            Role::Button,
            Role::Button,
            Role::Button
        ]
    );
    assert_eq!(found[0].1.as_deref(), Some(screen.sentences[0].as_str()));
    assert_eq!(found[2].1.as_deref(), Some("Try again"));
    assert_eq!(found[3].1.as_deref(), Some("Report this site"));
    assert_eq!(found[4].1.as_deref(), Some("Details"));
    // "Details" says that it is closed, and the engine's words are not in the tree.
    let details = tree_state
        .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
        .expect("Details");
    assert_eq!(details.data().is_expanded(), Some(false));
    assert!(
        !outline(&build(&state, &layout())).contains(CONNECT),
        "the engine's words are behind Details"
    );
    // The keyboard is on the first button (NK2), and the heading is the tab's name (NA5).
    let (node, name) = focused(&state);
    assert_eq!(node, ours_button_node(0));
    assert_eq!(name.as_deref(), Some("Try again"));
    assert_eq!(
        tree_state
            .node_by_tree_local_id(NodeId(TAB_FIRST), TreeId::ROOT)
            .expect("the tab")
            .label()
            .as_deref(),
        Some("This page could not be loaded")
    );
}

#[test]
fn details_opened_puts_the_engines_words_in_the_page_as_text() {
    let state = page_of_ours(
        &failure(
            crate::page::LoadFailureKind::Error,
            "https://example.org/",
            CONNECT,
        ),
        false,
        true,
    );
    let tree = read(&state, &layout());
    let found = children_of(&tree, OURS);
    let texts: Vec<&str> = found
        .iter()
        .filter(|(role, ..)| *role == Role::Label)
        .filter_map(|(_, name, ..)| name.as_deref())
        .collect();
    assert_eq!(texts.len(), 4);
    assert_eq!(
        texts[2],
        "What the browser's engine reported, in its own words:"
    );
    assert_eq!(texts[3], CONNECT);
    let tree_state = tree.state();
    let details = tree_state
        .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
        .expect("Details");
    assert_eq!(details.data().is_expanded(), Some(true));
    assert!(details.data().supports_action(Action::Expand));
    assert!(details.description().is_some());
}

#[test]
fn the_page_for_a_port_with_no_button_has_the_keyboard_itself() {
    let mut state = page_of_ours(
        &failure(
            crate::page::LoadFailureKind::Error,
            "http://127.0.0.1:25/",
            "Request attempted on bad port",
        ),
        false,
        false,
    );
    let document = |state: &State| {
        let tree = read(state, &layout());
        let tree_state = tree.state();
        tree_state
            .node_by_tree_local_id(OURS, TreeId::ROOT)
            .expect("the document")
            .label()
    };
    assert_eq!(
        document(&state).as_deref(),
        Some("This address cannot be opened")
    );
    // With the engine's words (as the engine gives them) "Details" is the one button.
    assert_eq!(state.ours.as_ref().expect("a page").buttons.len(), 1);
    // With no button at all, the page is where the keyboard is (NK2).
    if let Some(screen) = state.ours.as_mut() {
        screen.buttons.clear();
    }
    state.page_stops = 0;
    state.focus = Focus::Page;
    assert_eq!(focused(&state).0, PAGE);
}

#[test]
fn the_certificate_warning_closed_and_open() {
    let failure = failure(
        crate::page::LoadFailureKind::Certificate,
        "https://expired.example/",
        "invalid peer certificate: Expired",
    );
    let closed = page_of_ours(&failure, false, false);
    let tree = read(&closed, &layout());
    let found = children_of(&tree, OURS);
    let names: Vec<&str> = found
        .iter()
        .filter_map(|(_, name, ..)| name.as_deref())
        .collect();
    assert_eq!(
        names[3..],
        ["Go back", "Try again", "More", "Report this site"],
        "three sentences, then the buttons"
    );
    let tree_state = tree.state();
    let document = tree_state
        .node_by_tree_local_id(OURS, TreeId::ROOT)
        .expect("the document");
    assert_eq!(
        document.label().as_deref(),
        Some("This browser could not check that this is really expired.example")
    );
    assert!(
        document
            .description()
            .is_some_and(|text| text.ends_with("Nothing of yours has been sent to it."))
    );
    // The keyboard is on "Go back" (NC2).
    assert_eq!(focused(&closed).1.as_deref(), Some("Go back"));
    let more = tree_state
        .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
        .expect("More");
    assert_eq!(more.data().is_expanded(), Some(false));

    let open = page_of_ours(&failure, false, true);
    let tree = read(&open, &layout());
    let tree_state = tree.state();
    let more = tree_state
        .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
        .expect("More");
    assert_eq!(more.data().is_expanded(), Some(true));
    let found = children_of(&tree, OURS);
    let texts: Vec<&str> = found
        .iter()
        .filter(|(role, ..)| *role == Role::Label)
        .filter_map(|(_, name, ..)| name.as_deref())
        .collect();
    assert_eq!(
        texts[3..],
        [
            "What the browser's engine reported, in its own words:",
            "invalid peer certificate: Expired",
            "If expired.example opens without a warning in another browser on this computer, report the site."
        ]
    );
    // There is no button that goes on; the report is a button of the page.
    let outline = outline(&build(&open, &layout()));
    assert!(!outline.contains("anyway"), "{outline}");
    assert!(outline.contains("Report this site"), "{outline}");
    assert!(!outline.contains("Allow certificate"), "{outline}");
}

#[test]
fn the_page_that_asks_is_a_document_with_three_buttons() {
    let state = page_of_ours(
        &failure(
            crate::page::LoadFailureKind::Error,
            "https://nothing.example/",
            CONNECT,
        ),
        true,
        false,
    );
    let tree = read(&state, &layout());
    let tree_state = tree.state();
    let document = tree_state
        .node_by_tree_local_id(OURS, TreeId::ROOT)
        .expect("the document");
    assert_eq!(
        document.label().as_deref(),
        Some("nothing.example could not be reached with encryption")
    );
    let found = children_of(&tree, OURS);
    let buttons: Vec<&str> = found
        .iter()
        .filter(|(role, ..)| *role == Role::Button)
        .filter_map(|(_, name, ..)| name.as_deref())
        .collect();
    assert_eq!(
        buttons,
        [
            "Go back",
            "Try again",
            "Open http://nothing.example without encryption",
            "Report this site"
        ]
    );
    assert_eq!(focused(&state).1.as_deref(), Some("Go back"));
}

#[test]
fn every_control_of_these_pages_has_a_name_and_a_type() {
    let error =
        |address: &str, reason: &str| failure(crate::page::LoadFailureKind::Error, address, reason);
    let cert = failure(
        crate::page::LoadFailureKind::Certificate,
        "https://expired.example/",
        "invalid peer certificate: Expired",
    );
    let mut states = vec![
        page_of_ours(&error("https://example.org/", CONNECT), false, false),
        page_of_ours(&error("https://example.org/", CONNECT), false, true),
        page_of_ours(&error("https://nothing.example/", CONNECT), true, false),
        page_of_ours(
            &error("http://127.0.0.1:25/", "Request attempted on bad port"),
            false,
            true,
        ),
        page_of_ours(
            &error("https://example.org/", "Too many redirects"),
            false,
            true,
        ),
        page_of_ours(&cert, false, false),
        page_of_ours(&cert, false, true),
    ];
    for buttons in [
        vec![line::Button::Close],
        vec![line::Button::Copy, line::Button::Close],
    ] {
        let mut with_line = state();
        with_line.line = Some(row(&buttons, true));
        states.push(with_line);
    }
    for state in states {
        let update = build(&state, &layout());
        let tree = Tree::new(update.clone(), true);
        fn check(node: NodeRef, outline: &str) {
            assert_ne!(node.role(), Role::Unknown, "{outline}");
            let named = matches!(
                node.role(),
                Role::Button | Role::Document | Role::Status | Role::Group
            );
            if named {
                assert!(
                    !node.label().unwrap_or_default().is_empty(),
                    "a {:?} has no name\n{outline}",
                    node.role()
                );
            }
            // A button that cannot be pressed (Forward, with nowhere to go) is disabled, and
            // has neither action.
            if node.role() == Role::Button && !node.is_disabled() {
                assert!(node.data().supports_action(Action::Click), "{outline}");
                assert!(node.data().supports_action(Action::Focus), "{outline}");
            }
            if node.role() == Role::Label {
                assert!(
                    !node.value().unwrap_or_default().is_empty(),
                    "a text with no words\n{outline}"
                );
            }
            for child in node.children() {
                check(child, outline);
            }
        }
        check(tree.state().root(), &outline(&update));
        // Every button of the page can be given the keyboard from outside, and the stops
        // are exactly the buttons.
        for focus in Focus::order(&state) {
            let node = keyboard_node(&State {
                focus,
                ..state.clone()
            });
            assert!(
                tree.state()
                    .node_by_tree_local_id(node, TreeId::ROOT)
                    .is_some(),
                "{focus:?}"
            );
            if let Focus::Stop(_) | Focus::Line(_) = focus {
                assert_eq!(focus_of(node, 1), Some(focus));
            }
        }
    }
}

#[test]
fn the_engines_page_behind_a_page_of_ours_is_not_offered() {
    let state = page_of_ours(
        &failure(
            crate::page::LoadFailureKind::Certificate,
            "https://expired.example/",
            "invalid peer certificate: Expired",
        ),
        false,
        true,
    );
    // The graft holder is hidden: no tool is shown the engine's own page with its button
    // "Allow certificate temporarily".
    let tree = read(&state, &layout());
    let holder = tree
        .state()
        .node_by_tree_local_id(PAGE_HOLDER, TreeId::ROOT)
        .expect("the holder");
    assert!(holder.is_hidden());
}
