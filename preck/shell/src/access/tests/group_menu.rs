// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu of a group of tabs in the tree (rules GR4 and GR13 of
//! `docs/design/ux/tab-groups.md`).

use accesskit::Toggled;

use super::*;
use crate::group_menu::{GroupMenu, Stop};
use crate::tab::Tabs;
use crate::tab::group::Colour;

/// The window with the menu of its one group open.
fn open(focus: Focus) -> State {
    let mut tabs = Tabs::default();
    let (group, _) = tabs.new_group(0).expect("a tab");
    tabs.rename_group(group, "Research");
    State {
        group_menu: GroupMenu::new(&tabs, group),
        focus,
        ..state()
    }
}

#[test]
fn gr13_the_menu_has_a_named_field_radio_items_and_menu_items() {
    let name = Focus::GroupMenu(Some(Stop::Name));
    let update = build(&open(name), &layout());
    let node = |id: NodeId| {
        &update
            .nodes
            .iter()
            .find(|(other, _)| *other == id)
            .expect("the node")
            .1
    };
    let menu = node(GROUP_MENU);
    assert_eq!(menu.role(), Role::Menu);
    assert_eq!(menu.label(), Some("Group menu"));
    assert_eq!(menu.children().len(), 10);
    let field = node(menu.children()[0]);
    assert_eq!(field.role(), Role::TextInput);
    assert_eq!(field.label(), Some("Group name"));
    assert_eq!(field.value(), Some("Research"));
    for (at, colour) in Colour::ALL.into_iter().enumerate() {
        let item = node(menu.children()[at + 1]);
        assert_eq!(item.role(), Role::MenuItemRadio);
        assert_eq!(item.label(), Some(colour.word()));
        assert_eq!(item.toggled(), Some(Toggled::from(colour == Colour::Blue)));
    }
    let entries: Vec<Option<&str>> = menu.children()[7..]
        .iter()
        .map(|id| node(*id).label())
        .collect();
    assert_eq!(
        entries,
        [
            Some("New tab in group"),
            Some("Ungroup"),
            Some("Close group")
        ]
    );
    assert!(node(WINDOW).children().contains(&GROUP_MENU));
    assert_eq!(update.focus, menu.children()[0]);
}

#[test]
fn a_node_of_a_control_is_read_back_and_tab_stays_in_the_menu() {
    let open_state = open(Focus::GroupMenu(None));
    let stops = open_state.group_menu.as_ref().expect("it").stops();
    for stop in &stops {
        let node = group_menu_stop_node(*stop);
        assert_eq!(group_menu_stop_of(node), Some(*stop));
        assert_eq!(focus_of(node, 1), Some(Focus::GroupMenu(Some(*stop))));
    }
    let (first, last) = (
        Focus::GroupMenu(Some(Stop::Name)),
        Focus::GroupMenu(Some(Stop::Close)),
    );
    assert_eq!(Focus::order(&open_state).len(), stops.len());
    assert_eq!(last.next(&open_state), first);
    assert_eq!(
        Focus::GroupMenu(None).settled(&open_state),
        Focus::GroupMenu(None)
    );
    assert_eq!(first.settled(&state()), Focus::Tab(0));
}
