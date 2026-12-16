// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The file beside the program that fixes two switches for every account on a computer (section 8
//! of `docs/design/ux/settings.md`: rules EA1 to EA9), and the view that asks a profile older
//! than the checks about them once (section 9: rules EU1 to EU8).
//!
//! The file is read when the browser starts and nothing else is done with it: it is not fetched
//! from anywhere, not written by the browser and not sent to anyone (rule EA2).

use std::fmt;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::Value;

use super::profile::{Context, Profile};
use super::tree::CHECKS;
use crate::strings::settings as words;

/// The name of the file, in the folder the browser is installed in (rule EA1).
pub const FILE: &str = "fixed-settings.json";

/// What the file holds, as far as it can be read.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Read {
    /// What the file fixes: the name and `on` or `off`. Whether it is in force depends on the
    /// profile (rule EA9).
    pub fixed: Vec<(String, String)>,
    /// What is not used (rule EA2): an entry that is not one of the two names or not `on` or `off`,
    /// or `the whole file` when it is not in the form of rule EA1.
    pub unread: Vec<String>,
}

/// The name that stands for a file that cannot be read at all.
pub const WHOLE_FILE: &str = "the whole file";

/// An object read in the order of the file, which `serde_json`'s own map does not keep.
struct Pairs(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Pairs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Pairs, D::Error> {
        struct Pairing;
        impl<'de> Visitor<'de> for Pairing {
            type Value = Pairs;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Pairs, A::Error> {
                let mut pairs: Vec<(String, Value)> = Vec::new();
                while let Some((name, value)) = map.next_entry::<String, Value>()? {
                    // A name that comes twice has its last value, as in any reader of JSON.
                    pairs.retain(|(seen, _)| *seen != name);
                    pairs.push((name, value));
                }
                Ok(Pairs(pairs))
            }
        }
        deserializer.deserialize_map(Pairing)
    }
}

/// Rules EA1, EA2: reading the file. `content` is `None` for no file. In a copy that someone
/// else updates, an entry for `updates.automatic` is not used, since that copy has no such
/// setting (rule EA5).
pub fn read_file(content: Option<&str>, packaged: bool) -> Read {
    let mut read = Read::default();
    let Some(content) = content else {
        return read;
    };
    let Ok(Pairs(entries)) = serde_json::from_str::<Pairs>(content) else {
        read.unread.push(WHOLE_FILE.to_owned());
        return read;
    };
    for (name, value) in entries {
        let on_or_off = match &value {
            Value::String(text) if text == "on" || text == "off" => Some(text.clone()),
            _ => None,
        };
        match on_or_off {
            Some(value)
                if CHECKS.contains(&name.as_str()) &&
                    !(packaged && name == "updates.automatic") =>
            {
                read.fixed.push((name, value));
            },
            _ => read.unread.push(name),
        }
    }
    read
}

/// Rule EA3: what the file fixes holds for every profile that this copy opens. Puts what is in
/// force (rule EA9) into the profile; the profile's own values are kept, and are in force again
/// when the entry or the file is gone.
pub fn apply(profile: &mut Profile, read: &Read) {
    profile.fixed.clear();
    for (name, value) in &read.fixed {
        if profile.file_in_force(name, value) {
            profile.fixed.insert(name.clone(), value.clone());
        }
    }
}

/// The lines that About shows under the version for what is not used (rule EA2).
pub fn unread_lines(read: &Read) -> Vec<String> {
    read.unread
        .iter()
        .map(|name| {
            if name == WHOLE_FILE {
                words::FIXED_UNREAD_FILE.to_owned()
            } else {
                words::fill(words::FIXED_UNREAD, &[("name", name)])
            }
        })
        .collect()
}

/// How the switch for updates stands under About (rules EA4, EA5, EB2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Updates {
    /// A copy that someone else updates: no switch and no "Check now" (rule UO8 of own requests).
    Packaged,
    Switch {
        on: bool,
        fixed: bool,
        /// "Check now" is there (not where the file fixes updates to off: rule EA5).
        check_now: bool,
        /// The line "This copy does not check for updates." stands in the place of the line for
        /// "off" (rule EA4).
        no_check_line: bool,
    },
}

/// What About and the switch for the lists show (rule EA4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChecksView {
    pub updates: Updates,
    pub lists_on: bool,
    pub lists_fixed: bool,
}

