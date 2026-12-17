// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of question in the accessibility tree.

use super::*;

/// The window as the Windows run starts it for the question: a page of a server on the
/// loopback address, with a note in the profile that an allowance for the location was taken
/// back, and the question opened from the panel's row (`Show the question`).
fn question_state() -> State {
    State {
        title: "Question page - Preck".to_owned(),
        tabs: vec!["Question page".to_owned()],
        address: "http://127.0.0.1:8731/question.html".to_owned(),
        site: crate::site_button::button(Connection::ThisComputer, Some(Blocking::On), 0),
        question: Some(Question::new(
            &[crate::permission::Kind::Notifications],
            "127.0.0.1:8731",
            false,
            Some(8),
        )),
        focus: Focus::Question(QuestionStop::Sentence),
        status: None,
        ..state()
    }
}

#[test]
fn the_question_for_the_location_has_the_second_line_that_names_the_place_or_says_none() {
    // The tree that the Windows run compares with the window for the question for the
    // location, with no place chosen (rule LQ2): the second line is a text of the dialog,
    // between the sentence and the line of an allowance that was taken back.
    let state = State {
        address: "http://127.0.0.1:8731/question.html".to_owned(),
        question: Some(Question::new(
            &[crate::permission::Kind::Location],
            "127.0.0.1:8731",
            false,
            Some(8),
        )),
        ..question_state()
    };
    let text = uia_lines(&build(&state, &Layout::default()));
    let expected = include_str!("../../../uia-expected-location-question-tree.txt")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    assert_eq!(
        text, expected,
        "the tree of the question for the location differs from \
         preck/shell/uia-expected-location-question-tree.txt; this is what the tree \
         says:\n{text}"
    );

    // With a place (rule LQ1) the line names it, and it is the second line of the dialog.
    let state = State {
        question: Some(Question::for_place(
            &[crate::permission::Kind::Location],
            "127.0.0.1:8731",
            false,
            None,
            Some("Tampere, Finland"),
        )),
        ..state
    };
    let text = uia_lines(&build(&state, &Layout::default()));
    assert!(
        text.contains(
            "    Text \"It will be told the place you chose: Tampere, Finland. You can \
             change the place in Settings.\"\n"
        ),
        "{text}"
    );
    assert!(!text.contains("You have not chosen a place yet."), "{text}");
}

#[test]
fn the_label_for_a_missing_place_stands_in_the_tree_as_the_windows_run_reads_it() {
    // Rule LQ3: a page that is allowed to know the location was told that no position is
    // available because no place is chosen. What the Windows run compares with the window
    // is preck/shell/uia-expected-no-place-tree.txt.
    let state = State {
        title: "Location page - Preck".to_owned(),
        tabs: vec!["Location page".to_owned()],
        address: "http://127.0.0.1:8731/location.html".to_owned(),
        site: crate::site_button::button(Connection::ThisComputer, Some(Blocking::On), 0),
        blocked: Some("No place chosen".to_owned()),
        status: None,
        ..state()
    };
    let text = uia_lines(&build(&state, &Layout::default()));
    let expected = include_str!("../../../uia-expected-no-place-tree.txt")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    assert_eq!(
        text, expected,
        "the tree of the label for a missing place differs from \
         preck/shell/uia-expected-no-place-tree.txt; this is what the tree says:\n{text}"
    );
}

#[test]
fn the_question_is_a_dialog_with_its_alert_its_sentence_and_three_answers() {
    // Section 12 of docs/design/ux/permission-prompts.md, as UI Automation reports it. What
    // the Windows run compares with the window is preck/shell/uia-expected-question-tree.txt.
    let update = build(&question_state(), &Layout::default());
    let text = uia_lines(&update);
    let expected = include_str!("../../../uia-expected-question-tree.txt")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    assert_eq!(
        text, expected,
        "the tree of the question differs from preck/shell/uia-expected-question-tree.txt; \
         this is what the tree says:\n{text}"
    );
    let nodes: HashMap<NodeId, &Node> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    // Rule PS2: the question is a dialog, named by its label, described by the sentence and
    // the last line.
    let dialog = nodes[&QUESTION];
    assert_eq!(dialog.role(), Role::Dialog);
    assert_eq!(dialog.label(), Some("Show notifications?"));
    assert_eq!(
        dialog.description(),
        Some(
            "127.0.0.1:8731 wants to show you notifications. You can change your answer later, \
             in Site information."
        )
    );
    // Rule PS1: the alert says the sentence and how to reach the question, and is announced.
    let alert = nodes[&QUESTION_ALERT];
    assert_eq!(alert.role(), Role::Alert);
    assert_eq!(alert.live(), Some(Live::Assertive));
    assert_eq!(
        alert.label(),
        Some("127.0.0.1:8731 wants to show you notifications. Press F6 to answer.")
    );
    // Rule PS3: each answer is named by the word drawn and described by what it remembers.
    for (answer, tip) in [
        (
            Answer::Block,
            "Refuses this now and on later visits, until you change it.",
        ),
        (
            Answer::Once,
            "Allows this in this tab, until you close the tab or leave 127.0.0.1:8731.",
        ),
        (
            Answer::Always,
            "Allows this now and on later visits. It is taken back if it is not used for 8 weeks.",
        ),
    ] {
        let button = nodes[&answer_node(answer)];
        assert_eq!(button.role(), Role::Button);
        assert_eq!(button.label(), Some(answer.words()));
        assert_eq!(button.description(), Some(tip));
    }
    // The keyboard is on the sentence, which is not a control (rule PK3), and the three
    // answers are not marked as the one that answers (rule PQ11).
    assert_eq!(update.focus, QUESTION_SENTENCE);
    assert!(!nodes[&QUESTION_SENTENCE].supports_action(Action::Click));
    for answer in Answer::ALL {
        assert!(nodes[&answer_node(answer)].supports_action(Action::Click));
        assert!(!nodes[&answer_node(answer)].is_selected().unwrap_or(false));
    }
}

/// Rule LQ3: the label for a place that is missing stands where the other label stands, and
/// says that it opens Settings at the place.
#[test]
fn the_label_for_a_missing_place_is_a_button_that_opens_settings_at_the_place() {
    let state = State {
        blocked: Some("No place chosen".to_owned()),
        ..state()
    };
    let update = build(&state, &Layout::default());
    let text = uia_lines(&update);
    let names: Vec<&str> = text.lines().map(str::trim).collect();
    let site = names
        .iter()
        .position(|line| *line == "Button \"Site information\"")
        .expect("the site button");
    assert_eq!(names[site + 1], "Button \"No place chosen\"");
    assert!(names[site + 2].starts_with("Edit \"Address\""));
    let nodes: HashMap<NodeId, &Node> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    assert_eq!(
        nodes[&BLOCKED].description(),
        Some("Opens Settings at the place.")
    );
}
