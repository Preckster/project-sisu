// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What Skrifa says about a font, in pixels at a size.
//!
//! Each method answers one question that the font backend of `servo-fonts` answers
//! (`glyph_index`, `glyph_h_advance`, `typographic_bounds`, `metrics`), from the font's tables,
//! with no hinting. The units are the backend's: pixels, with the y axis pointing up, and a
//! glyph's identifier is its index in the font.
//!
//! This is not the backend. It is what the backend has to agree with, written so that the
//! test can say by how much the two differ (the backend takes its numbers from the same
//! tables and scales them as FreeType did).

use std::sync::Arc;

use skrifa::GlyphId;
use skrifa::font::Blob;

/// A box in pixels: `x` and `y` are the left and bottom edges, relative to the glyph's origin,
/// with the y axis pointing up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The font-wide measurements that `PlatformFont::metrics()` of the FreeType backend computes
/// from the horizontal header, the `OS/2` table and the `post` table, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineMetrics {
    /// The em size: the number of pixels one em takes.
    pub em_size: f64,
    /// Distance from the baseline to the top of the line, from `hhea`. Positive.
    pub ascent: f64,
    /// Distance from the baseline to the bottom of the line, from `hhea`. Positive.
    pub descent: f64,
    /// Distance between two baselines: ascent, descent and the line gap of `hhea`.
    pub line_height: f64,
    /// The widest advance, from `hhea`.
    pub max_advance: Option<f64>,
    /// Height of a lowercase x, from `OS/2`.
    pub x_height: Option<f64>,
    /// The centre of the underline's stem, a signed distance from the baseline, positive up.
    /// Skrifa reports the top edge of the stem; this is that less half the thickness, which is
    /// the position that FreeType reports.
    pub underline_position: Option<f64>,
    /// The `post` table's underline thickness.
    pub underline_thickness: Option<f64>,
}

/// One font, read by Skrifa.
pub struct Reader {
    font: skrifa::Font,
}

impl Reader {
    /// Reads the font at `index` of `bytes` (0 for a font that is not in a collection), at its
    /// default location in the design space.
    pub fn new(bytes: Vec<u8>, index: u32) -> Option<Reader> {
        let font = skrifa::Font::new(Blob::Shared(Arc::new(bytes)), index)?;
        Some(Reader { font })
    }

    /// The glyph for a character, or `None` if the font has none. The glyph with index 0, the
    /// one the font draws for what it does not have, counts as none, as it does for FreeType.
    pub fn glyph_index(&self, character: char) -> Option<u32> {
        self.font
            .charmap()
            .map_unicode(character)
            .map(|glyph| glyph.to_u32())
            .filter(|glyph| *glyph != 0)
    }

    /// The advance width of a glyph in pixels at `size` pixels per em, not rounded. (The FreeType
    /// backend rounds it to whole pixels when it hints; see the test.)
    pub fn h_advance(&self, glyph: u32, size: f64) -> f64 {
        let units = self
            .font
            .glyph_metrics()
            .h_advance_exact(GlyphId::new(glyph))
            .to_f64();
        units * self.scale(size)
    }

    /// Where the ink of a glyph sits, in pixels at `size` pixels per em, not rounded. `None` if
    /// the font cannot say.
    pub fn bounds(&self, glyph: u32, size: f64) -> Option<Bounds> {
        let extents = self.font.glyph_metrics().extents(GlyphId::new(glyph))?;
        let scale = self.scale(size);
        let (x_bearing, y_bearing) = (extents.x_bearing as f64, extents.y_bearing as f64);
        let (width, height) = (extents.width as f64, extents.height as f64);
        Some(Bounds {
            x: x_bearing * scale,
            // `y_bearing` is the top edge and the height goes downwards.
            y: (y_bearing - height) * scale,
            width: width * scale,
            height: height * scale,
        })
    }

    /// The font-wide measurements at `size` pixels per em, not rounded.
    pub fn metrics(&self, size: f64) -> LineMetrics {
        let scale = self.scale(size);
        let metrics = self.font.metrics();
        let (ascender, descender, line_gap) = metrics.hhea_line.map_or((0.0, 0.0, 0.0), |line| {
            (
                line.ascender.to_f64(),
                line.descender.to_f64(),
                line.line_gap.to_f64(),
            )
        });
        let underline = self.font.style_metrics().underline;
        LineMetrics {
            em_size: size,
            ascent: ascender * scale,
            descent: -descender * scale,
            line_height: (ascender - descender + line_gap) * scale,
            max_advance: metrics
                .max_h_advance
                .map(|advance| advance.to_f64() * scale),
            x_height: metrics.x_height.map(|height| height.to_f64() * scale),
            underline_position: underline
                .map(|line| (line.position.to_f64() - line.thickness.to_f64() / 2.0) * scale),
            underline_thickness: underline.map(|line| line.thickness.to_f64() * scale),
        }
    }

    /// Pixels per font unit at `size` pixels per em.
    fn scale(&self, size: f64) -> f64 {
        size / self.font.units_per_em() as f64
    }
}
