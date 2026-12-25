// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The window's wiring of the menu of a group, on a window that has no engine: rules GR3, GR4
//! and GR10 of `docs/design/ux/tab-groups.md`.

use super::*;
use crate::group_row::Entry;
use crate::tab::group::Colour;
use crate::tab_menu::Stop as TabStop;

/// A window with three tabs, the first of them shown and the last two in a group.
fn grouped() -> (App, GroupId) {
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
    let (group, _) = app.tabs.new_group(1).expect("a second tab");
    app.tabs.add_to_group(2, group);
    (app, group)
}

fn send(app: &mut App, message: Message) {
    let _ = app.update(message);
}

fn key(app: &mut App, shift: bool, key: Key) {
    send(
        app,
        Message::Key(Shortcut {
            ctrl: false,
            alt: false,
            shift,
            key,
        }),
    );
}

fn order(app: &App) -> Vec<TabId> {
    app.tabs.iter().map(|tab| tab.id).collect()
}

const NAME: Focus = Focus::GroupMenu(Some(Stop::Name));

/// The menu opened from the label with the keyboard.
fn opened() -> (App, GroupId) {
    let (mut app, group) = grouped();
    let _ = app.set_focus(Focus::Group(group));
    key(&mut app, false, Key::Menu);
    assert_eq!(app.focus, NAME);
    (app, group)
}

#[test]
fn gr4_shift_f10_on_a_label_opens_it_and_escape_gives_the_keyboard_back() {
    let (mut app, group) = grouped();
    let _ = app.set_focus(Focus::Group(group));
    key(&mut app, true, Key::F10);
    assert_eq!(app.focus, NAME);
    key(&mut app, false, Key::Escape);
    assert!(app.group_menu_data().is_none());
    assert_eq!(app.focus, Focus::Group(group));
}

#[test]
fn gr4_a_right_press_on_a_label_opens_it_with_the_keyboard_on_nothing() {
    let (mut app, group) = grouped();
    let _ = app.set_focus(Focus::Address);
    let strip = app.strip_now();
    let placed = strip
        .items
        .iter()
        .find(|placed| matches!(placed.entry, Entry::Label { .. }))
        .expect("the label");
    let x = placed.x + placed.width / 2.0;
    send(&mut app, Message::TabsMoved(Point::new(x, 10.0)));
    send(&mut app, Message::TabsContext);
    assert_eq!(app.focus, Focus::GroupMenu(None));
    assert_eq!(app.group_menu_data().map(|menu| menu.group), Some(group));
    send(&mut app, Message::CloseTabMenu);
    assert_eq!(app.focus, Focus::Address);
}

#[test]
fn gr4_a_name_and_a_colour_take_effect_at_once_and_the_menu_stays() {
    let (mut app, group) = opened();
    send(&mut app, Message::GroupNamed("Research".to_owned()));
    assert_eq!(app.tabs.group(group).expect("it").name, "Research");
    // Space, Home and End are the field's, and leave the menu as it is.
    for pressed in [Key::Space, Key::Home, Key::End] {
        key(&mut app, false, pressed);
        assert_eq!(app.focus, NAME);
    }
    key(&mut app, false, Key::Down);
    key(&mut app, false, Key::Down);
    key(&mut app, false, Key::Enter);
    assert_eq!(app.tabs.group(group).expect("it").colour, Colour::Green);
    assert_eq!(
        app.focus,
        Focus::GroupMenu(Some(Stop::Colour(Colour::Green)))
    );
    assert!(app.group_menu_data().is_some());
}

#[test]
fn gr4_enter_in_the_name_ends_the_menu() {
    let (mut app, group) = opened();
    key(&mut app, false, Key::Enter);
    assert!(app.group_menu_data().is_none());
    assert_eq!(app.focus, Focus::Group(group));
}

#[test]
fn gr3_a_group_that_the_menu_of_a_tab_makes_opens_its_own_menu() {
    let (mut app, _) = grouped();
    let _ = app.set_focus(Focus::Tab(0));
    key(&mut app, false, Key::Menu);
    send(&mut app, Message::TabMenuPressed(TabStop::NewGroup));
    assert!(app.tab_menu_data().is_none());
    let made = app.tabs.get(0).and_then(|tab| tab.group).expect("a group");
    assert_eq!(app.group_menu_data().map(|menu| menu.group), Some(made));
    assert_eq!(app.focus, NAME);
    assert_eq!(app.tabs_said.as_deref(), Some("Tab group Orange made."));
    key(&mut app, false, Key::Escape);
    assert_eq!(app.focus, Focus::Tab(0));
}

#[test]
fn gr4_ungroup_keeps_the_tabs_and_says_so() {
    let (mut app, group) = opened();
    let ids = order(&app);
    send(&mut app, Message::GroupMenuPressed(Stop::Ungroup));
    assert_eq!(order(&app), ids);
    assert!(app.tabs.group(group).is_none());
    assert!(app.group_menu_data().is_none());
    assert_eq!(app.focus, Focus::Tab(1));
    assert_eq!(app.tabs_said.as_deref(), Some("Tab group Blue ungrouped."));
}

#[test]
fn gr4_close_group_closes_its_tabs_and_no_other() {
    let (mut app, group) = opened();
    let ids = order(&app);
    send(&mut app, Message::GroupMenuPressed(Stop::Close));
    assert_eq!(order(&app), [ids[0]]);
    assert!(app.tabs.group(group).is_none());
    assert_eq!(app.focus, Focus::Tab(0));
    assert_eq!(app.tabs_said.as_deref(), Some("Tab group Blue closed."));
}

#[test]
fn gr4_close_group_with_the_shown_tab_in_it_shows_a_tab_outside_first() {
    let (mut app, group) = grouped();
    let ids = order(&app);
    let _ = app.show_tab(2);
    assert_eq!(app.tabs.closing(group), (Some(0), vec![ids[1], ids[2]]));
    let _ = app.open_group_menu(group, true);
    send(&mut app, Message::GroupMenuPressed(Stop::Close));
    assert_eq!(order(&app), [ids[0]]);
}

#[test]
fn gr10_the_new_tab_of_a_group_goes_to_its_end_and_opens_it() {
    let (mut app, group) = grouped();
    // A tab stands after the group, and the group is folded.
    app.tabs.open(Tab::default());
    assert_eq!(app.tabs.toggle_folded(group), Ok(None));
    let before = app.tabs.len();
    // What opening a tab does without the engine's part of it.
    let place = app.tabs.open(Tab::default());
    let new = app.tabs.get(place).expect("it").id;
    app.permissions.open_tab(new);
    let _ = app.show_tab(place);
    let _ = app.join_new_tab(before, group);
    assert_eq!(app.tabs.place_of(new), Some(3));
    assert_eq!(app.tabs.get(3).and_then(|tab| tab.group), Some(group));
    assert!(!app.tabs.group(group).expect("it").folded);
}

#[test]
fn gr4_a_question_that_takes_the_keyboard_gets_the_place_from_before_the_menu() {
    let (mut app, group) = grouped();
    let _ = app.set_focus(Focus::Address);
    let _ = app.open_group_menu(group, true);
    let _ = app.set_focus(Focus::Question(QuestionStop::Sentence));
    assert!(app.group_menu_data().is_none());
    assert_eq!(app.question_from, Focus::Address);
}

#[test]
fn gr4_showing_another_tab_closes_the_menu() {
    let (mut app, group) = grouped();
    let _ = app.open_group_menu(group, false);
    let _ = app.show_tab(1);
    send(&mut app, Message::InMenu);
    assert!(app.tab_menu.is_none());
}
