// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How wide the window is, as the window counts it.
//!
//! The width counts in the logical pixels of Iced, which are physical pixels divided by the
//! scale factor, and the scale factor of the window is the setting `appearance.text_size`. Iced
//! sends no resize when only the scale factor changes, so the window works the width out again
//! when the text size is taken ([`width_after_rescale`]).

/// The width, in logical pixels, from which the downloads button has its words. Below it the
/// words give way before the address field does (rule D12 of the address field).
const DOWNLOAD_WORDS: f32 = 1000.0;

/// Whether the downloads button has its words in a window of this width (in logical pixels).
pub fn has_download_words(width: f32) -> bool {
    width >= DOWNLOAD_WORDS
}

/// The smallest window that a person can make, in the pixels of the system, which the text size
/// does not count in (issue #1188). The width is the one of `docs/design/ux/main-window.md`; the
/// height is that of a screen of 720 pixels drawn at 200%.
pub const MIN_WINDOW: (f32, f32) = (600.0, 360.0);

/// The fewest logical pixels of width that hold, in the toolbar, "Not secure" in the site button,
/// the picture of a label, the star and some of the address.
const MIN_LOGICAL_WIDTH: f32 = 400.0;

/// The smallest window at a text size, in the pixels of the system: a large text size needs a
/// wider one.
pub fn min_window(text_scale: f32) -> (f32, f32) {
    (
        MIN_WINDOW.0.max(MIN_LOGICAL_WIDTH * text_scale),
        MIN_WINDOW.1,
    )
}

/// From this width a label beside the site button has its words. Below it, it is a picture
/// (issue #1188), so that the address keeps room.
const LABEL_WORDS: f32 = 640.0;

/// Whether a label beside the site button has its words in a window of this width.
pub fn has_label_words(width: f32) -> bool {
    width >= LABEL_WORDS
}

/// Below this height a site's question hangs over the line and the find bar as well as over the
/// page, because what is left of the page under them may not hold one answer.
const LOW_WINDOW: f32 = 480.0;

/// Whether a window of this height (in logical pixels) is low.
pub fn is_low(height: f32) -> bool {
    height < LOW_WINDOW
}

/// From this width the find bar is one row, with words on its buttons. Below it the words give
/// way to signs; above it only the field gets narrower.
const FIND_WORDS: f32 = 640.0;
/// From this width the signs stand beside the field and the count. Below it (a window of 480
/// pixels with a large text size) they stand in a row of their own.
const FIND_ONE_ROW: f32 = 360.0;
/// From this width the line under the toolbar has its buttons beside its sentence, and a site's
/// question has its three answers side by side.
const LINE_ONE_ROW: f32 = 480.0;

/// How the find bar is drawn (issue #1106).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindShape {
    /// The field, the count and three buttons with words.
    Words,
    /// The same in one row, with a sign on each button.
    Signs,
    /// The field and the count, and the signs under them.
    TwoRows,
}

/// The shape of the find bar in a window of this width (in logical pixels).
pub fn find_shape(width: f32) -> FindShape {
    if width >= FIND_WORDS {
        FindShape::Words
    } else if width >= FIND_ONE_ROW {
        FindShape::Signs
    } else {
        FindShape::TwoRows
    }
}

/// Whether, in a window of this width, the buttons of the line under the toolbar stand under its
/// sentence and the answers of a site's question one under the other.
pub fn rows_are_stacked(width: f32) -> bool {
    width < LINE_ONE_ROW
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
    fn the_find_bar_and_the_line_change_shape_where_it_says() {
        assert_eq!(find_shape(640.0), FindShape::Words);
        assert_eq!(find_shape(639.0), FindShape::Signs);
        assert_eq!(find_shape(360.0), FindShape::Signs);
        assert_eq!(find_shape(359.0), FindShape::TwoRows);
        assert!(!rows_are_stacked(480.0));
        assert!(rows_are_stacked(479.0));
    }

    #[test]
    fn the_labels_and_the_question_change_where_it_says() {
        assert!(has_label_words(640.0));
        assert!(!has_label_words(639.0));
        assert!(is_low(479.0));
        assert!(!is_low(480.0));
    }

    #[test]
    fn the_smallest_window_is_wider_at_a_large_text_size() {
        assert_eq!(min_window(1.0), (600.0, 360.0));
        assert_eq!(min_window(1.5), (600.0, 360.0));
        assert_eq!(min_window(2.0), (800.0, 360.0));
    }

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
}
