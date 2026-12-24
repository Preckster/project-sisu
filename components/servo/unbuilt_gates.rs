// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The features that are off by default because the first process's checks of them are not
//! built (issue #1403). A preference turns each on. With `--sandbox` the first process then says
//! so on standard error, at the start and when the preference is turned on later, with the row
//! of section 6 of `docs/design/process-broker.md` that says what is not checked.
//!
//! **Whoever closes a row takes it out of [`UNBUILT_GATES`]** and the tests. An entry with
//! several rows loses only the closed row's number, and goes when the last one is closed.

use servo_config::prefs::{PrefValue, Preferences, PreferencesObserver};

struct UnbuiltGate {
    preference: &'static str,
    feature: &'static str,
    rows: &'static str,
}

const UNBUILT_GATES: &[UnbuiltGate] = &[
    UnbuiltGate {
        preference: "dom_serviceworker_enabled",
        feature: "service workers",
        rows: "F11, F21, F43",
    },
    UnbuiltGate {
        preference: "dom_testing_html_input_element_select_files_enabled",
        feature: "files chosen by their paths, as WebDriver does",
        rows: "F24",
    },
    UnbuiltGate {
        preference: "dom_webgpu_enabled",
        feature: "WebGPU",
        rows: "F35",
    },
    UnbuiltGate {
        preference: "dom_webxr_test",
        feature: "the WebXR test API",
        rows: "F42",
    },
];

impl UnbuiltGate {
    fn warning(&self) -> String {
        format!(
            "--sandbox: {} is on ({}), and the first process does not check all that a content \
             process can ask of it (docs/design/process-broker.md, section 6, {})",
            self.preference, self.feature, self.rows
        )
    }
}

/// What to say for the features that `preferences` turn on.
fn warnings(preferences: &Preferences) -> Vec<String> {
    UNBUILT_GATES
        .iter()
        .filter(|gate| {
            matches!(
                preferences.get_value(gate.preference),
                PrefValue::Bool(true)
            )
        })
        .map(UnbuiltGate::warning)
        .collect()
}

/// What to say for the features that a change of preferences turns on.
fn warnings_for_changes(changes: &[(&'static str, PrefValue)]) -> Vec<String> {
    UNBUILT_GATES
        .iter()
        .filter(|gate| {
            changes.iter().any(|(name, value)| {
                *name == gate.preference && matches!(value, PrefValue::Bool(true))
            })
        })
        .map(UnbuiltGate::warning)
        .collect()
}

/// Says on standard error what `preferences` turn on. The default log level shows errors only,
/// and this is not one.
pub(crate) fn say(preferences: &Preferences) {
    for warning in warnings(preferences) {
        eprintln!("{warning}");
    }
}

/// Says the same for a preference that is turned on while the browser runs.
pub(crate) struct SayWhenTurnedOn;

impl PreferencesObserver for SayWhenTurnedOn {
    fn prefs_changed(&self, changes: &[(&'static str, PrefValue)]) {
        for warning in warnings_for_changes(changes) {
            eprintln!("{warning}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each preference of the list, with the rows that its line names.
    const EXPECTED: &[(&str, &str)] = &[
        ("dom_serviceworker_enabled", "F11, F21, F43"),
        ("dom_testing_html_input_element_select_files_enabled", "F24"),
        ("dom_webgpu_enabled", "F35"),
        ("dom_webxr_test", "F42"),
    ];

    #[test]
    fn nothing_is_said_of_the_default_preferences() {
        assert_eq!(warnings(&Preferences::default()), Vec::<String>::new());
    }

    #[test]
    fn each_feature_that_is_turned_on_is_said_with_its_rows() {
        assert_eq!(UNBUILT_GATES.len(), EXPECTED.len());
        for (preference, rows) in EXPECTED {
            let mut preferences = Preferences::default();
            preferences.set_value(preference, PrefValue::Bool(true));
            for said in [
                warnings(&preferences),
                warnings_for_changes(&preferences.diff(&Preferences::default())),
            ] {
                assert_eq!(said.len(), 1, "{preference}: {said:?}");
                assert!(said[0].contains(preference), "{}", said[0]);
                assert!(said[0].ends_with(&format!(" {rows})")), "{}", said[0]);
            }
        }
    }

    #[test]
    fn nothing_is_said_when_a_feature_is_turned_off() {
        for (preference, _) in EXPECTED {
            assert!(warnings_for_changes(&[(*preference, PrefValue::Bool(false))]).is_empty());
        }
    }
}
