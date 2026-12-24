// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the menu of a group of tabs (rule GR13 of
//! `docs/design/ux/tab-groups.md`: the menus are menus, the colours radio items).

use super::*;
use crate::group_menu::{GroupMenu, Stop};
use crate::tab::group::Colour;

/// The node of a control.
pub fn group_menu_stop_node(stop: Stop) -> NodeId {
    NodeId(
        GROUP_MENU_STOP +
            match stop {
                Stop::Name => 0,
                Stop::NewTab => 1,
                Stop::Ungroup => 2,
                Stop::Close => 3,
                Stop::Colour(colour) => 10 + colour as u64,
            },
    )
}

/// The control that a node stands for, if it is one.
pub fn group_menu_stop_of(node: NodeId) -> Option<Stop> {
    match node.0.checked_sub(GROUP_MENU_STOP)? {
        0 => Some(Stop::Name),
        1 => Some(Stop::NewTab),
        2 => Some(Stop::Ungroup),
        3 => Some(Stop::Close),
        number @ 10..16 => Colour::ALL
            .get(usize::try_from(number - 10).ok()?)
            .copied()
            .map(Stop::Colour),
        _ => None,
    }
}

/// The open menu: the field of the name, a radio item for each colour, and the entries.
pub(super) fn group_menu_nodes(
    menu: &GroupMenu,
    layout: &Layout,
    nodes: &mut Vec<(NodeId, Node)>,
) {
    let mut children = Vec::new();
    for stop in menu.stops() {
        let (role, label) = match stop {
            Stop::Name => (Role::TextInput, strings::GROUP_MENU_NAME),
            Stop::Colour(colour) => (Role::MenuItemRadio, colour.word()),
            Stop::NewTab => (Role::MenuItem, strings::GROUP_MENU_NEW_TAB),
            Stop::Ungroup => (Role::MenuItem, strings::GROUP_MENU_UNGROUP),
            Stop::Close => (Role::MenuItem, strings::GROUP_MENU_CLOSE),
        };
        let mut node = Node::new(role);
        node.set_label(label);
        set_bounds(&mut node, layout, Part::GroupMenuStop(stop));
        node.add_action(Action::Focus);
        match stop {
            Stop::Name => {
                node.set_value(menu.name.clone());
                node.add_action(Action::SetValue);
            },
            Stop::Colour(colour) => {
                node.set_toggled(Toggled::from(colour == menu.colour));
                node.add_action(Action::Click);
            },
            _ => node.add_action(Action::Click),
        }
        let id = group_menu_stop_node(stop);
        children.push(id);
        nodes.push((id, node));
    }
    let mut node = Node::new(Role::Menu);
    node.set_label(strings::GROUP_MENU);
    set_bounds(&mut node, layout, Part::GroupMenu);
    node.add_action(Action::Focus);
    node.set_children(children);
    nodes.push((GROUP_MENU, node));
}
