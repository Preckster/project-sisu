// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the sidebar of the four pages (`sidebar.rs`).

use super::*;
use crate::sidebar::{Current, Entry, LIBRARY, Sidebar};
use crate::strings::sidebar as words;

/// The sidebar, a navigation landmark, and its two lists.
pub const SIDE_NAV: NodeId = NodeId(70_000);
const SIDE_LIBRARY: NodeId = NodeId(70_001);
const SIDE_SETTINGS: NodeId = NodeId(70_002);
/// The entries are the nodes from this one on: `SIDE_FIRST + the number of the entry`.
const SIDE_FIRST: u64 = 70_100;

/// The node of an entry of the sidebar.
pub fn side_node(entry: Entry) -> NodeId {
    NodeId(SIDE_FIRST + entry.number() as u64)
}

/// The entry that a node stands for, if it is one.
pub fn side_entry_of(node: NodeId) -> Option<Entry> {
    Entry::from_number(usize::try_from(node.0.checked_sub(SIDE_FIRST)?).ok()?)
}

/// The nodes of the sidebar: "Library" and, but on Settings, which has its own list of them,
/// the categories. Each entry is a link; the page that is shown says that it is the current one.
pub(super) fn sidebar_nodes(sidebar: &Sidebar, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let entries = sidebar.entries();
    let (library, categories) = entries.split_at(LIBRARY.len());
    let mut lists = vec![(SIDE_LIBRARY, words::LIBRARY, library)];
    if sidebar.current != Current::Settings {
        lists.push((SIDE_SETTINGS, words::SETTINGS, categories));
    }
    let mut nav = Node::new(Role::Navigation);
    nav.set_label(words::NAV);
    nav.set_children(lists.iter().map(|(id, ..)| *id).collect::<Vec<_>>());
    let mut all: Option<Rect> = None;
    for (list_id, name, entries) in lists {
        let mut list = Node::new(Role::List);
        list.set_label(name);
        list.set_size_of_set(entries.len());
        list.set_children(
            entries
                .iter()
                .map(|entry| side_node(*entry))
                .collect::<Vec<_>>(),
        );
        let mut bounds: Option<Rect> = None;
        for (at, entry) in entries.iter().enumerate() {
            let mut node = Node::new(Role::Link);
            node.set_label(entry.name());
            if let Some(trailing) = sidebar.trailing(*entry) {
                node.set_description(trailing);
            }
            node.set_position_in_set(at);
            if sidebar.is_current(*entry) {
                node.set_aria_current(AriaCurrent::Page);
            }
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
            if let Some(rect) = layout.parts.get(&Part::Side(*entry)) {
                node.set_bounds(*rect);
                bounds = Some(bounds.map_or(*rect, |all| all.union(*rect)));
            }
            nodes.push((side_node(*entry), node));
        }
        if let Some(rect) = bounds {
            list.set_bounds(rect);
            all = Some(all.map_or(rect, |all| all.union(rect)));
        }
        nodes.push((list_id, list));
    }
    if let Some(rect) = all {
        nav.set_bounds(rect);
    }
    nodes.push((SIDE_NAV, nav));
}
