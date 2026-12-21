// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the find bar and the zoom indicator.

use super::*;

/// The find bar (rule FP3 of `docs/design/ux/find-and-zoom.md`): a group named "Find in page"
/// that holds the field, the count (a polite status, so that a screen reader says "2 of 3" when
/// it changes, with the text a child as for the line) and the buttons "Previous match", "Next
/// match" and "Close find bar".
pub(super) fn find_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let Some(find) = &state.find else {
        return;
    };
    let mut bar = Node::new(Role::Group);
    bar.set_label(strings_find::BAR);
    set_bounds(&mut bar, layout, Part::Find);
    bar.set_children(vec![
        FIND_FIELD,
        FIND_COUNT,
        FIND_PREVIOUS,
        FIND_NEXT,
        FIND_CLOSE,
    ]);
    nodes.push((FIND_BAR, bar));

    let mut field = Node::new(Role::TextInput);
    field.set_label(strings_find::FIELD);
    field.set_value(find.query.clone());
    field.set_placeholder(strings_find::PLACEHOLDER);
    field.add_action(Action::Focus);
    set_bounds(&mut field, layout, Part::FindField);
    nodes.push((FIND_FIELD, field));

    let mut count = Node::new(Role::Status);
    count.set_label(strings_find::COUNT);
    count.set_live(Live::Polite);
    set_bounds(&mut count, layout, Part::Find);
    if !find.count.is_empty() {
        count.set_children(vec![FIND_COUNT_TEXT]);
        let mut text = Node::new(Role::Label);
        text.set_value(find.count.clone());
        set_bounds(&mut text, layout, Part::Find);
        nodes.push((FIND_COUNT_TEXT, text));
    }
    nodes.push((FIND_COUNT, count));

    for command in [Command::FindPrevious, Command::FindNext, Command::FindClose] {
        let Some(id) = button_node(command) else {
            continue;
        };
        let mut button = Node::new(Role::Button);
        button.set_label(command.label());
        set_bounds(&mut button, layout, Part::FindButton(command));
        if state.enabled(command) {
            button.add_action(Action::Click);
            button.add_action(Action::Focus);
        } else {
            button.set_disabled();
        }
        nodes.push((id, button));
    }
}
