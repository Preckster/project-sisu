// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Inter, the typeface of the window's own text (`docs/design/ux/palette.md`, "The typeface").
//!
//! The two files are part of the program (`data/fonts/`, with their licence), so the window looks
//! the same on every system and needs no font to be installed. A character that Inter does not
//! have is drawn from a font of the system. Pages are not changed: they choose their own fonts.

use iced::Font;
use iced::font::Weight;

/// The bytes of the two weights, which the window loads when it starts.
pub const REGULAR_BYTES: &[u8] = include_bytes!("../data/fonts/Inter-Regular.ttf");
pub const BOLD_BYTES: &[u8] = include_bytes!("../data/fonts/Inter-SemiBold.ttf");

/// The font of the window's text.
pub const REGULAR: Font = Font::with_name("Inter");

/// The font of headings and of what stands out: Inter's semibold.
pub const BOLD: Font = Font {
    weight: Weight::Semibold,
    ..REGULAR
};
