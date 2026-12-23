// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the menu button and of the menu (rule MN13 of
//! `docs/design/ux/menu.md`).

use super::*;
use crate::menu::{Entry, Item, Menu, Stop};
use crate::strings::menu as words;

/// The node of a control of the menu.
pub fn menu_stop_node(stop: Stop) -> NodeId {
    NodeId(
        MENU_STOP +
            match stop {
                Stop::Update => 0,
                Stop::ZoomOut => 1,
                Stop::ZoomReset => 2,
                Stop::ZoomIn => 3,
                Stop::Entry(entry) => {
                    10 + Entry::ALL
                        .iter()
                        .position(|other| *other == entry)
                        .unwrap_or(0) as u64
                },
            },
    )
}

/// The control of the menu that a node stands for, if it is one.
pub fn menu_stop_of(node: NodeId) -> Option<Stop> {
    match node.0.checked_sub(MENU_STOP)? {
        0 => Some(Stop::Update),
        1 => Some(Stop::ZoomOut),
        2 => Some(Stop::ZoomReset),
        3 => Some(Stop::ZoomIn),
        number => Entry::ALL
            .get(usize::try_from(number.checked_sub(10)?).ok()?)
            .copied()
            .map(Stop::Entry),
    }
}

/// The menu button: its name never changes; it says whether the menu is open, and while it
/// carries the dot, its description says why.
pub(super) fn menu_button_node(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let mut button = Node::new(role_named(words::MENU));
    button.set_label(words::MENU);
    if state.menu_dot {
        button.set_description(words::DOT);
    }
    button.set_expanded(state.menu.is_some());
    button.add_action(Action::Expand);
    button.add_action(Action::Collapse);
    button.add_action(Action::Click);
    button.add_action(Action::Focus);
    set_bounds(&mut button, layout, Part::MenuButton);
    nodes.push((MENU_BUTTON, button));
}

/// A control of the menu that does what a press does.
fn control(role: Role, label: &str, stop: Stop, usable: bool, layout: &Layout) -> Node {
    let mut node = Node::new(role);
    node.set_label(label);
    set_bounds(&mut node, layout, Part::MenuStop(stop));
    if usable {
        node.add_action(Action::Click);
        node.add_action(Action::Focus);
    } else {
        node.set_disabled();
    }
    node
}

/// The open menu: the line about an update first, as text, with its button; then each entry, a
/// menu item with its key as its accelerator, and the zoom row as a group of three buttons.
pub(super) fn menu_nodes(menu: &Menu, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let mut children = Vec::new();
    if let Some((line, button)) = &menu.line {
        let mut text = Node::new(Role::Label);
        text.set_value(line.clone());
        set_bounds(&mut text, layout, Part::MenuLine);
        children.push(MENU_LINE);
        nodes.push((MENU_LINE, text));
        if let Some(button) = button {
            let id = menu_stop_node(Stop::Update);
            children.push(id);
            nodes.push((
                id,
                control(Role::Button, button.label(), Stop::Update, true, layout),
            ));
        }
    }
    for Item {
        entry,
        keys,
        enabled,
    } in menu.items()
    {
        if *entry == Entry::Zoom {
            let mut group = Node::new(Role::Group);
            group.set_label(words::ZOOM);
            let mut three = Vec::new();
            for stop in [Stop::ZoomOut, Stop::ZoomReset, Stop::ZoomIn] {
                let label = stop.command().map_or("", Command::label);
                let mut node = control(Role::Button, label, stop, *enabled, layout);
                if stop == Stop::ZoomReset {
                    node.set_description(menu.zoom_words());
                }
                three.push(menu_stop_node(stop));
                nodes.push((menu_stop_node(stop), node));
            }
            group.set_children(three);
            children.push(MENU_ZOOM);
            nodes.push((MENU_ZOOM, group));
            continue;
        }
        let stop = Stop::Entry(*entry);
        let mut node = control(Role::MenuItem, entry.label(), stop, *enabled, layout);
        if let Some(keys) = keys {
            node.set_keyboard_shortcut(keys.clone());
        }
        children.push(menu_stop_node(stop));
        nodes.push((menu_stop_node(stop), node));
    }
    let mut node = Node::new(Role::Menu);
    node.set_label(words::MENU);
    set_bounds(&mut node, layout, Part::Menu);
    node.add_action(Action::Focus);
    node.set_children(children);
    nodes.push((MENU, node));
}
