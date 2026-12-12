// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Giving a command a key and taking one away (rules EK2 to EK7 of
//! `docs/design/ux/settings.md`). The commands, their names and their own keys are the commands
//! table's (`commands.rs`, `docs/design/ux/commands.md`); a key is written as the table writes
//! it: `Ctrl+L`, `Alt+Left`, `F5`.

use super::profile::Profile;
use crate::strings::settings as words;

/// One command of the browser with its own keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandKeys {
    /// Its name, such as `navigation.back`.
    pub name: String,
    /// What the page calls it.
    pub label: String,
    /// Its own keys.
    pub keys: Vec<String>,
    /// Its keys cannot be changed (rule EK6).
    pub fixed: bool,
}

/// What a change of keys came to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyResult {
    /// The keys were taken.
    pub ok: bool,
    /// The keys belong to another command, and "Use it here instead" would take them.
    pub asks: bool,
    /// What the row then says.
    pub line: Option<String>,
    pub profile: Profile,
}

/// The commands, and the keys that the system keeps for itself (rule EK5).
#[derive(Clone, Debug)]
pub struct Keymap {
    pub commands: Vec<CommandKeys>,
    pub system: Vec<String>,
}

fn command(name: &str, label: &str, keys: &[&str], fixed: bool) -> CommandKeys {
    CommandKeys {
        name: name.to_owned(),
        label: label.to_owned(),
        keys: keys.iter().map(|key| (*key).to_owned()).collect(),
        fixed,
    }
}

/// Keys that every system keeps (rule EK5). Which keys each system keeps is #73's to list; these
/// are the ones the windows of Windows and of the common Linux desktops close or switch with.
pub const SYSTEM_KEYS: [&str; 4] = ["Alt+F4", "Alt+Tab", "Ctrl+Alt+Delete", "Alt+Space"];

