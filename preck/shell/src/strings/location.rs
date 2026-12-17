// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words of the place in Settings (issues #373 and #374). Most are strings of section 6.2 of
//! `docs/design/location.md`, under the names it gives them (in capitals), and the settings
//! specification repeats them (`docs/design/ux/settings.md`, section 12.1). The last four are
//! this build's own: the buttons of the field and what is said after the place was kept or
//! removed.
//!
//! The braces mark a place for a value; `crate::strings::settings::fill` puts it in.

/// `set_place_name`: Settings, the name of the place.
pub const SET_PLACE_NAME: &str = "Your place";

/// `set_place_says`: Settings, under the name of the place.
pub const SET_PLACE_SAYS: &str = "What sites that you allow are told when they ask for your location. Nothing is sent to find it.";

/// `place_bad`: under the field, when numbers were typed that cannot be read.
pub const PLACE_BAD: &str = "This cannot be read as coordinates. Type the latitude, a comma and a space, then the longitude, with dots for the decimals. For example: 61.498, 23.761";

/// `place_beyond`: under the field, when a number is beyond 90 or 180.
pub const PLACE_BEYOND: &str = "The latitude comes first and lies between -90 and 90. The longitude lies between -180 and 180.";

/// `set_leaves_place`: Settings, what leaves the computer with the usual value.
pub const SET_LEAVES_PLACE: &str = "Nothing is sent to find your location. A site you allow is told where the place is, and nothing else.";

/// `no_place_label`: the state of the place when none is chosen. It stands in Settings where the
/// place's name would stand, and beside the site button when a page is told that none is chosen
/// (issue #375).
pub const NO_PLACE_LABEL: &str = "No place chosen";

/// `no_place_button`: the button of that state; it opens the field. Beside the site button it
/// opens Settings at the place (issue #375).
pub const NO_PLACE_BUTTON: &str = "Choose a place";

/// `place_field`: Settings, the name of the field, now that the list of towns is in the build
/// (issue #374).
pub const PLACE_FIELD: &str = "Town, or coordinates";

/// `place_none_found`: under the field, when nothing in the list fits what was typed.
pub const PLACE_NONE_FOUND: &str = "No town of that name is in the list. You can type coordinates instead. For example: 61.498, 23.761";

/// The button when a place is chosen: it opens the field.
pub const PLACE_CHANGE: &str = "Change the place";

/// The button while the field is open: it keeps what was typed.
pub const PLACE_USE: &str = "Use this place";

/// Said after a place was kept, without moving the keyboard; `{place}` is the place as it is kept.
pub const PLACE_NOW: &str = "Your place is now {place}.";

/// Said after the place was removed ("Put back").
pub const PLACE_GONE: &str = "No place is chosen now.";

#[cfg(test)]
mod tests {
    use super::*;

    /// The example under the field has to be one that can be typed as it stands (section 6.2).
    #[test]
    fn the_example_in_the_lines_under_the_field_is_a_place_that_can_be_typed() {
        for line in [PLACE_BAD, PLACE_NONE_FOUND] {
            let example = line
                .split_once("For example: ")
                .map(|(_, example)| example)
                .expect("an example");
            let kept = crate::settings::place::read(example).expect("the example can be typed");
            assert_eq!(kept.text(), example, "{line}");
        }
    }

    /// No string of this module calls anything safe, trusted, best or recommended, and none names
    /// a product (rules EX3 and EX4 of the settings specification).
    #[test]
    fn no_word_praises_or_names_a_product() {
        for line in [
            SET_PLACE_NAME,
            SET_PLACE_SAYS,
            PLACE_BAD,
            PLACE_BEYOND,
            SET_LEAVES_PLACE,
            NO_PLACE_LABEL,
            NO_PLACE_BUTTON,
            PLACE_FIELD,
            PLACE_NONE_FOUND,
            PLACE_CHANGE,
            PLACE_USE,
            PLACE_NOW,
            PLACE_GONE,
        ] {
            let lower = line.to_lowercase();
            for word in [
                "safe",
                "trusted",
                "best",
                "recommended",
                "preck",
                "google",
                "microsoft",
            ] {
                assert!(!lower.contains(word), "{line}: {word}");
            }
        }
    }
}
