// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words of the find bar and of the zoom (issue #365; `docs/design/ux/find-and-zoom.md`).

/// The name of the find bar, and of its field.
pub const BAR: &str = "Find in page";
pub const FIELD: &str = "Find in page";
pub const PLACEHOLDER: &str = "Find in page";
pub const PREVIOUS: &str = "Previous match";
pub const NEXT: &str = "Next match";
pub const CLOSE: &str = "Close find bar";
/// The labels of the commands that have no button of their own (the table of `commands.md`).
pub const OPEN_COMMAND: &str = "Find in page";
pub const ZOOM_IN: &str = "Zoom in";
pub const ZOOM_OUT: &str = "Zoom out";
pub const ZOOM_RESET: &str = "Reset the zoom";

/// The name of the count, for a screen reader.
pub const COUNT: &str = "Matches";
/// What the count says when the field has text and the page has none of it (rule FP3).
pub const NO_MATCHES: &str = "No matches";

/// What the count says of the match that is current: `2 of 3`.
pub fn count(current: usize, total: usize) -> String {
    format!("{current} of {total}")
}

/// The name of the zoom indicator: `Zoom 150%` (rule PZ5).
pub fn zoom_name(percent: u32) -> String {
    format!("Zoom {percent}%")
}

/// What the zoom indicator does, said as its description: `Press to go back to 100%`.
pub fn zoom_description(default_percent: u32) -> String {
    format!("Press to go back to {default_percent}%")
}

/// The words drawn in the indicator.
pub fn zoom_shown(percent: u32) -> String {
    format!("{percent}%")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_count_and_of_the_indicator() {
        assert_eq!(count(2, 3), "2 of 3");
        assert_eq!(zoom_name(150), "Zoom 150%");
        assert_eq!(zoom_description(100), "Press to go back to 100%");
        assert_eq!(zoom_shown(67), "67%");
    }
}