impl Keymap {
    /// The commands of the specification's examples: those of the window as it was, with two
    /// more that the examples need.
    pub fn model() -> Keymap {
        Keymap {
            commands: vec![
                command("navigation.back", "Back", &["Alt+Left"], false),
                command("navigation.forward", "Forward", &["Alt+Right"], false),
                command("navigation.reload", "Reload", &["F5", "Ctrl+R"], false),
                command(
                    "address.focus",
                    "Go to the address",
                    &["Ctrl+L", "Alt+D"],
                    false,
                ),
                command(
                    "focus.switch",
                    "Switch between the interface and the page",
                    &["F6"],
                    false,
                ),
                command("focus.next", "Go to the next control", &["Tab"], true),
                command(
                    "focus.previous",
                    "Go to the previous control",
                    &["Shift+Tab"],
                    true,
                ),
                command(
                    "focus.press",
                    "Press the button that has the keyboard",
                    &["Space"],
                    true,
                ),
                command("address.cancel", "Put back the address", &["Escape"], true),
                command("settings.open", "Settings", &[], false),
                command("tab.new", "New tab", &["Ctrl+T"], false),
            ],
            system: SYSTEM_KEYS.iter().map(|key| (*key).to_owned()).collect(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&CommandKeys> {
        self.commands.iter().find(|command| command.name == name)
    }

    /// The keys of a command in a profile: its own, unless the person changed them.
    pub fn keys_of(&self, profile: &Profile, name: &str) -> Vec<String> {
        profile
            .keys
            .get(name)
            .cloned()
            .or_else(|| self.get(name).map(|command| command.keys.clone()))
            .unwrap_or_default()
    }

    /// The command that has these keys, if one has.
    pub fn holder(&self, profile: &Profile, keys: &str, except: &str) -> Option<&CommandKeys> {
        self.commands.iter().find(|command| {
            command.name != except &&
                self.keys_of(profile, &command.name)
                    .iter()
                    .any(|k| k == keys)
        })
    }

    /// Rules EK2 to EK6: giving a command a key. `take` is the answer "Use it here instead".
    pub fn give_key(&self, profile: &Profile, name: &str, keys: &str, take: bool) -> KeyResult {
        let refused = |line: String| KeyResult {
            ok: false,
            asks: false,
            line: Some(line),
            profile: profile.clone(),
        };
        let Some(this) = self.get(name) else {
            return refused(words::KEY_BAD.replace("{keys}", keys));
        };
        if this.fixed {
            return refused(words::KEY_FIXED.to_owned());
        }
        if self.system.iter().any(|system| system == keys) {
            return refused(words::fill(words::KEY_SYSTEM, &[("keys", keys)]));
        }
        if !usable_key(keys) {
            return refused(words::fill(words::KEY_BAD, &[("keys", keys)]));
        }
        let holder = self.holder(profile, keys, name);
        if holder.is_some_and(|holder| holder.fixed) {
            return refused(words::KEY_FIXED.to_owned());
        }
        if let Some(holder) = holder &&
            !take
        {
            return KeyResult {
                ok: false,
                asks: true,
                line: Some(words::fill(
                    words::KEY_TAKEN,
                    &[("keys", keys), ("command", &holder.label)],
                )),
                profile: profile.clone(),
            };
        }
        let mut next = profile.clone();
        if let Some(holder) = holder {
            let rest: Vec<String> = self
                .keys_of(profile, &holder.name)
                .into_iter()
                .filter(|key| key != keys)
                .collect();
            next.keys.insert(holder.name.clone(), rest);
        }
        let mut mine: Vec<String> = self
            .keys_of(profile, name)
            .into_iter()
            .filter(|key| key != keys)
            .collect();
        mine.push(keys.to_owned());
        next.keys.insert(name.to_owned(), mine);
        self.tidy(&mut next);
        KeyResult {
            ok: true,
            asks: false,
            line: None,
            profile: next,
        }
    }

    /// Rule EK2: "Remove" beside a key takes it away, except from the commands of rule EK6.
    pub fn remove_key(&self, profile: &Profile, name: &str, keys: &str) -> KeyResult {
        if self.get(name).is_none_or(|command| command.fixed) {
            return KeyResult {
                ok: false,
                asks: false,
                line: Some(words::KEY_FIXED.to_owned()),
                profile: profile.clone(),
            };
        }
        let mut next = profile.clone();
        let rest: Vec<String> = self
            .keys_of(profile, name)
            .into_iter()
            .filter(|key| key != keys)
            .collect();
        next.keys.insert(name.to_owned(), rest);
        self.tidy(&mut next);
        KeyResult {
            ok: true,
            asks: false,
            line: None,
            profile: next,
        }
    }

    /// Rule EN2: only what differs from a command's own keys is kept.
    fn tidy(&self, profile: &mut Profile) {
        for command in &self.commands {
            let Some(now) = profile.keys.get(&command.name) else {
                continue;
            };
            let same =
                now.len() == command.keys.len() && now.iter().all(|key| command.keys.contains(key));
            if same {
                profile.keys.remove(&command.name);
            }
        }
    }

    /// The first key that two commands share, if any (a fault).
    pub fn shared_keys(&self, profile: &Profile) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut shared = Vec::new();
        for command in &self.commands {
            for keys in self.keys_of(profile, &command.name) {
                if seen.contains(&keys) {
                    shared.push(keys);
                } else {
                    seen.push(keys);
                }
            }
        }
        shared
    }

    /// The names of the commands whose keys were changed.
    pub fn changed(&self, profile: &Profile) -> usize {
        profile.keys.len()
    }
}

/// Rule EK3: a key needs Ctrl or Alt with it, or is a function key.
pub fn usable_key(keys: &str) -> bool {
    if keys.starts_with("Ctrl+") || keys.starts_with("Alt+") {
        return true;
    }
    let function = keys.strip_prefix("Shift+").unwrap_or(keys);
    function.strip_prefix('F').is_some_and(|number| {
        !number.starts_with('0') &&
            number.len() <= 2 &&
            number.parse::<u32>().is_ok_and(|n| (1..=12).contains(&n))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::profile::Context;

    fn base() -> (Keymap, Profile) {
        (Keymap::model(), Profile::new(&Context::model()))
    }

    /// A row of that table: the command, the keys pressed, whether they were taken, what the row
    /// says, and the keys afterwards.
    type Row<'a> = (&'a str, &'a str, bool, bool, &'a str, &'a [&'a str]);

    /// The ten rows of the table of section 5.5: the command, the keys pressed, whether they were
    /// taken ("Use it here instead" answered, for the fourth), the row then says, and the keys
    /// afterwards.
    #[test]
    fn the_ten_rows_of_section_5_5() {
        let rows: [Row<'_>; 10] = [
            ("settings.open", "Ctrl+,", false, true, "", &["Ctrl+,"]),
            (
                "address.focus",
                "Ctrl+E",
                false,
                true,
                "",
                &["Ctrl+L", "Alt+D", "Ctrl+E"],
            ),
            (
                "tab.new",
                "Ctrl+L",
                false,
                false,
                "Ctrl+L is used by \"Go to the address\".",
                &["Ctrl+T"],
            ),
            ("tab.new", "Ctrl+L", true, true, "", &["Ctrl+T", "Ctrl+L"]),
            (
                "navigation.reload",
                "R",
                false,
                false,
                "R cannot be used: a key needs Ctrl or Alt with it, or must be a function key.",
                &["F5", "Ctrl+R"],
            ),
            (
                "navigation.reload",
                "Shift+R",
                false,
                false,
                "Shift+R cannot be used: a key needs Ctrl or Alt with it, or must be a function key.",
                &["F5", "Ctrl+R"],
            ),
            (
                "navigation.reload",
                "F9",
                false,
                true,
                "",
                &["F5", "Ctrl+R", "F9"],
            ),
            (
                "navigation.back",
                "Alt+F4",
                false,
                false,
                "Alt+F4 is kept by the system.",
                &["Alt+Left"],
            ),
            (
                "focus.next",
                "Ctrl+J",
                false,
                false,
                "These keys cannot be changed: Settings itself is used with them.",
                &["Tab"],
            ),
            (
                "tab.new",
                "Tab",
                false,
                false,
                "Tab cannot be used: a key needs Ctrl or Alt with it, or must be a function key.",
                &["Ctrl+T"],
            ),
        ];
        let (map, profile) = base();
        for (number, (name, keys, take, taken, says, afterwards)) in rows.into_iter().enumerate() {
            let row = number + 1;
            let result = map.give_key(&profile, name, keys, take);
            assert_eq!(result.ok, taken, "row {row}: taken");
            assert_eq!(
                result.line.unwrap_or_default(),
                says,
                "row {row}: the row says"
            );
            assert_eq!(
                map.keys_of(&result.profile, name),
                afterwards,
                "row {row}: its keys"
            );
            assert!(map.shared_keys(&result.profile).is_empty(), "row {row}");
            if !result.ok {
                assert_eq!(
                    result.profile, profile,
                    "row {row}: a refused change changed something"
                );
            }
        }
    }

    #[test]
    fn a_refused_row_that_asks_offers_the_other_command_and_does_not_change_it() {
        let (map, profile) = base();
        let asked = map.give_key(&profile, "tab.new", "Ctrl+L", false);
        assert!(asked.asks && !asked.ok);
        let taken = map.give_key(&profile, "tab.new", "Ctrl+L", true);
        assert_eq!(map.keys_of(&taken.profile, "address.focus"), ["Alt+D"]);
    }

    /// A sweep, as the model's: whatever is tried, in whatever order, no two commands share a key,
    /// a refused change changes nothing, and the four fixed commands keep their keys.
    #[test]
    fn whatever_is_tried_no_two_commands_share_a_key() {
        let (map, mut profile) = base();
        let tries = [
            "Ctrl+L", "Ctrl+T", "F5", "F6", "Alt+Left", "Ctrl+R", "Alt+D", "Ctrl+,", "Tab",
            "Escape", "Space", "Alt+F4", "X", "F9",
        ];
        let mut count = 0;
        for _ in 0..3 {
            for command in &map.commands {
                for keys in tries {
                    count += 1;
                    let before = profile.clone();
                    let result = map.give_key(&profile, &command.name, keys, count % 2 == 0);
                    profile = result.profile;
                    assert!(
                        map.shared_keys(&profile).is_empty(),
                        "{keys} after {}",
                        command.name
                    );
                    if !result.ok {
                        assert_eq!(profile, before);
                    }
                    for fixed in map.commands.iter().filter(|c| c.fixed) {
                        assert_eq!(map.keys_of(&profile, &fixed.name), fixed.keys);
                    }
                    if count % 7 == 0 {
                        let first = map.keys_of(&profile, &command.name).first().cloned();
                        if let Some(first) = first {
                            profile = map.remove_key(&profile, &command.name, &first).profile;
                        }
                    }
                }
            }
        }
        assert!(count > 400, "{count} changes tried");
    }

    #[test]
    fn a_command_whose_keys_are_its_own_again_loses_the_mark() {
        let (map, profile) = base();
        let changed = map
            .give_key(&profile, "navigation.reload", "F9", false)
            .profile;
        assert_eq!(map.changed(&changed), 1);
        let back = map.remove_key(&changed, "navigation.reload", "F9").profile;
        assert_eq!(map.changed(&back), 0);
    }

    #[test]
    fn the_four_fixed_commands_cannot_lose_a_key() {
        let (map, profile) = base();
        let result = map.remove_key(&profile, "focus.next", "Tab");
        assert!(!result.ok);
        assert_eq!(result.line.as_deref(), Some(words::KEY_FIXED));
    }

    #[test]
    fn a_key_is_usable_with_ctrl_or_alt_or_as_a_function_key() {
        for keys in ["Ctrl+L", "Alt+D", "Ctrl+,", "F1", "F12", "Shift+F5"] {
            assert!(usable_key(keys), "{keys}");
        }
        for keys in [
            "R",
            "Shift+R",
            "Tab",
            "F13",
            "F0",
            "Space",
            "Escape",
            "Shift+Tab",
        ] {
            assert!(!usable_key(keys), "{keys}");
        }
    }
}
