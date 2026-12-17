// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of notification in the accessibility tree.

use super::*;

/// The window as the Windows run starts it for a notification: a page of a server on the
/// loopback address that was allowed to show notifications (a profile with an "Always allow"
/// for it) and shows one when it loads.
fn notification_state() -> State {
    State {
        title: "Notification page - Preck".to_owned(),
        tabs: vec!["Notification page".to_owned()],
        address: "http://127.0.0.1:8731/notification.html".to_owned(),
        site: crate::site_button::button(Connection::ThisComputer, Some(Blocking::On), 0),
        notification: Some(NotificationCard {
            host: "127.0.0.1:8731".to_owned(),
            title: "Notification shown".to_owned(),
            body: "The page was allowed to show this.".to_owned(),
            waiting: 0,
        }),
        focus: Focus::Page,
        status: None,
        ..state()
    }
}

#[test]
fn a_notification_is_a_dialog_with_its_alert_its_title_its_text_and_a_close_button() {
    // Section 15.1 of docs/design/ux/permission-prompts.md, as UI Automation reports it. What
    // the Windows run compares with the window is preck/shell/uia-expected-notification-tree.txt.
    let update = build(&notification_state(), &Layout::default());
    let text = uia_lines(&update);
    let expected = include_str!("../../../uia-expected-notification-tree.txt")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    assert_eq!(
        text, expected,
        "the tree of the notification differs from preck/shell/uia-expected-notification-tree.txt; \
         this is what the tree says:\n{text}"
    );
    let nodes: HashMap<NodeId, &Node> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let dialog = nodes[&NOTIFICATION];
    assert_eq!(dialog.role(), Role::Dialog);
    assert_eq!(dialog.label(), Some("Notification from 127.0.0.1:8731"));
    assert_eq!(
        dialog.description(),
        Some("Notification shown The page was allowed to show this.")
    );
    // The alert is announced and the keyboard does not move to the card.
    let alert = nodes[&NOTIFICATION_ALERT];
    assert_eq!(alert.role(), Role::Alert);
    assert_eq!(alert.live(), Some(Live::Assertive));
    assert_eq!(
        alert.label(),
        Some("127.0.0.1:8731 shows a notification: Notification shown")
    );
    assert_eq!(update.focus, PAGE);
    // Close is a button that takes the keyboard, and is named by what it closes; the words
    // that are drawn on it are at the start of its name.
    let close = nodes[&NOTIFICATION_CLOSE];
    assert_eq!(close.role(), Role::Button);
    assert!(close.supports_action(Action::Click));
    assert!(close.supports_action(Action::Focus));
    assert!(
        close
            .label()
            .is_some_and(|name| name.starts_with(strings_permission::N_CLOSE)),
        "the name of the button begins with the word on it"
    );
    assert_eq!(focus_of(NOTIFICATION_CLOSE, 1), Some(Focus::Notification));
    assert_eq!(node_of(Focus::Notification), NOTIFICATION_CLOSE);
}

#[test]
fn the_keyboard_on_the_close_button_of_a_notification_is_reported_on_its_node() {
    let state = State {
        focus: Focus::Notification,
        ..notification_state()
    };
    assert_eq!(build(&state, &Layout::default()).focus, NOTIFICATION_CLOSE);
}

#[test]
fn a_notification_with_others_waiting_says_how_many_and_with_no_text_has_no_line_for_it() {
    let state = State {
        notification: Some(NotificationCard {
            host: "example.org".to_owned(),
            title: "Title".to_owned(),
            body: String::new(),
            waiting: 2,
        }),
        ..notification_state()
    };
    let text = uia_lines(&build(&state, &Layout::default()));
    assert!(
        text.contains("Text \"2 more notifications are waiting.\""),
        "{text}"
    );
    assert!(!text.contains("The page was allowed"), "{text}");
    assert_eq!(text.matches("Text \"Title\"").count(), 1, "{text}");
}
