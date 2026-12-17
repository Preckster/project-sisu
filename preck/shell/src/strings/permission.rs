// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words of the question that a site's request brings up, and of the rows of the site
//! button's panel that say what a site was answered (section 13 of
//! `docs/design/ux/permission-prompts.md`, rules PX1 to PX5). Each constant has the name of its
//! row of that table, in capitals. A word in braces, such as `{host}`, is filled in with [`fill`].
//!
//! **Left out on purpose** (rule PX5: a word is shipped only when the browser does what it says):
//! the words of the mark that says the camera, the microphone or the location is in use, of its
//! "Stop" button, of the announcements that a use began, ended or was stopped, and of the name of
//! a tab whose page is using something (`mark_in_use`, `mark_short`, `stop`, `stop_name`,
//! `state_in_use`, `said_start`, `said_end`, `said_stopped`, `tab_mark`), and the short form of
//! the label after a blocked request (`blocked_short`, which is for an address field too narrow
//! for the long one). The engine tells the window nothing about a use, and the window has no
//! row of tabs and no address field that is measured (section 15 of the specification).

pub use super::settings::fill;

pub const Q_LABEL_LOCATION: &str = "Use your location?";
pub const Q_LABEL_CAMERA: &str = "Use your camera?";
pub const Q_LABEL_MICROPHONE: &str = "Use your microphone?";
pub const Q_LABEL_CAMERA_MICROPHONE: &str = "Use your camera and microphone?";
pub const Q_LABEL_NOTIFICATIONS: &str = "Show notifications?";
pub const Q_LABEL_CLIPBOARD: &str = "Read your clipboard?";
pub const Q_SENTENCE_LOCATION: &str = "{host} wants to know your location.";
pub const Q_SENTENCE_CAMERA: &str = "{host} wants to use your camera.";
pub const Q_SENTENCE_MICROPHONE: &str = "{host} wants to use your microphone.";
pub const Q_SENTENCE_CAMERA_MICROPHONE: &str = "{host} wants to use your camera and microphone.";
pub const Q_SENTENCE_NOTIFICATIONS: &str = "{host} wants to show you notifications.";
pub const Q_SENTENCE_CLIPBOARD: &str = "{host} wants to read your clipboard.";
pub const Q_MORE_NOTIFICATIONS: &str = "They can appear while you are looking at another tab.";
pub const Q_MORE_CLIPBOARD: &str = "The clipboard holds what you last copied, in any program.";
/// The second line of the question for the location when a place is chosen (rule LQ1 of
/// `docs/design/location.md`); `{place}` is the place as it is kept.
pub const Q_MORE_LOCATION_PLACE: &str =
    "It will be told the place you chose: {place}. You can change the place in Settings.";
/// The same when no place is chosen (rule LQ2).
pub const Q_MORE_LOCATION_NONE: &str = "You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings.";
pub const Q_TAKEN_BACK: &str =
    "You allowed this before. It was taken back after {weeks} weeks without use.";
pub const Q_PRIVATE: &str =
    "In a private window, your answer is forgotten when the last private window is closed.";
pub const Q_CHANGE: &str = "You can change your answer later, in Site information.";
pub const ANSWER_BLOCK: &str = "Block";
pub const ANSWER_ONCE: &str = "Allow this time";
pub const ANSWER_ALWAYS: &str = "Always allow";
pub const TIP_BLOCK: &str = "Refuses this now and on later visits, until you change it.";
pub const TIP_ONCE: &str = "Allows this in this tab, until you close the tab or leave {host}.";
pub const TIP_ALWAYS: &str =
    "Allows this now and on later visits. It is taken back if it is not used for {weeks} weeks.";
