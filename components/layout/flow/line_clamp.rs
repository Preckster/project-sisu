// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `-webkit-line-clamp`: a block formatting context that is clamped counts the line boxes of
//! its blocks in tree order. When there are more than it asks for, it is laid out a second
//! time: the last line that is kept ends in an ellipsis, and the lines and boxes after it
//! take no space and are not put into the fragment tree. They stay in the DOM, so they are
//! still in the accessibility tree.
//!
//! <https://drafts.csswg.org/css-overflow-4/#webkit-line-clamp>

use app_units::Au;
use style::Zero;

/// What becomes of the next line box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LineFate {
    Kept,
    /// The last line before the clamp point, which gets the ellipsis.
    Ellipsized,
    Hidden,
}

/// The state of a clamped block formatting context during its layout.
#[derive(Clone)]
pub(crate) struct LineClamp {
    max_lines: u32,
    lines_seen: u32,
    /// Whether this layout cuts the content off. The first one only counts the lines.
    clamping: bool,
    /// The lowest block end of a float on a line box. The layout that counts the lines
    /// finds it where the float is when nothing is hidden, which counts in the scrollable
    /// height also when the line of the float is hidden.
    inline_floats_end: Au,
}

impl LineClamp {
    pub(crate) fn counting(max_lines: u32) -> Self {
        Self {
            max_lines,
            lines_seen: 0,
            clamping: false,
            inline_floats_end: Au::zero(),
        }
    }

    pub(crate) fn clamping(max_lines: u32) -> Self {
        Self {
            clamping: true,
            ..Self::counting(max_lines)
        }
    }

    /// Count a line box and say what becomes of it.
    pub(crate) fn count_line(&mut self) -> LineFate {
        self.lines_seen = self.lines_seen.saturating_add(1);
        if !self.clamping || self.lines_seen < self.max_lines {
            LineFate::Kept
        } else if self.lines_seen == self.max_lines {
            LineFate::Ellipsized
        } else {
            LineFate::Hidden
        }
    }

    /// Whether all content from here on is hidden.
    pub(crate) fn is_past_clamp_point(&self) -> bool {
        self.clamping && self.lines_seen >= self.max_lines
    }

    /// Take note of a float on a line box, which ends at `block_end`.
    pub(crate) fn add_inline_float(&mut self, block_end: Au) {
        self.inline_floats_end = self.inline_floats_end.max(block_end);
    }

    pub(crate) fn inline_floats_end(&self) -> Au {
        self.inline_floats_end
    }

    /// Whether there were more lines than the box may show.
    pub(crate) fn has_too_many_lines(&self) -> bool {
        self.lines_seen > self.max_lines
    }
}
