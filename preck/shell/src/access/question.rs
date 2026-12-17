// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the questions a site asks and of the notifications.

use super::*;

/// The node of one of the three answers of the question.
pub fn answer_node(answer: Answer) -> NodeId {
    let index = Answer::ALL
        .iter()
        .position(|candidate| *candidate == answer)
        .unwrap_or(0);
    NodeId(QUESTION_ANSWER + index as u64)
}

/// The answer that a node stands for, if it is one of the three.
pub fn answer_of(node: NodeId) -> Option<Answer> {
    let index = usize::try_from(node.0.checked_sub(QUESTION_ANSWER)?).ok()?;
    Answer::ALL.get(index).copied()
}

/// The nodes of the question that a site's request brought up, and of the label that stands beside
/// the site button after a blocked request (section 12 of
/// `docs/design/ux/permission-prompts.md`, rules PS1 to PS3 and PS6).
///
/// The question is a dialog that is not modal, named by its label, described by its sentence and
/// its last line. An alert inside it says the sentence and how to reach it when it opens, and the
/// keyboard does not move (rule PS1). The sentence is a group that can hold the keyboard (rule PK3).
/// Each answer is a button named by the word that is drawn, whose description is what it remembers
/// (rule PS3). The label after a blocked request is a button.
pub(super) fn question_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    if let Some(question) = &state.question {
        let mut dialog = Node::new(Role::Dialog);
        dialog.set_label(question.label);
        dialog.set_description(question.description());
        set_bounds(&mut dialog, layout, Part::Question);
        let mut children = vec![QUESTION_ALERT, QUESTION_SENTENCE];

        let mut alert = Node::new(Role::Alert);
        alert.set_label(question.said_when_opened());
        alert.set_live(Live::Assertive);
        set_bounds(&mut alert, layout, Part::Question);
        nodes.push((QUESTION_ALERT, alert));

        let mut sentence = Node::new(Role::Group);
        sentence.set_label(question.sentence().to_owned());
        sentence.add_action(Action::Focus);
        set_bounds(&mut sentence, layout, Part::QuestionSentence);
        nodes.push((QUESTION_SENTENCE, sentence));

        for (index, line) in question.lines.iter().enumerate().skip(1) {
            let id = NodeId(QUESTION_TEXT + index as u64);
            let mut text = Node::new(Role::Label);
            text.set_value(line.clone());
            set_bounds(&mut text, layout, Part::Question);
            nodes.push((id, text));
            children.push(id);
        }
        for answer in Answer::ALL {
            let id = answer_node(answer);
            let mut button = Node::new(Role::Button);
            button.set_label(answer.words());
            button.set_description(question.tip(answer));
            button.add_action(Action::Click);
            button.add_action(Action::Focus);
            set_bounds(&mut button, layout, Part::QuestionAnswer(answer));
            nodes.push((id, button));
            children.push(id);
        }
        dialog.set_children(children);
        nodes.push((QUESTION, dialog));
    }
    if let Some(label) = &state.blocked {
        let mut button = Node::new(Role::Button);
        button.set_label(label.clone());
        // "No place chosen" opens Settings at the place (rule LQ3 of `docs/design/location.md`);
        // the label after a blocked request opens Site information (rule PS6).
        button.set_description(if label == crate::strings::location::NO_PLACE_LABEL {
            strings_permission::OPENS_SETTINGS_AT_PLACE
        } else {
            strings_permission::OPENS_SITE_INFORMATION
        });
        button.add_action(Action::Click);
        button.add_action(Action::Focus);
        set_bounds(&mut button, layout, Part::Blocked);
        nodes.push((BLOCKED, button));
    }
}

/// The nodes of the card that shows a notification that a page was allowed to show (issue #333,
/// section 15.1 of `docs/design/ux/permission-prompts.md`).
///
/// Like the question, the card is a dialog that is not modal, named by its first line, which is the
/// window's own and names the host. An alert inside it says the host and the title when the card
/// appears, and the keyboard does not move. The title, the text and the count of those waiting are
/// text. "Close" is a button, named by what it closes, and can take the keyboard.
pub(super) fn notification_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let Some(card) = &state.notification else {
        return;
    };
    let mut dialog = Node::new(Role::Dialog);
    dialog.set_label(card.label());
    dialog.set_description(card.description());
    set_bounds(&mut dialog, layout, Part::Notification);
    let mut children = vec![NOTIFICATION_ALERT, NOTIFICATION_TITLE];

    let mut alert = Node::new(Role::Alert);
    alert.set_label(card.said_when_shown());
    alert.set_live(Live::Assertive);
    set_bounds(&mut alert, layout, Part::Notification);
    nodes.push((NOTIFICATION_ALERT, alert));

    let mut title = Node::new(Role::Label);
    title.set_value(card.title.clone());
    set_bounds(&mut title, layout, Part::Notification);
    nodes.push((NOTIFICATION_TITLE, title));

    if !card.body.is_empty() {
        let mut body = Node::new(Role::Label);
        body.set_value(card.body.clone());
        set_bounds(&mut body, layout, Part::Notification);
        nodes.push((NOTIFICATION_BODY, body));
        children.push(NOTIFICATION_BODY);
    }
    if let Some(waiting) = card.waiting_line() {
        let mut line = Node::new(Role::Label);
        line.set_value(waiting);
        set_bounds(&mut line, layout, Part::Notification);
        nodes.push((NOTIFICATION_WAITING, line));
        children.push(NOTIFICATION_WAITING);
    }

    let mut close = Node::new(Role::Button);
    close.set_label(card.close_name());
    close.add_action(Action::Click);
    close.add_action(Action::Focus);
    set_bounds(&mut close, layout, Part::NotificationClose);
    nodes.push((NOTIFICATION_CLOSE, close));
    children.push(NOTIFICATION_CLOSE);

    dialog.set_children(children);
    nodes.push((NOTIFICATION, dialog));
}
