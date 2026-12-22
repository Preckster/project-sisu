// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The row of tabs as the title bar (rule TB1 of `docs/design/ux/tabs.md`,
//! `docs/design/ux/title-bar.md`): the window's three buttons, how much of the row they take,
//! and what is at each point of the window.
//!
//! The window has no system title bar. On Windows the answer of [`Bar::hit`] is what Windows is
//! told (`frame.rs`); on Linux Iced's own means do the dragging and resizing (`app/chrome.rs`).
//! Nothing here knows about either, so the tests need neither.

use crate::{look, strings};

/// One of the three buttons of the window, from left to right.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum WindowButton {
    Minimise,
    Maximise,
    Close,
}

impl WindowButton {
    pub const ALL: [WindowButton; 3] = [
        WindowButton::Minimise,
        WindowButton::Maximise,
        WindowButton::Close,
    ];

    /// The name that Windows gives the button.
    pub fn name(self, maximised: bool) -> &'static str {
        match self {
            WindowButton::Minimise => strings::MINIMIZE,
            WindowButton::Maximise if maximised => strings::RESTORE,
            WindowButton::Maximise => strings::MAXIMIZE,
            WindowButton::Close => strings::CLOSE_WINDOW,
        }
    }
}

/// The room that the three buttons take at the right of the row, with the space before them.
pub const BUTTONS_ROOM: f32 = look::WINDOW_BUTTONS_BEFORE +
    3.0 * look::WINDOW_BUTTON +
    2.0 * look::WINDOW_BUTTON_GAP;

/// How high the cell of a tab is: the tab and the room for its ring.
const CELL: f32 = look::TAB_HEIGHT + 2.0 * look::RING_WIDTH;

/// How high the band of the row is, from the top edge of the window.
pub const BAND: f32 = CELL + 2.0 * look::STRIP_PADDING;

/// How far from an edge of the window a drag resizes it: the space above the tabs, so that no
/// part of a tab is taken for an edge.
pub const EDGE: f32 = look::STRIP_PADDING;

/// An edge or a corner that resizes the window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// What is at a point of the window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hit {
    Resize(Side),
    Button(WindowButton),
    /// A tab, or the button that opens one: the program's own, never the title bar.
    Tabs,
    /// The empty part of the row: it drags the window.
    Caption,
    /// Below the row.
    Page,
}

/// The window as far as its title bar goes, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub width: f32,
    pub height: f32,
    /// Where the tabs and the button after them end, from the left edge of the window.
    pub tabs_end: f32,
    pub maximised: bool,
}

impl Bar {
    pub fn hit(&self, x: f32, y: f32) -> Hit {
        // A maximised window cannot be resized by its edges.
        if !self.maximised {
            let left = x < EDGE;
            let right = x >= self.width - EDGE;
            let top = y < EDGE;
            let bottom = y >= self.height - EDGE;
            let side = match (left, right, top, bottom) {
                (true, _, true, _) => Some(Side::TopLeft),
                (_, true, true, _) => Some(Side::TopRight),
                (true, _, _, true) => Some(Side::BottomLeft),
                (_, true, _, true) => Some(Side::BottomRight),
                (true, ..) => Some(Side::Left),
                (_, true, ..) => Some(Side::Right),
                (_, _, true, _) => Some(Side::Top),
                (_, _, _, true) => Some(Side::Bottom),
                _ => None,
            };
            if let Some(side) = side {
                return Hit::Resize(side);
            }
        }
        if y >= BAND {
            return Hit::Page;
        }
        // Each button answers for the whole height of the band, and the last one also for the
        // space after it, so that the corner of a maximised window closes it.
        let close = self.width - look::GAP - look::WINDOW_BUTTON;
        let step = look::WINDOW_BUTTON + look::WINDOW_BUTTON_GAP;
        if x >= close {
            return Hit::Button(WindowButton::Close);
        }
        if x >= close - step {
            return Hit::Button(WindowButton::Maximise);
        }
        if x >= close - 2.0 * step {
            return Hit::Button(WindowButton::Minimise);
        }
        let top = (BAND - CELL) / 2.0;
        if x >= look::GAP && x < self.tabs_end && y >= top && y < top + CELL {
            return Hit::Tabs;
        }
        Hit::Caption
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(maximised: bool) -> Bar {
        Bar {
            width: 1000.0,
            height: 700.0,
            tabs_end: 500.0,
            maximised,
        }
    }

    #[test]
    fn a_tab_never_counts_as_title_bar() {
        for maximised in [false, true] {
            let bar = bar(maximised);
            let top = (BAND - CELL) / 2.0;
            for x in [look::GAP, 100.0, 499.0] {
                for y in [top, BAND / 2.0, top + CELL - 0.5] {
                    assert_eq!(bar.hit(x, y), Hit::Tabs, "{x} {y}");
                }
            }
        }
    }

    #[test]
    fn the_empty_part_of_the_row_drags_the_window() {
        let bar = bar(false);
        assert_eq!(bar.hit(500.0, 20.0), Hit::Caption);
        assert_eq!(bar.hit(800.0, 20.0), Hit::Caption);
        assert_eq!(bar.hit(100.0, BAND - 1.0), Hit::Caption);
        assert_eq!(bar.hit(800.0, BAND), Hit::Page);
    }

    #[test]
    fn the_buttons_are_where_they_are_drawn() {
        let bar = bar(false);
        // Close from 962 to 994, maximise from 928, minimise from 894.
        assert_eq!(bar.hit(893.0, 20.0), Hit::Caption);
        assert_eq!(bar.hit(894.0, 20.0), Hit::Button(WindowButton::Minimise));
        assert_eq!(bar.hit(928.0, 20.0), Hit::Button(WindowButton::Maximise));
        assert_eq!(bar.hit(962.0, 20.0), Hit::Button(WindowButton::Close));
        assert_eq!(bar.hit(995.0, 20.0), Hit::Button(WindowButton::Close));
        assert_eq!(BUTTONS_ROOM, 108.0);
    }

    #[test]
    fn the_edges_resize_a_window_that_is_not_maximised() {
        let free = bar(false);
        assert_eq!(free.hit(1.0, 1.0), Hit::Resize(Side::TopLeft));
        assert_eq!(free.hit(999.0, 1.0), Hit::Resize(Side::TopRight));
        assert_eq!(free.hit(1.0, 699.0), Hit::Resize(Side::BottomLeft));
        assert_eq!(free.hit(999.0, 699.0), Hit::Resize(Side::BottomRight));
        assert_eq!(free.hit(1.0, 300.0), Hit::Resize(Side::Left));
        assert_eq!(free.hit(999.0, 300.0), Hit::Resize(Side::Right));
        assert_eq!(free.hit(300.0, 1.0), Hit::Resize(Side::Top));
        assert_eq!(free.hit(300.0, 699.0), Hit::Resize(Side::Bottom));
        let full = bar(true);
        assert_eq!(full.hit(999.0, 0.0), Hit::Button(WindowButton::Close));
        assert_eq!(full.hit(300.0, 0.0), Hit::Caption);
        assert_eq!(full.hit(1.0, 300.0), Hit::Page);
    }

    #[test]
    fn the_buttons_have_the_names_of_windows() {
        let names = |maximised| WindowButton::ALL.map(|button| button.name(maximised));
        assert_eq!(names(false), ["Minimize", "Maximize", "Close"]);
        assert_eq!(names(true), ["Minimize", "Restore", "Close"]);
    }
}
