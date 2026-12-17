// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the report page.

use super::*;

/// The number of the choice of the report page that a node stands for, if it is one.
pub fn report_radio_of(node: NodeId) -> Option<usize> {
    let index = node.0.checked_sub(REPORT_RADIO)?;
    (index < REPORT_TEXT - REPORT_RADIO)
        .then(|| usize::try_from(index).ok())
        .flatten()
}

/// The nodes of the report page (rules NA1 to NA4 and NA5 of `docs/design/ux/broken-site.md`, and
/// the table of its section 13): a document named by its heading, whose description is its
/// sentences; the group of choices "What goes wrong?", each choice a radio button; the field
/// "Describe it, if you like"; the group of ticks "Add to the report", each a check box; the
/// report's text, a read-only field whose value is the report; the buttons; and the status
/// "Copied. Nothing was sent." once "Copy the report" was pressed. The stops are the nodes of
/// [`ours_button_node`], by their number.
pub(super) fn report_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let Some(screen) = &state.report else {
        return;
    };
    let mut document = Node::new(Role::Document);
    document.set_label(screen.heading);
    document.set_description(screen.description_of_page());
    set_bounds(&mut document, layout, Part::Ours);
    let mut children = Vec::new();
    for (at, sentence) in screen.sentences.iter().enumerate() {
        let id = NodeId(REPORT_TEXT + at as u64);
        let mut node = Node::new(Role::Label);
        node.set_value(sentence.clone());
        set_bounds(&mut node, layout, Part::Ours);
        nodes.push((id, node));
        children.push(id);
    }
    let mut ticks = Vec::new();
    for (index, stop) in screen.stops.iter().enumerate() {
        let id = ours_button_node(index);
        let part = Part::OursButton(index);
        match *stop {
            ReportStop::Problems => {
                let mut group = Node::new(Role::RadioGroup);
                group.set_label(strings_broken::REP_PROBLEM);
                group.add_action(Action::Focus);
                set_bounds(&mut group, layout, part);
                let mut choices = Vec::new();
                for (at, (problem, chosen)) in screen.problems.iter().enumerate() {
                    let choice = NodeId(REPORT_RADIO + at as u64);
                    let mut radio = Node::new(Role::RadioButton);
                    radio.set_label(problem.words());
                    radio.set_toggled(Toggled::from(*chosen));
                    radio.add_action(Action::Click);
                    radio.add_action(Action::Focus);
                    set_bounds(&mut radio, layout, part);
                    nodes.push((choice, radio));
                    choices.push(choice);
                }
                group.set_children(choices);
                nodes.push((id, group));
                children.push(id);
            },
            ReportStop::Describe => {
                let mut field = Node::new(Role::TextInput);
                field.set_label(strings_broken::REP_DESCRIBE);
                field.set_description(strings_broken::REP_DESCRIBE_NOTE);
                field.set_value(screen.description.clone());
                field.add_action(Action::Focus);
                field.add_action(Action::SetValue);
                set_bounds(&mut field, layout, part);
                nodes.push((id, field));
                children.push(id);
            },
            ReportStop::Tick(tick) => {
                let chosen = screen
                    .ticks
                    .iter()
                    .any(|(set, ticked)| *set == tick && *ticked);
                let mut node = Node::new(Role::CheckBox);
                node.set_label(tick.words());
                node.set_toggled(Toggled::from(chosen));
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
                set_bounds(&mut node, layout, part);
                nodes.push((id, node));
                ticks.push(id);
            },
            ReportStop::Text => {
                // The group of ticks comes before the report's text in the tree, as on the page.
                if !ticks.is_empty() {
                    let mut group = Node::new(Role::Group);
                    group.set_label(strings_broken::REP_ADD);
                    group.set_children(std::mem::take(&mut ticks));
                    set_bounds(&mut group, layout, Part::Ours);
                    nodes.push((REPORT_ADD, group));
                    children.push(REPORT_ADD);
                }
                // A read-only field: its value is the report, and a change of it is not
                // announced (NA4).
                let mut field = Node::new(Role::MultilineTextInput);
                field.set_label(strings_broken::REP_TEXT);
                field.set_description(strings_broken::REP_TEXT_NOTE);
                field.set_read_only();
                field.set_value(screen.text.clone());
                field.add_action(Action::Focus);
                set_bounds(&mut field, layout, part);
                nodes.push((id, field));
                children.push(id);
            },
            ReportStop::Copy | ReportStop::Form | ReportStop::List | ReportStop::Private => {
                let mut button = Node::new(Role::Button);
                button.set_label(ReportScreen::button_words(*stop).unwrap_or_default());
                if let Some(note) = screen.note_of(*stop) {
                    button.set_description(note);
                }
                button.add_action(Action::Click);
                button.add_action(Action::Focus);
                set_bounds(&mut button, layout, part);
                nodes.push((id, button));
                children.push(id);
                if *stop == ReportStop::Copy && screen.copied {
                    // A status that is spoken, once (NA3).
                    let mut status = Node::new(Role::Status);
                    status.set_live(Live::Polite);
                    status.set_children(vec![REPORT_COPIED_TEXT]);
                    set_bounds(&mut status, layout, Part::Ours);
                    let mut text = Node::new(Role::Label);
                    text.set_value(strings_broken::REP_COPIED);
                    set_bounds(&mut text, layout, Part::Ours);
                    nodes.push((REPORT_COPIED, status));
                    nodes.push((REPORT_COPIED_TEXT, text));
                    children.push(REPORT_COPIED);
                }
            },
        }
    }
    document.set_children(children);
    nodes.push((REPORT, document));
}