pub const BLOCKED_LABEL: &str = "{what} blocked";
/// The description of the label that stands beside the site button after a blocked request (rule
/// PS6, table of section 12).
pub const OPENS_SITE_INFORMATION: &str = "Opens Site information.";
/// The description of the label "No place chosen", which stands in the same place (rule LQ3 of
/// `docs/design/location.md`).
pub const OPENS_SETTINGS_AT_PLACE: &str = "Opens Settings at the place.";
/// Said of a row that is in use now, and the button of that row. Only the tests of the rules reach
/// them: no use is reported to the window yet, so no row says it (rule PX5).
pub const STATE_IN_USE: &str = "in use now";
pub const STOP: &str = "Stop";
pub const ROW_LOCATION: &str = "Use your location";
pub const ROW_CAMERA: &str = "Use your camera";
pub const ROW_MICROPHONE: &str = "Use your microphone";
pub const ROW_NOTIFICATIONS: &str = "Show notifications";
pub const ROW_CLIPBOARD: &str = "Read your clipboard";
pub const STATE_ALWAYS: &str = "always allowed";
pub const STATE_ONCE: &str = "allowed this time, in this tab";
pub const STATE_BLOCK: &str = "blocked";
pub const STATE_ASKED: &str = "asked, not answered";
pub const STATE_TAKEN_BACK: &str = "taken back after {weeks} weeks without use";
pub const BTN_REMOVE: &str = "Remove";
pub const BTN_SHOW: &str = "Show the question";
pub const SAID_QUESTION: &str = "{sentence} Press F6 to answer.";
pub const SAID_BLOCK: &str = "Blocked for {host}: {row}.";
pub const SAID_ONCE: &str = "Allowed this time for {host}: {row}.";
pub const SAID_ALWAYS: &str = "Always allowed for {host}: {row}.";
pub const SAID_NOT_NOW: &str = "Question closed for {host}. Nothing was remembered.";
pub const SAID_GONE: &str = "Question closed. The page changed.";
/// The name of a tab whose page is using something (rule PI3): the tab's name, then what is in use,
/// as "Blue room, camera and microphone in use" (rule TB10 of `docs/design/ux/tabs.md`).
pub const TAB_IN_USE: &str = "{title}, {what} in use";
pub const IN_USE_AND: &str = " and ";
pub const IN_USE_COMMA: &str = ", ";

/// The name of a tab whose page is using the things in `kinds`: "Blue room, camera and microphone
/// in use". `kinds` are the words of the things, in lower case (`Kind::what`).
pub fn tab_in_use(title: &str, kinds: &[&str]) -> String {
    let what = match kinds {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [init @ .., last] => format!("{}{IN_USE_AND}{last}", init.join(IN_USE_COMMA)),
    };
    fill(TAB_IN_USE, &[("title", title), ("what", &what)])
}

/// The words of the card that shows a notification that a page was allowed to show (issue #333,
/// section 15.1 of the specification). The first line is the window's own and names the host; the
/// title and the text under it are the page's.
pub const N_FROM: &str = "Notification from {host}";
pub const N_SAID: &str = "{host} shows a notification: {title}";
pub const N_CLOSE: &str = "Close";
pub const N_CLOSE_NAME: &str = "Close the notification from {host}";
pub const N_WAITING_ONE: &str = "1 more notification is waiting.";
pub const N_WAITING_MANY: &str = "{count} more notifications are waiting.";

/// What the panel's row for a kind is named when its button is, for an assistive tool: the word
/// that is drawn, then what it is for (the form of `stop_name` of the table).
pub const NAME_OF_BUTTON: &str = "{button}: {row}";

/// The name of the panel's button that opens the question, for what a page asked.
pub fn button_name(button: &str, row: &str) -> String {
    fill(NAME_OF_BUTTON, &[("button", button), ("row", row)])
}

