// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every word a person reads in the window, in one place, so that it can be translated later and
//! so that the application's name is written once.
//!
//! The command-line help and the lines the self-check prints are for the person who runs the
//! program, not for the window, and are in `cli.rs` and `check.rs`.

/// The name of the application, as the window title and nothing else shows it.
pub const APP_NAME: &str = "Preck";

/// The title of the window: the title of the page, then the application's name.
pub fn window_title(page_title: Option<&str>) -> String {
    match page_title {
        Some(title) if !title.is_empty() => format!("{title} - {APP_NAME}"),
        _ => APP_NAME.to_string(),
    }
}

pub const BACK: &str = "Back";
pub const FORWARD: &str = "Forward";
pub const RELOAD: &str = "Reload";
pub const GO: &str = "Go to the typed address";
pub const FOCUS_ADDRESS: &str = "Go to the address";
pub const CANCEL: &str = "Put back the address";
pub const NEXT_CONTROL: &str = "Go to the next control";
pub const PREVIOUS_CONTROL: &str = "Go to the previous control";
pub const SWITCH_PANE: &str = "Switch between the interface and the page";
pub const PRESS_FOCUSED: &str = "Press the button that has the keyboard";

pub const ADDRESS: &str = "Address";
pub const ADDRESS_PLACEHOLDER: &str = "Type an address, then press Enter";
pub const NOT_SECURE: &str = "Not secure";
pub const NO_TITLE: &str = "New tab";
pub const LOADING: &str = "Loading...";
pub const PAGE: &str = "Page";
pub const STATUS: &str = "Status";
pub const TAB: &str = "Tab";
/// The names of the groups the controls are in, for whatever reads the interface to a person.
pub const TABS: &str = "Tabs";
pub const NAVIGATION: &str = "Navigation";

/// The line the self-check shows in the panel over the page, so that the screenshot records
/// that the interface can draw there.
pub const OVERLAY_DEMO: &str = "This panel is drawn by the window, over the page.";

pub const NOTHING_TYPED: &str = "Type an address.";
pub const NOT_AN_ADDRESS: &str = "That is not an address. Type a web address such as example.org, or the path of a file. There is no search yet.";

// The new tab page (section 5.5 of the UX direction).
pub const NEW_TAB_SITES: &str = "Your sites";
pub const NEW_TAB_NO_SITES: &str = "Nothing is here until you pin a site.";

// The welcome page (section 5.13 of the UX direction). It has no donation line and no choice of
// search engine, by the owner's decisions 4 and 2.
pub const WELCOME_TAB: &str = "Welcome";
pub const WELCOME_HEADING: &str = "Welcome";
pub const WELCOME_BLOCKS: &str = "This browser blocks ads and trackers.";
pub const WELCOME_SENDS_NOTHING: &str = "It sends nothing about you to the people who make it.";
pub const WELCOME_HONEST: &str = "It tells sites honestly what it is.";
pub const WELCOME_BROKEN: &str =
    "Some sites will not work yet. The button at the left of the address says how to report one.";
pub const WELCOME_OPTIONAL: &str =
    "Two things you can do now, or never. Neither is chosen for you.";
pub const WELCOME_BOOKMARKS: &str = "Bring in my bookmarks from a file";
pub const WELCOME_DEFAULT_BROWSER: &str = "Make this my default browser";
pub const WELCOME_CONTINUE: &str = "Continue";
pub const WELCOME_KEYS: &str = "Tab moves between the choices and Continue. Space or Enter ticks or clears a choice, or presses Continue.";
pub const BOOKMARKS_NOT_YET: &str = "Bringing in bookmarks from a file is not possible yet.";
pub const DEFAULT_NOT_YET: &str = "Making this the default browser is not possible yet.";

/// Every sentence of the two pages, so that a test can look at all of them at once.
pub const START_PAGE_TEXT: [&str; 15] = [
    NEW_TAB_SITES,
    NEW_TAB_NO_SITES,
    WELCOME_TAB,
    WELCOME_HEADING,
    WELCOME_BLOCKS,
    WELCOME_SENDS_NOTHING,
    WELCOME_HONEST,
    WELCOME_BROKEN,
    WELCOME_OPTIONAL,
    WELCOME_BOOKMARKS,
    WELCOME_DEFAULT_BROWSER,
    WELCOME_CONTINUE,
    WELCOME_KEYS,
    BOOKMARKS_NOT_YET,
    DEFAULT_NOT_YET,
];

/// What a control is, for whatever reads the interface to a person later.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Button,
    TextField,
    Tab,
    Status,
    Group,
}

/// A control, with the name and role that the accessibility tree is built from (`access.rs`). Iced
/// has no place to put them (`docs/shell.md`), so the tree is made beside the window. The name of
/// a tab is the words drawn on it at the time; the name here is what the tab is called as a kind
/// of control.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Control {
    pub name: &'static str,
    pub role: Role,
}

/// Every control of the window.
pub const CONTROLS: [Control; 7] = [
    Control {
        name: BACK,
        role: Role::Button,
    },
    Control {
        name: FORWARD,
        role: Role::Button,
    },
    Control {
        name: RELOAD,
        role: Role::Button,
    },
    Control {
        name: ADDRESS,
        role: Role::TextField,
    },
    Control {
        name: TAB,
        role: Role::Tab,
    },
    Control {
        name: STATUS,
        role: Role::Status,
    },
    Control {
        name: PAGE,
        role: Role::Group,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_is_the_page_then_the_name() {
        assert_eq!(window_title(Some("Page one")), "Page one - Preck");
        assert_eq!(window_title(Some("")), "Preck");
        assert_eq!(window_title(None), "Preck");
    }

    #[test]
    fn the_two_pages_name_no_product_and_never_mention_donations() {
        for text in START_PAGE_TEXT {
            let lower = text.to_lowercase();
            // The codename is written in two pieces so that a search of the sources for it finds
            // only real uses.
            assert!(!lower.contains(concat!("si", "su")), "{text:?}");
            assert!(!lower.contains("preck"), "{text:?}");
            assert!(!lower.contains("donat"), "{text:?}");
            assert!(!lower.contains("search engine"), "{text:?}");
            assert!(!lower.contains("qwant"), "{text:?}");
        }
    }

    #[test]
    fn every_control_has_a_name() {
        for control in CONTROLS {
            assert!(!control.name.is_empty());
        }
    }
}
