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

/// What a control is, for whatever reads the interface to a person later.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Button,
    TextField,
    Tab,
    Status,
    Image,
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
        role: Role::Image,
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
    fn every_control_has_a_name() {
        for control in CONTROLS {
            assert!(!control.name.is_empty());
        }
    }
}
