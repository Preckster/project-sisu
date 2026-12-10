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

pub const ADDRESS: &str = "Address";
pub const ADDRESS_PLACEHOLDER: &str = "Type an address, then press Enter";
pub const NOT_ENCRYPTED: &str = "Not encrypted";
pub const NO_TITLE: &str = "New tab";
pub const LOADING: &str = "Loading...";
pub const PAGE: &str = "Page";
pub const STATUS: &str = "Status";
pub const TAB: &str = "Tab";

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

/// A control, with the name and role that an accessibility tree will be built from. Iced has no
/// place to put them yet (`docs/shell.md`), so for now they are the tooltips and this table.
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

    #[test]
    fn the_codename_is_nowhere_in_the_words() {
        let words = [
            APP_NAME,
            BACK,
            FORWARD,
            RELOAD,
            GO,
            FOCUS_ADDRESS,
            CANCEL,
            ADDRESS,
            ADDRESS_PLACEHOLDER,
            NOT_ENCRYPTED,
            NO_TITLE,
            LOADING,
            PAGE,
            STATUS,
            TAB,
            OVERLAY_DEMO,
            NOTHING_TYPED,
            NOT_AN_ADDRESS,
        ];
        for word in words {
            assert!(!word.to_lowercase().contains("sisu"), "{word}");
        }
    }
}
