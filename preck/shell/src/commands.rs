// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The commands of the window, in one list, each with its label and its keys.
//!
//! A button, a key and the self-check all send the same [`Command`], so there is one place that
//! says what "go back" does and which keys do it. The keys are the ones Firefox and Chrome
//! publish for the same actions. This file has no window in it, so its tests need neither Iced
//! nor the engine.

use crate::strings;

/// Something a person can ask the window to do.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Command {
    Back,
    Forward,
    Reload,
    /// Load what is in the address field.
    GoToAddress,
    /// Put the cursor in the address field, with all of it selected.
    FocusAddress,
    /// Put back the address of the page, if the field has been edited.
    ///
    /// Browsers also stop loading on this key. Servo's embedding API has no call to stop a load,
    /// so that half is not there (`docs/shell.md`).
    Cancel,
}

/// A key that is not a letter or a digit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    /// A letter, in lower case.
    Char(char),
    Left,
    Right,
    Enter,
    Escape,
    F5,
    F6,
}

/// A key with the modifiers that must be held down with it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub key: Key,
}

const fn plain(key: Key) -> Shortcut {
    Shortcut {
        ctrl: false,
        alt: false,
        key,
    }
}

const fn ctrl(key: Key) -> Shortcut {
    Shortcut {
        ctrl: true,
        alt: false,
        key,
    }
}

const fn alt(key: Key) -> Shortcut {
    Shortcut {
        ctrl: false,
        alt: true,
        key,
    }
}

const BACK_KEYS: [Shortcut; 1] = [alt(Key::Left)];
const FORWARD_KEYS: [Shortcut; 1] = [alt(Key::Right)];
const RELOAD_KEYS: [Shortcut; 2] = [plain(Key::F5), ctrl(Key::Char('r'))];
const GO_KEYS: [Shortcut; 1] = [plain(Key::Enter)];
const FOCUS_KEYS: [Shortcut; 3] = [ctrl(Key::Char('l')), alt(Key::Char('d')), plain(Key::F6)];
const CANCEL_KEYS: [Shortcut; 1] = [plain(Key::Escape)];

impl Command {
    /// Every command, in the order the document lists them.
    pub const ALL: [Command; 6] = [
        Command::Back,
        Command::Forward,
        Command::Reload,
        Command::GoToAddress,
        Command::FocusAddress,
        Command::Cancel,
    ];

    /// The name the code uses, which is also the name of the control that sends it.
    pub fn name(self) -> &'static str {
        match self {
            Command::Back => "navigation.back",
            Command::Forward => "navigation.forward",
            Command::Reload => "navigation.reload",
            Command::GoToAddress => "address.go",
            Command::FocusAddress => "address.focus",
            Command::Cancel => "address.cancel",
        }
    }

    /// The words a person reads on the button or in the tooltip.
    pub fn label(self) -> &'static str {
        match self {
            Command::Back => strings::BACK,
            Command::Forward => strings::FORWARD,
            Command::Reload => strings::RELOAD,
            Command::GoToAddress => strings::GO,
            Command::FocusAddress => strings::FOCUS_ADDRESS,
            Command::Cancel => strings::CANCEL,
        }
    }

    /// The keys that send it.
    pub fn shortcuts(self) -> &'static [Shortcut] {
        match self {
            Command::Back => &BACK_KEYS,
            Command::Forward => &FORWARD_KEYS,
            Command::Reload => &RELOAD_KEYS,
            Command::GoToAddress => &GO_KEYS,
            Command::FocusAddress => &FOCUS_KEYS,
            Command::Cancel => &CANCEL_KEYS,
        }
    }

    /// The command a key sends, if any.
    pub fn for_shortcut(shortcut: Shortcut) -> Option<Command> {
        Command::ALL
            .into_iter()
            .find(|command| command.shortcuts().contains(&shortcut))
    }

    /// The label and the first key, for a tooltip: `Back (Alt+Left)`.
    pub fn hint(self) -> String {
        match self.shortcuts().first() {
            Some(shortcut) => format!("{} ({})", self.label(), shortcut.describe()),
            None => self.label().to_string(),
        }
    }
}

impl Shortcut {
    /// How a person writes the key: `Ctrl+L`, `Alt+Left`, `F5`.
    pub fn describe(self) -> String {
        let key = match self.key {
            Key::Char(letter) => letter.to_ascii_uppercase().to_string(),
            Key::Left => "Left".to_string(),
            Key::Right => "Right".to_string(),
            Key::Enter => "Enter".to_string(),
            Key::Escape => "Escape".to_string(),
            Key::F5 => "F5".to_string(),
            Key::F6 => "F6".to_string(),
        };
        let mut text = String::new();
        if self.ctrl {
            text.push_str("Ctrl+");
        }
        if self.alt {
            text.push_str("Alt+");
        }
        text.push_str(&key);
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_commands_share_a_key() {
        let mut seen = Vec::new();
        for command in Command::ALL {
            for shortcut in command.shortcuts() {
                assert!(
                    !seen.contains(shortcut),
                    "{shortcut:?} is used by two commands"
                );
                seen.push(*shortcut);
            }
        }
    }

    #[test]
    fn every_key_finds_its_command() {
        for command in Command::ALL {
            for shortcut in command.shortcuts() {
                assert_eq!(Command::for_shortcut(*shortcut), Some(command));
            }
        }
    }

    #[test]
    fn the_keys_of_firefox_and_chrome_are_there() {
        let find = |ctrl, alt, key| Command::for_shortcut(Shortcut { ctrl, alt, key });
        assert_eq!(
            find(true, false, Key::Char('l')),
            Some(Command::FocusAddress)
        );
        assert_eq!(
            find(false, true, Key::Char('d')),
            Some(Command::FocusAddress)
        );
        assert_eq!(find(false, false, Key::F6), Some(Command::FocusAddress));
        assert_eq!(find(false, true, Key::Left), Some(Command::Back));
        assert_eq!(find(false, true, Key::Right), Some(Command::Forward));
        assert_eq!(find(false, false, Key::F5), Some(Command::Reload));
        assert_eq!(find(true, false, Key::Char('r')), Some(Command::Reload));
        assert_eq!(find(false, false, Key::Escape), Some(Command::Cancel));
        assert_eq!(find(false, false, Key::Enter), Some(Command::GoToAddress));
        assert_eq!(find(false, false, Key::Char('x')), None);
    }

    #[test]
    fn names_are_unique_and_every_command_has_a_key_and_a_label() {
        let mut names = Vec::new();
        for command in Command::ALL {
            assert!(!names.contains(&command.name()));
            names.push(command.name());
            assert!(!command.label().is_empty());
            assert!(!command.shortcuts().is_empty());
        }
    }

    #[test]
    fn hints_name_the_first_key() {
        assert_eq!(Command::Back.hint(), "Back (Alt+Left)");
        assert_eq!(Command::Reload.hint(), "Reload (F5)");
        assert_eq!(Command::FocusAddress.hint(), "Go to the address (Ctrl+L)");
    }
}
