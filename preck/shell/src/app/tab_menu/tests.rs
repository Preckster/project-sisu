// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The window's wiring of the row of tabs, its groups and the menu of a tab, on a window that
//! has no engine: rules GR3, GR7, GR8 and GR13 of `docs/design/ux/tab-groups.md`.

use super::*;
use crate::group_row::Entry;
use crate::tab::group::GroupId;

/// A window with three tabs, the first of them shown.
fn window() -> App {
    let system = look::System {
        dark: false,
        contrast: appearance::contrast(),
    };
    let (mut app, _) = App::without_engine(Options::default(), system);
    for _ in 0..2 {
        app.tabs.open(Tab::default());
    }
    let ids: Vec<TabId> = app.tabs.iter().map(|tab| tab.id).collect();
    for id in &ids[1..] {
        app.permissions.open_tab(*id);
    }
    app
}

/// The window with its last two tabs in a group.
fn grouped() -> (App, GroupId) {
    let mut app = window();
    let (group, _) = app.tabs.new_group(1).expect("a second tab");
    app.tabs.add_to_group(2, group);
    (app, group)
}

fn send(app: &mut App, message: Message) {
    let _ = app.update(message);
}

fn key(app: &mut App, ctrl: bool, shift: bool, key: Key) {
    send(
        app,
        Message::Key(Shortcut {
            ctrl,
            alt: false,
            shift,
            key,
        }),
    );
}

/// The pointer is moved to the middle of the face of a label or a tab.
fn point_at(app: &mut App, hit: Hit) {
    let strip = app.strip_now();
    let placed = strip
        .items
        .iter()
        .find(|placed| match placed.entry {
            Entry::Label { group, .. } => hit == Hit::Label(group),
            Entry::Tab { index, .. } => hit == Hit::Tab(index),
        })
        .expect("it is in the row");
    let x = placed.x + placed.width / 2.0 - app.tab_scroll;
    send(app, Message::TabsMoved(Point::new(x, 10.0)));
}

fn folded(app: &App, group: GroupId) -> bool {
    app.tabs.group(group).is_some_and(|group| group.folded)
}

fn order(app: &App) -> Vec<TabId> {
    app.tabs.iter().map(|tab| tab.id).collect()
}

#[test]
fn tb5_a_middle_click_on_a_tab_closes_it() {
    let mut app = window();
    let ids = order(&app);
    point_at(&mut app, Hit::Tab(1));
    send(&mut app, Message::TabsMiddle);
    assert_eq!(order(&app), [ids[0], ids[2]]);
}

#[test]
fn gr8_a_press_on_a_label_folds_it_and_the_next_press_ends_what_was_said() {
    let (mut app, group) = grouped();
    point_at(&mut app, Hit::Label(group));
    send(&mut app, Message::TabsPressed);
    assert!(!folded(&app, group), "it folds when the button is let go");
    send(&mut app, Message::TabsReleased);
    assert!(folded(&app, group));
    assert_eq!(app.tabs_said.as_deref(), Some("Tab group Blue folded."));
    send(&mut app, Message::MousePressed);
    assert_eq!(app.tabs_said, None);
}

#[test]
fn gr8_the_keys_on_a_label_fold_and_open_and_the_keyboard_stays() {
    let (mut app, group) = grouped();
    let _ = app.set_focus(Focus::Group(group));
    for (pressed, is_folded) in [(Key::Enter, true), (Key::Space, false)] {
        key(&mut app, false, false, pressed);
        assert_eq!(folded(&app, group), is_folded);
        assert_eq!(app.focus, Focus::Group(group));
    }
    // Folding the group of the shown tab shows another, and the label keeps the keyboard.
    let _ = app.show_tab(1);
    let _ = app.set_focus(Focus::Group(group));
    key(&mut app, false, false, Key::Enter);
    assert!(folded(&app, group));
    assert_eq!(app.tabs.active_index(), 0);
    assert_eq!(app.focus, Focus::Group(group));
}

#[test]
fn gr7_the_keys_of_moving_move_the_whole_group_from_its_label() {
    let (mut app, group) = grouped();
    let ids = order(&app);
    let _ = app.set_focus(Focus::Group(group));
    key(&mut app, true, true, Key::PageUp);
    assert_eq!(order(&app), [ids[1], ids[2], ids[0]]);
    assert_eq!(app.focus, Focus::Group(group));
    key(&mut app, true, true, Key::PageDown);
    assert_eq!(order(&app), ids);
}