pub fn checks_view(context: &Context, profile: &Profile) -> ChecksView {
    let managed = !context.build.packaged &&
        profile.fixed.get("updates.automatic").map(String::as_str) == Some("off");
    let updates = if context.build.packaged {
        Updates::Packaged
    } else {
        Updates::Switch {
            on: profile.in_force(context, "updates.automatic") == "on",
            fixed: profile.fixed.contains_key("updates.automatic"),
            check_now: !managed,
            no_check_line: managed,
        }
    };
    ChecksView {
        updates,
        lists_on: profile.in_force(context, "blocking.update_lists") == "on",
        lists_fixed: profile.fixed.contains_key("blocking.update_lists"),
    }
}

/// What the first start of a version with the checks shows (rule EU3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartView {
    /// Nothing is shown.
    Nothing,
    /// The view, in a tab in front.
    InFront,
    /// The view, in a tab behind the page that was asked for.
    Behind,
}

/// Rules EU3 to EU5, EU7: what a start shows, and whether the profile has been asked afterwards.
pub fn start_with_checks(
    profile: &Profile,
    asked: bool,
    started_with_address: bool,
) -> (StartView, bool) {
    if !profile.made.older {
        // A new profile: each check is as the release has it, and the welcome page asks about
        // one that is off (rules UO2 and UO7 of own requests).
        return (StartView::Nothing, asked);
    }
    if CHECKS
        .iter()
        .all(|id| profile.fixed.get(*id).map(String::as_str) == Some("off"))
    {
        // The file fixes both switches to off: there is nothing to turn on (rule EU7).
        return (StartView::Nothing, true);
    }
    if asked {
        // The view was shown once, and is not shown again (rule EU5).
        return (StartView::Nothing, true);
    }
    (
        if started_with_address {
            StartView::Behind
        } else {
            StartView::InFront
        },
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tree::Mode;

    fn both_on() -> Context {
        let mut context = Context::model();
        context.release_checks = (true, true);
        context
    }

    fn read_profile(
        context: &Context,
        content: Option<&str>,
        own: &[(&str, &str)],
    ) -> (Read, Profile) {
        let read = read_file(content, context.build.packaged);
        let mut profile = Profile::new(context).with_own(own);
        apply(&mut profile, &read);
        (read, profile)
    }

    /// The nine rows of the table of section 8.2: what the file holds, what it fixes (and
    /// whether that is in force), what is not used, and what About and the switch for the lists
    /// show. The last two columns of the table, the requests, are those of own requests' model.
    #[test]
    fn the_nine_rows_of_section_8_2() {
        struct Case {
            content: Option<&'static str>,
            packaged: bool,
            release: bool,
            own: &'static [(&'static str, &'static str)],
            fixed: &'static [(&'static str, &'static str)],
            not_used: &'static [&'static str],
            lines: &'static [&'static str],
            updates: Updates,
            lists_on: bool,
            lists_fixed: bool,
        }
        let switch = |on, fixed, check_now, no_check_line| Updates::Switch {
            on,
            fixed,
            check_now,
            no_check_line,
        };
        let cases = [
            // 1
            Case {
                content: None,
                packaged: false,
                release: false,
                own: &[],
                fixed: &[],
                not_used: &[],
                lines: &[],
                updates: switch(false, false, true, false),
                lists_on: false,
                lists_fixed: false,
            },
            // 2: "on" is not in force for a check that is off by default (EA9).
            Case {
                content: Some(r#"{"updates.automatic": "on"}"#),
                packaged: false,
                release: false,
                own: &[],
                fixed: &[],
                not_used: &[],
                lines: &[],
                updates: switch(false, false, true, false),
                lists_on: false,
                lists_fixed: false,
            },
            // 3
            Case {
                content: Some(r#"{"updates.automatic": "off"}"#),
                packaged: false,
                release: false,
                own: &[],
                fixed: &[("updates.automatic", "off")],
                not_used: &[],
                lines: &[],
                updates: switch(false, true, false, true),
                lists_on: false,
                lists_fixed: false,
            },
            // 4
            Case {
                content: Some(r#"{"blocking.update_lists": "off"}"#),
                packaged: false,
                release: false,
                own: &[],
                fixed: &[("blocking.update_lists", "off")],
                not_used: &[],
                lines: &[],
                updates: switch(false, false, true, false),
                lists_on: false,
                lists_fixed: true,
            },
            // 5
            Case {
                content: Some(r#"{"updates.automatic": "off", "blocking.update_lists": "off"}"#),
                packaged: false,
                release: false,
                own: &[],
                fixed: &[
                    ("updates.automatic", "off"),
                    ("blocking.update_lists", "off"),
                ],
                not_used: &[],
                lines: &[],
                updates: switch(false, true, false, true),
                lists_on: false,
                lists_fixed: true,
            },
            // 6: a value that is no value, and a name that is not one of the two.
            Case {
                content: Some(r#"{"updates.automatic": "never", "search.suggestions": "on"}"#),
                packaged: false,
                release: false,
                own: &[],
                fixed: &[],
                not_used: &["updates.automatic", "search.suggestions"],
                lines: &[
                    "An entry of the file fixed-settings.json is not used: updates.automatic.",
                    "An entry of the file fixed-settings.json is not used: search.suggestions.",
                ],
                updates: switch(false, false, true, false),
                lists_on: false,
                lists_fixed: false,
            },
            // 7: a file that is not in the form.
            Case {
                content: Some("updates = off"),
                packaged: false,
                release: false,
                own: &[],
                fixed: &[],
                not_used: &["the whole file"],
                lines: &["The file fixed-settings.json could not be read and is not used."],
                updates: switch(false, false, true, false),
                lists_on: false,
                lists_fixed: false,
            },
            // 8: a copy that someone else updates.
            Case {
                content: Some(r#"{"updates.automatic": "on"}"#),
                packaged: true,
                release: false,
                own: &[],
                fixed: &[],
                not_used: &["updates.automatic"],
                lines: &[
                    "An entry of the file fixed-settings.json is not used: updates.automatic.",
                ],
                updates: Updates::Packaged,
                lists_on: false,
                lists_fixed: false,
            },
            // 9: the same file in a profile of a release that has both checks on by default; the
            // person had turned updates off.
            Case {
                content: Some(r#"{"updates.automatic": "on"}"#),
                packaged: false,
                release: true,
                own: &[("updates.automatic", "off")],
                fixed: &[("updates.automatic", "on")],
                not_used: &[],
                lines: &[],
                updates: switch(true, true, true, false),
                lists_on: true,
                lists_fixed: false,
            },
        ];
        for (number, case) in cases.into_iter().enumerate() {
            let row = number + 1;
            let mut context = if case.release {
                both_on()
            } else {
                Context::model()
            };
            context.build.packaged = case.packaged;
            let (read, profile) = read_profile(&context, case.content, case.own);
            let fixed: Vec<(&str, &str)> = profile
                .fixed
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect();
            let mut expected: Vec<(&str, &str)> = case.fixed.to_vec();
            expected.sort();
            assert_eq!(fixed, expected, "row {row}: fixed");
            assert_eq!(read.unread, case.not_used, "row {row}: not used");
            assert_eq!(
                unread_lines(&read),
                case.lines,
                "row {row}: the lines of About"
            );
            let view = checks_view(&context, &profile);
            assert_eq!(view.updates, case.updates, "row {row}: About shows");
            assert_eq!(view.lists_on, case.lists_on, "row {row}: the lists' switch");
            assert_eq!(
                view.lists_fixed, case.lists_fixed,
                "row {row}: the lists' switch is fixed"
            );
            // Only the two names are ever fixed, and the file never turns on a check that is
            // off by default.
            for id in profile.fixed.keys() {
                assert!(CHECKS.contains(&id.as_str()), "row {row}: {id} was fixed");
            }
            for id in CHECKS {
                if profile.made_with(id) == "off" {
                    assert_ne!(profile.in_force(&context, id), "on", "row {row}: {id}");
                }
            }
        }
    }

    #[test]
    fn the_file_is_read_in_the_order_it_is_written_and_a_name_twice_has_its_last_value() {
        let read = read_file(
            Some(r#"{"b": "x", "updates.automatic": "off", "a": 1, "updates.automatic": "on"}"#),
            false,
        );
        assert_eq!(read.unread, ["b", "a"]);
        assert_eq!(
            read.fixed,
            [("updates.automatic".to_owned(), "on".to_owned())]
        );
    }

    #[test]
    fn a_file_that_is_not_an_object_is_not_used_at_all() {
        for content in ["[]", "\"on\"", "null", "{", "", "7"] {
            let read = read_file(Some(content), false);
            assert_eq!(read.unread, [WHOLE_FILE], "{content:?}");
            assert!(read.fixed.is_empty());
        }
    }

    #[test]
    fn the_persons_value_is_kept_and_is_in_force_again_when_the_entry_is_gone() {
        let context = both_on();
        let mut profile = Profile::new(&context).with_own(&[("updates.automatic", "off")]);
        apply(
            &mut profile,
            &read_file(Some(r#"{"updates.automatic": "on"}"#), false),
        );
        assert_eq!(profile.in_force(&context, "updates.automatic"), "on");
        assert_eq!(profile.own["updates.automatic"], "off");
        apply(&mut profile, &read_file(None, false));
        assert_eq!(profile.in_force(&context, "updates.automatic"), "off");
    }

    #[test]
    fn a_fixed_setting_carries_neither_the_mark_nor_put_back() {
        let context = Context::model();
        let mut profile = Profile::new(&context).with_own(&[("updates.automatic", "on")]);
        assert_eq!(profile.changed_by_you(&context).len(), 1);
        apply(
            &mut profile,
            &read_file(Some(r#"{"updates.automatic": "off"}"#), false),
        );
        assert!(profile.changed_by_you(&context).is_empty());
    }

    /// The eight rows of the table of section 9.2.
    #[test]
    fn the_eight_rows_of_section_9_2() {
        let context = Context::model();
        let older = || Profile::new(&context).older();
        let fixed = |profile: &mut Profile, entries: &[(&str, &str)]| {
            for (name, value) in entries {
                if profile.file_in_force(name, value) {
                    profile
                        .fixed
                        .insert((*name).to_owned(), (*value).to_owned());
                }
            }
        };
        let mut on_both = older();
        fixed(
            &mut on_both,
            &[("updates.automatic", "on"), ("blocking.update_lists", "on")],
        );
        let mut off_updates = older();
        fixed(&mut off_updates, &[("updates.automatic", "off")]);
        let mut off_both = older();
        fixed(
            &mut off_both,
            &[
                ("updates.automatic", "off"),
                ("blocking.update_lists", "off"),
            ],
        );
        let rows: [(Profile, bool, bool, StartView, &str, &str); 8] = [
            (
                Profile::new(&context),
                false,
                false,
                StartView::Nothing,
                "off",
                "off",
            ),
            (older(), false, false, StartView::InFront, "off", "off"),
            (older(), false, true, StartView::Behind, "off", "off"),
            (older(), true, false, StartView::Nothing, "off", "off"),
            (
                older().with_own(&[("updates.automatic", "on")]),
                true,
                false,
                StartView::Nothing,
                "on",
                "off",
            ),
            (on_both, false, false, StartView::InFront, "off", "off"),
            (off_updates, false, false, StartView::InFront, "off", "off"),
            (off_both, false, false, StartView::Nothing, "off", "off"),
        ];
        for (number, (profile, asked, address, view, updates, lists)) in
            rows.into_iter().enumerate()
        {
            let row = number + 1;
            assert_eq!(
                start_with_checks(&profile, asked, address).0,
                view,
                "row {row}"
            );
            assert_eq!(
                profile.in_force(&context, "updates.automatic"),
                updates,
                "row {row}"
            );
            assert_eq!(
                profile.in_force(&context, "blocking.update_lists"),
                lists,
                "row {row}"
            );
        }
    }

    #[test]
    fn the_view_is_shown_once_and_then_the_profile_has_been_asked() {
        let context = Context::model();
        let profile = Profile::new(&context).older();
        let (view, asked) = start_with_checks(&profile, false, false);
        assert_eq!(view, StartView::InFront);
        assert!(asked);
        assert_eq!(
            start_with_checks(&profile, asked, false).0,
            StartView::Nothing
        );
        // A new profile is not shown it, and is not marked as asked.
        let new = Profile::new(&context);
        assert_eq!(
            start_with_checks(&new, false, false),
            (StartView::Nothing, false)
        );
    }

    #[test]
    fn neither_check_is_on_in_a_profile_that_is_older_than_the_checks_unless_its_person_turned_it_on()
     {
        let mut context = both_on();
        context.build.packaged = false;
        let profile = Profile::new(&context).older();
        assert_eq!(profile.in_force(&context, "updates.automatic"), "off");
        assert_eq!(profile.in_force(&context, "blocking.update_lists"), "off");
        assert_eq!(
            profile.in_force(&context, "protection.mode"),
            Mode::UserFriendly.id()
        );
    }
}