/// The names of the strings, with their words, in the order of the table of section 13. A test
/// reads them: none names a product or mentions a donation, none calls a site safe or trusted
/// (rules PX3 and PX4), and the three answers are those of the UX direction.
pub const ALL: &[(&str, &str)] = &[
    ("q_label_location", Q_LABEL_LOCATION),
    ("q_label_camera", Q_LABEL_CAMERA),
    ("q_label_microphone", Q_LABEL_MICROPHONE),
    ("q_label_camera_microphone", Q_LABEL_CAMERA_MICROPHONE),
    ("q_label_notifications", Q_LABEL_NOTIFICATIONS),
    ("q_label_clipboard", Q_LABEL_CLIPBOARD),
    ("q_sentence_location", Q_SENTENCE_LOCATION),
    ("q_sentence_camera", Q_SENTENCE_CAMERA),
    ("q_sentence_microphone", Q_SENTENCE_MICROPHONE),
    ("q_sentence_camera_microphone", Q_SENTENCE_CAMERA_MICROPHONE),
    ("q_sentence_notifications", Q_SENTENCE_NOTIFICATIONS),
    ("q_sentence_clipboard", Q_SENTENCE_CLIPBOARD),
    ("q_more_location_place", Q_MORE_LOCATION_PLACE),
    ("q_more_location_none", Q_MORE_LOCATION_NONE),
    ("q_more_notifications", Q_MORE_NOTIFICATIONS),
    ("q_more_clipboard", Q_MORE_CLIPBOARD),
    ("q_taken_back", Q_TAKEN_BACK),
    ("q_private", Q_PRIVATE),
    ("q_change", Q_CHANGE),
    ("answer_block", ANSWER_BLOCK),
    ("answer_once", ANSWER_ONCE),
    ("answer_always", ANSWER_ALWAYS),
    ("tip_block", TIP_BLOCK),
    ("tip_once", TIP_ONCE),
    ("tip_always", TIP_ALWAYS),
    ("blocked_label", BLOCKED_LABEL),
    ("row_location", ROW_LOCATION),
    ("row_camera", ROW_CAMERA),
    ("row_microphone", ROW_MICROPHONE),
    ("row_notifications", ROW_NOTIFICATIONS),
    ("row_clipboard", ROW_CLIPBOARD),
    ("state_always", STATE_ALWAYS),
    ("state_once", STATE_ONCE),
    ("state_block", STATE_BLOCK),
    ("state_asked", STATE_ASKED),
    ("state_taken_back", STATE_TAKEN_BACK),
    ("btn_remove", BTN_REMOVE),
    ("btn_show", BTN_SHOW),
    ("said_question", SAID_QUESTION),
    ("said_block", SAID_BLOCK),
    ("said_once", SAID_ONCE),
    ("said_always", SAID_ALWAYS),
    ("said_not_now", SAID_NOT_NOW),
    ("said_gone", SAID_GONE),
    ("tab_in_use", TAB_IN_USE),
    ("n_from", N_FROM),
    ("n_said", N_SAID),
    ("n_close", N_CLOSE),
    ("n_close_name", N_CLOSE_NAME),
    ("n_waiting_one", N_WAITING_ONE),
    ("n_waiting_many", N_WAITING_MANY),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_string_names_a_product_or_mentions_a_donation_or_calls_a_site_safe() {
        for (name, text) in ALL {
            let lower = text.to_lowercase();
            // The codename is written in two pieces so that a search of the sources for it
            // finds only real uses.
            assert!(!lower.contains(concat!("si", "su")), "{name}");
            assert!(!lower.contains("preck"), "{name}");
            assert!(!lower.contains("donat"), "{name}");
            for word in ["safe", "trusted", "recommended"] {
                assert!(
                    !lower.split(|c: char| !c.is_alphabetic()).any(|w| w == word),
                    "{name} says {word}"
                );
            }
        }
    }

    #[test]
    fn the_strings_that_the_ux_direction_and_the_site_button_fix_are_those_words() {
        assert_eq!(
            [ANSWER_BLOCK, ANSWER_ONCE, ANSWER_ALWAYS].join(", "),
            "Block, Allow this time, Always allow"
        );
        assert_eq!(Q_LABEL_LOCATION, "Use your location?");
        assert_eq!(Q_SENTENCE_LOCATION, "{host} wants to know your location.");
        assert_eq!(ROW_LOCATION, "Use your location");
        assert_eq!(BTN_REMOVE, "Remove");
    }

    #[test]
    fn the_name_of_a_tab_in_use_ends_with_what_is_in_use() {
        assert_eq!(
            tab_in_use("Blue room", &["camera", "microphone"]),
            "Blue room, camera and microphone in use"
        );
        assert_eq!(tab_in_use("Map", &["location"]), "Map, location in use");
        assert_eq!(
            tab_in_use("Call", &["location", "camera", "microphone"]),
            "Call, location, camera and microphone in use"
        );
    }

    #[test]
    fn every_label_is_a_question_and_every_first_line_is_short() {
        for (name, text) in ALL {
            if name.starts_with("q_label_") {
                assert!(text.ends_with('?'), "{name}");
            }
            if name.starts_with("q_sentence_") {
                let words = text.split(' ').count();
                assert!(words <= 12, "{name} has {words} words");
            }
        }
    }

    #[test]
    fn a_name_is_not_used_twice() {
        let mut names: Vec<&str> = ALL.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }
}
