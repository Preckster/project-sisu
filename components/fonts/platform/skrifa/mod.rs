// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A font backend that reads fonts with Skrifa instead of FreeType, on Linux.
//!
//! It is compiled only with the Cargo feature `skrifa_backend`, which `servo` and `servoshell`
//! turn on by default since step 3 (the feature `freetype_backend` chooses FreeType again). It
//! answers the questions that `servo-fonts` asks of a platform font (glyph numbers, advances,
//! ink boxes, line measurements, tables) from the tables of the font, and stays within the
//! limits that `preck/fonts-check` sets (step 1 of `docs/design/fonts-skrifa.md`). It does not
//! draw: WebRender still draws every glyph, with FreeType, until step 4 of the plan.
//!
//! The list of fonts on the machine (Fontconfig) is the FreeType backend's `font_list`, which
//! this backend shares.

mod bitmap;
pub mod font;
