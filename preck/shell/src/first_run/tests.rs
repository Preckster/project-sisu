// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The runs of section 10.3 and the order of section 10.2 of `docs/design/first-run.md`, what is
//! written, and what a screen reader is given.

use Key::{Enter, Escape, Next, ShiftTab, Space, Tab};

use super::*;

/// Feeds the keys to a screen just opened, until it ends.
fn run(keys: &[Key]) -> (Screen, Outcome) {
    let mut screen = Screen::default();
    for (at, key) in keys.iter().enumerate() {
        let outcome = screen.key(*key);
        if outcome != Outcome::Stay {
            assert_eq!(at, keys.len() - 1, "it ended early");
            return (screen, outcome);
        }
    }
    (screen, Outcome::Stay)
}

#[test]
fn neither_enter_nor_escape_does_anything_as_the_screen_opens() {
    for key in [Enter, Space, Escape] {
        assert_eq!(run(&[key]), (Screen::default(), Outcome::Stay), "{key:?}");
    }
}

#[test]
fn the_runs_from_the_keyboard_end_as_the_table_says() {
    let accept = [Tab, Tab, Tab, Tab, Enter];
    let with = |more: &[Key]| [&accept[..], more].concat();
    // Rows 3, 5 and 6: quit.
    assert_eq!(run(&[Tab, Tab, Tab, Enter]).1, Outcome::Quit);
    assert_eq!(
        run(&[Tab, Tab, Enter, Tab, Escape, Tab, Enter]).1,
        Outcome::Quit
    );
    assert_eq!(run(&with(&[Tab, Tab, Tab, Enter])).1, Outcome::Quit);
    // Row 8: nothing chosen.
    let (screen, outcome) = run(&with(&[ShiftTab, Enter]));
    assert_eq!(outcome, Outcome::Stay);
    assert_eq!(screen.line.as_deref(), Some(words::NO_CHOICE));
    assert_eq!(screen.focus, Stop::Modes);
    // Rows 9, 10 and 11.
    assert_eq!(
        run(&with(&[Tab, Space, Tab, Tab, Tab, Tab, Enter])).1,
        Outcome::Finish(Mode::UserFriendly)
    );
    assert_eq!(
        run(&with(&[Tab, Next, ShiftTab, Enter])).1,
        Outcome::Finish(Mode::PrivacyFirst)
    );
    let again = with(&[Tab, Next, Tab, Tab, Tab, Enter]);
    assert_eq!(run(&again).0.view, View::Terms1);
    assert_eq!(
        run(&[&again[..], &accept, &[ShiftTab, Enter]].concat()).1,
        Outcome::Finish(Mode::PrivacyFirst),
        "Back keeps the choice"
    );
}

#[test]
fn a_view_opened_from_a_step_gives_the_keyboard_back_where_it_was() {
    let mut screen = Screen::default();
    for (stop, view) in [
        (Stop::ShowPrivacy, View::FullPrivacy),
        (Stop::ShowTerms, View::FullTerms),
    ] {
        screen.press(stop);
        assert_eq!((screen.view, screen.focus), (view, Stop::Heading));
        screen.key(Escape);
        assert_eq!((screen.view, screen.focus), (View::Terms1, stop));
    }
    screen.press(Stop::Accept);
    screen.press(Stop::Compare);
    screen.press(Stop::Back);
    assert_eq!(
        (screen.view, screen.focus),
        (View::Protection, Stop::Compare)
    );
}

#[test]
fn up_and_down_scroll_a_text_and_the_comparison_and_move_between_the_modes_on_a_step() {
    let mut screen = Screen::default();
    for view in [View::FullPrivacy, View::FullTerms, View::Comparison] {
        screen.view = view;
        assert_eq!(screen.arrow(true), Arrow::Scroll(1), "{view:?}");
        assert_eq!(screen.arrow(false), Arrow::Scroll(-1), "{view:?}");
    }
    for view in [View::Terms1, View::Protection] {
        screen.view = view;
        assert_eq!(screen.arrow(true), Arrow::Key(Next), "{view:?}");
        assert_eq!(screen.arrow(false), Arrow::Key(Key::Previous), "{view:?}");
    }
}

#[test]
fn a_control_of_another_view_cannot_be_pressed() {
    let mut screen = Screen::default();
    assert_eq!(screen.press(Stop::Start), Outcome::Stay);
    screen.press_mode(Mode::PrivacyFirst);
    assert_eq!(screen, Screen::default());
}

