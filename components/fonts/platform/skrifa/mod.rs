// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The font backend: it reads fonts with Skrifa, on Linux, Android, FreeBSD and OpenHarmony
//! (Windows and macOS read them with the system's own libraries).
//!
//! It replaced Servo's FreeType backend (steps 1 to 6 of `docs/design/fonts-skrifa.md`). It
//! answers the questions that `servo-fonts` asks of a platform font (glyph numbers, advances,
//! ink boxes, line measurements, tables) from the tables of the font, and stays within the
//! limits that `preck/fonts-check` sets. It does not draw: WebRender draws every glyph, with its
//! own Skrifa rasteriser.
//!
//! The list of fonts on the machine (Fontconfig, Android's font files, OpenHarmony's font
//! service) is in `platform/freetype/`, whose name is left from the FreeType backend.

mod bitmap;
pub mod font;
