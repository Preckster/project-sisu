// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The measuring stick for replacing FreeType with Skrifa (`docs/design/fonts-skrifa.md`).
//!
//! Two things live here:
//!
//! * [`reader`]: what Skrifa says about a font, in pixels at a size, in the same terms as the
//!   FreeType backend of `servo-fonts` (`components/fonts/platform/freetype/font.rs`). The
//!   integration test `tests/freetype_vs_skrifa.rs` sets the two side by side.
//! * [`png`]: a comparison of two screenshots, pixel by pixel, for the page-level check.

pub mod png;
pub mod reader;