#[test]
fn a_finished_screen_writes_the_mode_and_the_record_and_nothing_before() {
    let directory = tempfile::tempdir().expect("a folder");
    let folder = directory.path().join("profile");
    assert!(!is_finished(&folder));
    assert!(!folder.exists(), "looking writes nothing");
    let context = settings_window::context();
    for mode in Mode::ALL {
        finish(&folder, mode, &context, "2026-12-10").expect("written");
        assert!(is_finished(&folder));
        assert_eq!(Store::new(&folder).open(&context).profile.mode, mode);
        let record = std::fs::read_to_string(folder.join(RECORD_FILE)).expect("there");
        let record: Value = serde_json::from_str(&record).expect("JSON");
        assert_eq!(record["mode"], mode.id());
        assert_eq!(record["entries"][0]["terms"], legal::TERMS_ID);
        assert_eq!(record["entries"][0]["privacy"], legal::PRIVACY_ID);
        assert_eq!(record["entries"][0]["date"], "2026-12-10");
    }
}

#[test]
fn a_record_without_an_entry_and_a_broken_one_are_none() {
    let directory = tempfile::tempdir().expect("a folder");
    for text in ["", "{", "{\"entries\": []}", "[1]"] {
        std::fs::write(directory.path().join(RECORD_FILE), text).expect("written");
        assert!(!is_finished(directory.path()), "{text:?}");
    }
    // The record that the checks of the window put into their profiles.
    std::fs::write(
        directory.path().join(RECORD_FILE),
        include_str!("../../tests/data/first-run.json"),
    )
    .expect("written");
    assert!(is_finished(directory.path()));
}

#[test]
fn the_exit_code_says_the_mode_and_only_a_finished_screen_has_one() {
    for mode in Mode::ALL {
        assert_eq!(mode_of_exit(i32::from(exit_code(mode))), Some(mode));
    }
    for code in [0, 1, 2, 101] {
        assert_eq!(mode_of_exit(code), None);
    }
}

#[test]
fn a_sentence_on_pages_without_encryption_is_said_only_where_it_is_true() {
    assert!(!https_only_is_built(), "say the sentences once it is built");
    for mode in Mode::ALL {
        assert!(!description(mode, false).contains("encryption"));
        assert!(description(mode, true).contains("encryption"));
    }
    assert_eq!(comparison(false).len() + 1, comparison(true).len());
}

fn named(update: &TreeUpdate, role: Role) -> Vec<(String, Option<Toggled>)> {
    update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == role)
        .map(|(_, node)| (node.label().unwrap_or_default().to_owned(), node.toggled()))
        .collect()
}

#[test]
fn a_screen_reader_is_given_each_control_by_name_and_where_the_keyboard_is() {
    let mut screen = Screen::default();
    let update = tree(&screen, false);
    let names: Vec<String> = named(&update, Role::Button)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        names,
        [
            words::SHOW_PRIVACY_NAME,
            words::SHOW_TERMS_NAME,
            words::QUIT,
            words::ACCEPT
        ]
    );
    assert_eq!(update.focus, HEADING);
    screen.press(Stop::Accept);
    let update = tree(&screen, false);
    assert_eq!(
        named(&update, Role::RadioButton),
        [
            ("User-friendly".to_owned(), Some(Toggled::False)),
            ("Privacy first".to_owned(), Some(Toggled::False))
        ],
        "neither is chosen in advance"
    );
    assert!(named(&update, Role::Alert).is_empty());
    screen.press(Stop::Start);
    let update = tree(&screen, false);
    assert_eq!(named(&update, Role::Alert).len(), 1);
    assert_eq!(update.focus, MODE[0]);
    assert_eq!(target_of(&screen, MODE[1]), Some(Err(Mode::PrivacyFirst)));
    screen.press_mode(Mode::PrivacyFirst);
    assert_eq!(tree(&screen, false).focus, MODE[1]);
    // Every node that is named as a child is there, and each id once.
    for view in [
        View::Terms1,
        View::FullPrivacy,
        View::FullTerms,
        View::Protection,
        View::Comparison,
    ] {
        screen.view = view;
        screen.focus = Stop::Heading;
        let update = tree(&screen, true);
        let ids: Vec<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();
        let mut once = ids.clone();
        once.sort_by_key(|id| id.0);
        once.dedup();
        assert_eq!(once.len(), ids.len(), "{view:?}");
        for (_, node) in &update.nodes {
            assert!(node.children().iter().all(|child| ids.contains(child)));
        }
    }
}
