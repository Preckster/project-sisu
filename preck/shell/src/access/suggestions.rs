// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the suggestions under the address field.

use super::*;

/// The node of a row of the suggestions.
pub fn suggestion_node(index: usize) -> NodeId {
    NodeId(SUGGESTION_FIRST + index as u64)
}

/// The row of the suggestions that a node stands for, if it is one.
pub fn suggestion_of(node: NodeId) -> Option<usize> {
    node.0
        .checked_sub(SUGGESTION_FIRST)
        .filter(|index| *index < 1000)
        .and_then(|index| usize::try_from(index).ok())
}

/// The panel under the address field while it is open (rules G3 and BK11): the Enter line, what
/// is said of it when typing pauses, the name of each row, and the one that is highlighted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SuggestionList {
    pub enter: String,
    /// Empty until typing has paused (rule A5).
    pub announced: String,
    pub rows: Vec<String>,
    pub highlighted: Option<usize>,
}

/// The Enter line and the status that says it, and the list of suggestions under the address
/// field (rule BK11): a list box named "Suggestions", and an option for each row, named as rule
/// A4 of the address field says. With no rows there is no list.
pub(super) fn suggestion_nodes(
    list: &SuggestionList,
    layout: &Layout,
    nodes: &mut Vec<(NodeId, Node)>,
) {
    let mut enter = Node::new(Role::Button);
    enter.set_label(list.enter.clone());
    enter.add_action(Action::Click);
    set_bounds(&mut enter, layout, Part::EnterLine);
    nodes.push((ENTER_LINE, enter));
    let mut status = Node::new(Role::Status);
    status.set_live(Live::Polite);
    set_bounds(&mut status, layout, Part::EnterLine);
    if !list.announced.is_empty() {
        status.set_children(vec![ENTER_STATUS_TEXT]);
        let mut said = Node::new(Role::Label);
        said.set_value(list.announced.clone());
        set_bounds(&mut said, layout, Part::EnterLine);
        nodes.push((ENTER_STATUS_TEXT, said));
    }
    nodes.push((ENTER_STATUS, status));
    if list.rows.is_empty() {
        return;
    }
    let mut node = Node::new(Role::ListBox);
    node.set_label(strings::bookmarks::SUGGESTIONS);
    node.set_children(
        (0..list.rows.len())
            .map(suggestion_node)
            .collect::<Vec<_>>(),
    );
    node.set_size_of_set(list.rows.len());
    set_bounds(&mut node, layout, Part::Suggestions);
    nodes.push((SUGGESTIONS, node));
    for (index, name) in list.rows.iter().enumerate() {
        let mut row = Node::new(Role::ListBoxOption);
        row.set_label(name.clone());
        row.set_position_in_set(index);
        row.set_size_of_set(list.rows.len());
        row.set_selected(list.highlighted == Some(index));
        row.add_action(Action::Click);
        set_bounds(&mut row, layout, Part::Suggestion(index));
        nodes.push((suggestion_node(index), row));
    }
}