#[test]
fn gr3_the_menu_key_opens_the_menu_and_an_entry_makes_a_group() {
    let mut app = window();
    let _ = app.set_focus(Focus::Tab(1));
    key(&mut app, false, false, Key::Menu);
    assert_eq!(app.focus, Focus::TabMenu(Some(Stop::NewGroup)));
    key(&mut app, false, false, Key::Enter);
    assert!(app.tab_menu_data().is_none());
    assert!(app.tabs.get(1).and_then(|tab| tab.group).is_some());
    assert_eq!(app.tabs_said.as_deref(), Some("Tab group Blue made."));
    // The new group opens its menu; closing that one gives the keyboard back to the tab.
    assert_eq!(
        app.focus,
        Focus::GroupMenu(Some(crate::group_menu::Stop::Name))
    );
    key(&mut app, false, false, Key::Enter);
    assert!(app.group_menu_data().is_none());
    assert_eq!(app.focus, Focus::Tab(1));
}

#[test]
fn gr3_a_right_press_opens_it_and_escape_gives_the_keyboard_back() {
    let mut app = window();
    let _ = app.set_focus(Focus::Address);
    point_at(&mut app, Hit::Tab(2));
    send(&mut app, Message::TabsContext);
    assert_eq!(app.focus, Focus::TabMenu(None));
    assert_eq!(app.tabs.active_index(), 0, "the tab is not shown for this");
    key(&mut app, false, false, Key::Escape);
    assert!(app.tab_menu_data().is_none());
    assert_eq!(app.focus, Focus::Address);
}

#[test]
fn gr3_a_press_with_the_pointer_leaves_the_keyboard_where_it_was() {
    let (mut app, group) = grouped();
    let ids = order(&app);
    let _ = app.set_focus(Focus::Address);
    point_at(&mut app, Hit::Tab(0));
    send(&mut app, Message::TabsContext);
    send(&mut app, Message::TabMenuPressed(Stop::AddTo(group)));
    assert_eq!(order(&app), [ids[1], ids[2], ids[0]]);
    assert_eq!(app.focus, Focus::Address);
}

#[test]
fn gr3_close_tab_closes_the_tab_of_the_menu_and_not_the_shown_one() {
    let mut app = window();
    let ids = order(&app);
    let _ = app.set_focus(Focus::Tab(2));
    key(&mut app, false, true, Key::F10);
    send(&mut app, Message::TabMenuPressed(Stop::Close));
    assert_eq!(order(&app), [ids[0], ids[1]]);
    assert_eq!(app.focus, Focus::Tab(0));
}

#[test]
fn gr3_the_menu_closes_when_the_keyboard_goes_elsewhere() {
    let mut app = window();
    let _ = app.open_tab_menu(1, true);
    let _ = app.set_focus(Focus::Address);
    assert!(app.tab_menu_data().is_none());
}

#[test]
fn gr3_a_question_that_takes_the_keyboard_gets_the_place_from_before_the_menu() {
    let mut app = window();
    let _ = app.set_focus(Focus::Address);
    let _ = app.open_tab_menu(1, true);
    let _ = app.set_focus(Focus::Question(QuestionStop::Sentence));
    assert!(app.tab_menu_data().is_none());
    assert_eq!(app.question_from, Focus::Address);
}

#[test]
fn gr3_a_command_of_another_part_of_the_window_closes_the_menu() {
    let mut app = window();
    let _ = app.set_focus(Focus::Tab(1));
    key(&mut app, false, false, Key::Menu);
    app.menu_gives_way(Command::Reload);
    assert!(app.tab_menu_data().is_none());
    assert_eq!(app.focus, Focus::Tab(1));
}

#[test]
fn gr3_showing_another_tab_closes_the_menu() {
    let mut app = window();
    let _ = app.open_tab_menu(1, false);
    key(&mut app, true, false, Key::Tab);
    assert!(app.tab_menu_data().is_none());
    assert_eq!(app.tabs.active_index(), 1);
}
