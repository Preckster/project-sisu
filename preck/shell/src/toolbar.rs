// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How wide the window is for the toolbar, and how many rows the toolbar has (issue #472, W1).
//!
//! The width counts in the logical pixels of Iced, which are physical pixels divided by the
//! scale factor, and the scale factor of the window is the setting `appearance.text_size`. Iced
//! sends no resize when only the scale factor changes, so the window works the width out again
//! when the text size is taken ([`width_after_rescale`]).

/// The width, in logical pixels, from which the toolbar is one row. The controls before the
/// address field take about 325 px and the three buttons to the window's own pages about 320 px
/// (at the default text size, with the downloads button not yet there); the field must keep at
/// least about 200 px, and the downloads button needs about 100 px more. Below this width the
/// three buttons stand in a row of their own (review of #472, W1).
pub const ONE_ROW: f32 = 1000.0;

/// Whether the toolbar is one row in a window of this width (in logical pixels).
pub fn is_one_row(width: f32) -> bool {
    width >= ONE_ROW
}

/// The width of the window in logical pixels after the scale factor (the text size) went from
/// `old` to `new`. The window has the same number of physical pixels, so the number of logical
/// ones is in proportion to the old scale and to the new one, the other way round: at 150% a
/// window that was 1100 logical pixels wide is 733 wide.
pub fn width_after_rescale(width: f32, old: f32, new: f32) -> f32 {
    if old > 0.0 && new > 0.0 {
        width * old / new
    } else {
        width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_larger_text_size_makes_the_window_fewer_logical_pixels_wide() {
        assert_eq!(width_after_rescale(1100.0, 1.0, 1.5).round(), 733.0);
        assert_eq!(width_after_rescale(1100.0, 1.0, 2.0), 550.0);
    }

    #[test]
    fn back_to_the_old_text_size_gives_the_old_width() {
        let there = width_after_rescale(1100.0, 1.0, 1.5);
        assert!((width_after_rescale(there, 1.5, 1.0) - 1100.0).abs() < 0.01);
    }

    #[test]
    fn the_same_or_an_unusable_scale_leaves_the_width() {
        assert_eq!(width_after_rescale(900.0, 1.25, 1.25), 900.0);
        assert_eq!(width_after_rescale(900.0, 0.0, 1.5), 900.0);
        assert_eq!(width_after_rescale(900.0, 1.5, 0.0), 900.0);
    }

    #[test]
    fn a_window_of_1100_pixels_has_two_rows_at_150_percent_and_one_at_100() {
        // The case of the review of PR 481: the text size chosen while the window runs.
        assert!(is_one_row(1100.0));
        assert!(!is_one_row(width_after_rescale(1100.0, 1.0, 1.5)));
        let back = width_after_rescale(width_after_rescale(1100.0, 1.0, 1.5), 1.5, 1.0);
        assert!(is_one_row(back));
    }

    #[test]
    fn the_limit_is_the_first_width_of_one_row() {
        assert!(is_one_row(ONE_ROW));
        assert!(!is_one_row(ONE_ROW - 1.0));
    }
}
