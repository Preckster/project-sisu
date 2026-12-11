// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sizes of the window, in one place, and the colour of the focus ring. The other colours are
//! Iced's light theme, chosen in `app.rs`; there is no dark theme yet.

/// The smallest height of a control that can be pressed, in logical pixels. WCAG 2.2 asks for
/// 24 at least; 32 is easier to hit.
pub const TARGET: f32 = 32.0;

/// The space between controls, and round the window.
pub const GAP: f32 = 6.0;

/// The space inside a panel.
pub const PANEL_PADDING: f32 = 8.0;

/// The size of the text in the toolbar, and of the text in the tab and the status panel.
pub const TEXT: f32 = 16.0;
pub const SMALL_TEXT: f32 = 13.0;

/// The height that the tab row, the toolbar and the padding take from the window, used only to
/// guess the size of the page before the window has reported the real one.
pub const CHROME_HEIGHT: u32 = 116;

/// The pages of the window itself (`start_view.rs`): the width of their text column, the space
/// round it, and the size of a heading.
pub const PAGE_COLUMN: f32 = 640.0;
pub const PAGE_PADDING: f32 = 32.0;
pub const HEADING: f32 = 26.0;

/// The ring that shows which control has the keyboard: its width and the roundness of its
/// corners, in logical pixels. It is drawn on every control, in a space that every control has
/// round it all the time, so that nothing moves when it appears. The stops of the window's own
/// pages have it too.
pub const RING_WIDTH: f32 = 2.0;
pub const RING_RADIUS: f32 = 4.0;

/// The colour of the ring, as red, green and blue. It is dark enough to be seen against the
/// window's light background and against a white page, at more than 3 to 1, which WCAG 2.2 asks
/// of the outline of a control (success criterion 1.4.11).
pub const RING_COLOUR: [u8; 3] = [0x0B, 0x57, 0xD0];

/// The clear space between a control and its ring, so that the ring stands out from a control
/// that is itself dark or coloured, as the buttons are.
pub const RING_GAP: f32 = 2.0;
