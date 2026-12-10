// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fonts of bitmaps (colour emoji) for the Skrifa backend: step 2 of
//! `docs/design/fonts-skrifa.md`.
//!
//! The FreeType backend treats a font whose glyphs are bitmaps like this (and this file does
//! the same, from the same tables):
//!
//! * FreeType does not see outlines in a font with a `CBLC` or `CBDT` table, and does not
//!   scale a font with `sbix`. Such a font is not scalable: it has a list of strikes (one size
//!   each), and the size asked for picks one of them. The size the font is then at is the
//!   strike's, not the size asked for ([`BitmapFont::select_strike`]).
//! * Everything the strike states is in the pixels of the strike. The advance of a glyph is
//!   scaled by the size asked for over the size of the strike, and so are the measurements
//!   of the whole font if the font has colour (`FontMetrics`, `metrics` in `font.rs`): such a
//!   font is "treated as scalable for metrics", as Gecko does (bug 1267909 of Mozilla).
//! * The advance is the strike's own for `CBDT`, and for `sbix` the advance of `hmtx`, scaled
//!   to the strike's size and cut to whole pixels. A glyph that the strike has no image for is
//!   an empty glyph with the advance of `hmtx`.
//!
//! Not done: a font that has outlines and also strikes without colour (`EBLC` with `glyf`, as
//! some Chinese fonts have), where FreeType uses the strike if the size asked for is exactly its
//! own. Such a font is read through its outlines, as before.

use app_units::Au;
use euclid::default::{Point2D, Rect, Size2D};
use read_fonts::types::{GlyphId, Tag};
use read_fonts::{FontRef, TableProvider};
use skrifa::bitmap::{BitmapFormat, BitmapStrikes};

use super::font::{div_fix, mul_fix};

/// Which table the strikes are in. FreeType prefers `CBLC` to `EBLC` to `sbix` when a font has
/// more than one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
    Cblc,
    Eblc,
    Sbix,
}

/// A strike of the font: a size, and where to find it.
#[derive(Clone, Copy, Debug)]
struct Strike {
    /// The position in the strike's table, which is not the position in the list of usable
    /// strikes if the table has strikes that FreeType does not list.
    index: usize,
    x_ppem: u16,
    y_ppem: u16,
}

/// What FreeType says about a strike, in 1/64 of a pixel where it is a length (`FT_Size_Metrics`).
#[derive(Clone, Copy, Debug)]
struct StrikeMetrics {
    ascender: i64,
    descender: i64,
    height: i64,
    max_advance: i64,
    /// The scale (16.16) of the font's units to 1/64 of a pixel of this strike, which scales
    /// the advances of `hmtx`.
    x_scale: i64,
}

/// What FreeType makes of the image of a glyph in a strike, in pixels.
#[derive(Clone, Copy, Debug)]
struct Image {
    width: i64,
    height: i64,
    bearing_x: i64,
    bearing_y: i64,
    /// The advance that the strike states. `None` for `sbix`, which has none.
    advance: Option<i64>,
}

/// The measurements of a whole font that `PlatformFont::metrics` takes from FreeType's size.
#[derive(Clone, Copy, Debug)]
pub(super) struct LineMetrics {
    pub max_advance: f64,
    pub max_ascent: f64,
    pub max_descent: f64,
    pub line_height: f64,
    /// The size of the em in pixels.
    pub em_height: f64,
    /// Pixels per font unit; 0 if the font has no `head` table.
    pub y_scale: f64,
    pub underline_size: f64,
    pub underline_offset: f64,
}

/// A font that FreeType does not scale: it has strikes and no usable outlines.
#[derive(Debug)]
pub(super) struct BitmapFont {
    table: Table,
    /// The strikes FreeType lists (`available_sizes`), in the order of the table.
    strikes: Vec<Strike>,
    /// `FT_FACE_FLAG_COLOR`: `CBLC` and `sbix` hold colour bitmaps.
    color: bool,
    /// The font has outlines that FreeType sees: `glyf` or `CFF`, and no `CBLC` or `CBDT`.
    /// FreeType fills the face's underline from `post` only then.
    has_outlines: bool,
    /// `FT_HAS_SBIX`: outlines, and bitmaps from `sbix`.
    sbix_with_outlines: bool,
}

/// A strike that was chosen for the size asked for.
#[derive(Clone, Copy, Debug)]
pub(super) struct Selected {
    strike: Strike,
    /// The size of the strike (`actual_face_size` in the FreeType backend).
    pub size: Au,
}

impl BitmapFont {
    /// `Some` if FreeType would not scale this font and would pick a strike of it.
    pub(super) fn new(font: &FontRef) -> Option<BitmapFont> {
        let has = |tag: &[u8; 4]| font.table_data(Tag::new(tag)).is_some();
        let has_cbdt_or_cblc = has(b"CBLC") || has(b"CBDT");
        // "Ignore outlines for CBLC/CBDT fonts" (`sfnt_load_face`, FreeType).
        let has_outlines = (has(b"glyf") || has(b"CFF ") || has(b"CFF2")) && !has_cbdt_or_cblc;
        let has_sbix = has(b"sbix");

        let table = if has(b"CBLC") {
            Table::Cblc
        } else if has(b"EBLC") {
            Table::Eblc
        } else if has_sbix {
            Table::Sbix
        } else {
            return None;
        };

        let strikes: Vec<Strike> = match table {
            Table::Cblc => {
                // The strikes are of no use without the table that holds their images.
                font.cbdt().ok()?;
                font.cblc()
                    .ok()?
                    .bitmap_sizes()
                    .iter()
                    .enumerate()
                    .map(|(index, size)| Strike {
                        index,
                        x_ppem: u16::from(size.ppem_x()),
                        y_ppem: u16::from(size.ppem_y()),
                    })
                    .collect()
            },
            Table::Eblc => {
                font.ebdt().ok()?;
                font.eblc()
                    .ok()?
                    .bitmap_sizes()
                    .iter()
                    .enumerate()
                    .map(|(index, size)| Strike {
                        index,
                        x_ppem: u16::from(size.ppem_x()),
                        y_ppem: u16::from(size.ppem_y()),
                    })
                    .collect()
            },
            Table::Sbix => {
                let sbix = font.sbix().ok()?;
                let strikes = sbix.strikes();
                (0..strikes.len())
                    .filter_map(|index| {
                        let ppem = strikes.get(index).ok()?.ppem();
                        Some(Strike {
                            index,
                            x_ppem: ppem,
                            y_ppem: ppem,
                        })
                    })
                    .collect()
            },
        };
        // "Only use strikes with valid PPEM values" (`sfnt_load_face`).
        let strikes: Vec<Strike> = strikes
            .into_iter()
            .filter(|strike| strike.x_ppem != 0 && strike.y_ppem != 0)
            .collect();
        if strikes.is_empty() {
            return None;
        }

        // FreeType scales a font with outlines and no `sbix`. A font that is scalable and has
        // strikes (`EBLC` with `glyf`) is not read here.
        if has_outlines && !has_sbix {
            return None;
        }

        Some(BitmapFont {
            table,
            strikes,
            color: table != Table::Eblc,
            has_outlines,
            sbix_with_outlines: has_outlines && has_sbix,
        })
    }

    /// The strike that `FreeTypeFace::set_size` of the FreeType backend picks: the strike whose
    /// size is the closest to the size asked for, and a larger one before a smaller one.
    ///
    /// This is that function, line for line (it is not `BitmapStrikes::glyph_for_size`, which
    /// prefers differently when two strikes are the same distance away, and depends on the
    /// order of the strikes in a different way).
    pub(super) fn select_strike(&self, requested: Au) -> Selected {
        let requested = (requested.to_f64_px() * 64.0) as i64;
        let size_of = |strike: &Strike| i64::from(strike.y_ppem) << 6;

        let mut best = self.strikes[0];
        let mut best_distance = size_of(&best) - requested;
        for strike in &self.strikes[1..] {
            // Positive if the strike is larger than the size asked for, negative if it is
            // smaller. A larger strike replaces a smaller one that was found; otherwise the
            // closer one wins.
            let distance = size_of(strike) - requested;
            if (best_distance < 0 && distance >= best_distance) || distance.abs() <= best_distance {
                best_distance = distance;
                best = *strike;
            }
        }
        Selected {
            strike: best,
            size: Au::from_f64_px(size_of(&best) as f64 / 64.0),
        }
    }

    /// FreeType's `tt_face_load_strike_metrics`.
    fn strike_metrics(&self, font: &FontRef, strike: &Strike) -> Option<StrikeMetrics> {
        let units_per_em = i64::from(font.head().ok()?.units_per_em());
        let x_ppem = i64::from(strike.x_ppem);
        let y_ppem = i64::from(strike.y_ppem);
        let x_scale = div_fix(x_ppem * 64, units_per_em);

        match self.table {
            Table::Cblc | Table::Eblc => {
                let sizes = if self.table == Table::Cblc {
                    font.cblc().ok()?.bitmap_sizes()
                } else {
                    font.eblc().ok()?.bitmap_sizes()
                };
                let line = sizes.get(strike.index)?.hori();

                let mut ascender = i64::from(line.ascender()) * 64;
                let mut descender = i64::from(line.descender()) * 64;
                let max_before_baseline = i64::from(line.max_before_bl());
                let min_after_baseline = i64::from(line.min_after_bl());

                // The wording of the specification is fuzzy, and many fonts have wrong values:
                // FreeType repairs them like this.
                if descender > 0 {
                    if min_after_baseline < 0 {
                        descender = -descender;
                    }
                } else if descender == 0 && ascender == 0 {
                    if max_before_baseline != 0 || min_after_baseline != 0 {
                        ascender = max_before_baseline * 64;
                        descender = min_after_baseline * 64;
                    } else {
                        ascender = y_ppem * 64;
                        descender = 0;
                    }
                }

                let mut height = ascender - descender;
                if height == 0 {
                    height = y_ppem * 64;
                    descender = ascender - height;
                }
                let max_advance = (i64::from(line.min_origin_sb()) +
                    i64::from(line.width_max()) +
                    i64::from(line.min_advance_sb())) *
                    64;
                Some(StrikeMetrics {
                    ascender,
                    descender,
                    height,
                    max_advance,
                    x_scale,
                })
            },
            Table::Sbix => {
                let hhea = font.hhea().ok()?;
                let scale = div_fix(y_ppem * 64, units_per_em);
                let ascender = i64::from(hhea.ascender().to_i16());
                let descender = i64::from(hhea.descender().to_i16());
                let line_gap = i64::from(hhea.line_gap().to_i16());
                Some(StrikeMetrics {
                    ascender: mul_fix(ascender, scale),
                    descender: mul_fix(descender, scale),
                    height: mul_fix(ascender - descender + line_gap, scale),
                    max_advance: mul_fix(i64::from(hhea.advance_width_max().to_u16()), scale),
                    x_scale: scale,
                })
            },
        }
    }

    /// The image of a glyph in a strike, as FreeType loads it. `None` if the strike has none
    /// (FreeType's `Missing_Bitmap`) or it is of a kind that cannot be read.
    fn image(&self, font: &FontRef, strike: &Strike, glyph: GlyphId) -> Option<Image> {
        let format = match self.table {
            Table::Cblc => BitmapFormat::Cbdt,
            Table::Eblc => BitmapFormat::Ebdt,
            Table::Sbix => BitmapFormat::Sbix,
        };
        let strikes = BitmapStrikes::with_format(font, format)?;
        let bitmap = strikes.get(strike.index)?.get(glyph)?;
        let (width, height) = (i64::from(bitmap.width), i64::from(bitmap.height));
        let bearing_x = bitmap.inner_bearing_x as i64;
        let bearing_y = match self.table {
            Table::Sbix => {
                // `(FT_Short)( originOffsetY + height )`
                i64::from((bitmap.inner_bearing_y as i64 + height) as i16)
            },
            _ => bitmap.inner_bearing_y as i64,
        };
        Some(Image {
            width,
            height,
            bearing_x,
            bearing_y,
            advance: bitmap.advance.map(|advance| advance as i64),
        })
    }

    /// The advance of a glyph in 1/64 of a pixel of its strike, before it is scaled to the size
    /// asked for. `None` if FreeType fails to load the glyph. With `synthetic_bold`, what
    /// `FT_GlyphSlot_Embolden` adds.
    fn advance(
        &self,
        font: &FontRef,
        selected: &Selected,
        glyph: GlyphId,
        synthetic_bold: bool,
    ) -> Option<i64> {
        let strike = &selected.strike;
        let metrics = self.strike_metrics(font, strike)?;
        let hmtx_advance = font
            .hmtx()
            .ok()
            .and_then(|hmtx| hmtx.advance(glyph))
            .map(i64::from);

        let Some(image) = self.image(font, strike, glyph) else {
            // The strike has no image of the glyph, and the font has no outlines either:
            // FreeType makes an empty glyph, with the advance of `hmtx`.
            return Some(mul_fix(hmtx_advance?, metrics.x_scale));
        };

        let mut advance = match image.advance {
            Some(advance) => advance * 64,
            None => {
                // `sbix`: the advance of `hmtx` at the strike's size, in whole pixels (a
                // `FT_UShort`).
                let units_per_em = i64::from(font.head().ok()?.units_per_em());
                let linear = hmtx_advance.unwrap_or(0);
                let pixels = (linear * i64::from(strike.x_ppem) / units_per_em) as u16;
                if pixels == 0 && self.sbix_with_outlines && linear != 0 {
                    mul_fix(linear, metrics.x_scale)
                } else {
                    i64::from(pixels) * 64
                }
            },
        };

        // `FT_GlyphSlot_Embolden`, which the bold of the FreeType backend falls back to for a
        // glyph that is not an outline. It widens the glyph by a twenty-fourth of the strike's
        // size (0x0AAA/1024 in 1/64 of a pixel for each pixel of it), rounded down to whole
        // pixels and at least one pixel, and adds the same to the advance. It does not touch
        // the advance of a glyph with no bitmap to widen.
        if synthetic_bold && image.width > 0 && image.height > 0 {
            let mut strength = i64::from(strike.x_ppem) * 0x0AAA / 1024;
            strength &= !63;
            if strength == 0 {
                strength = 1 << 6;
            }
            advance += strength;
        }
        Some(advance)
    }

    /// The advance of a glyph in pixels, scaled to the size asked for (what the FreeType
    /// backend's `glyph_h_advance` returns).
    pub(super) fn h_advance(
        &self,
        font: &FontRef,
        selected: Option<&Selected>,
        requested: Au,
        glyph: GlyphId,
        synthetic_bold: bool,
    ) -> Option<f64> {
        // FreeType refuses to load a glyph while no size is set.
        let selected = selected?;
        let advance = self.advance(font, selected, glyph, synthetic_bold)?;
        Some(advance as f64 / 64.0 * (requested.to_f64_px() / selected.size.to_f64_px()))
    }

    /// The ink box of a glyph in pixels of its strike: the origin (left, and the bottom edge
    /// above the baseline), then the width and height. Not scaled to the size asked for, as
    /// the FreeType backend does not scale it.
    pub(super) fn bounds(
        &self,
        font: &FontRef,
        selected: Option<&Selected>,
        glyph: GlyphId,
    ) -> Rect<f32> {
        let Some(selected) = selected else {
            return Rect::default();
        };
        let strike = &selected.strike;
        match self.image(font, strike, glyph) {
            Some(image) => Rect::new(
                Point2D::new(
                    image.bearing_x as f32,
                    (image.bearing_y - image.height) as f32,
                ),
                Size2D::new(image.width as f32, image.height as f32),
            ),
            None => {
                // An empty glyph, which has only a left side bearing, from `hmtx`.
                let Some(metrics) = self.strike_metrics(font, strike) else {
                    return Rect::default();
                };
                let Some(bearing) = font
                    .hmtx()
                    .ok()
                    .and_then(|hmtx| hmtx.side_bearing(glyph))
                    .map(i64::from)
                else {
                    return Rect::default();
                };
                Rect::new(
                    Point2D::new(
                        (mul_fix(bearing, metrics.x_scale) as f64 / 64.0) as f32,
                        0.0,
                    ),
                    Size2D::zero(),
                )
            },
        }
    }

    /// The measurements of the whole font, as `PlatformFont::metrics` of the FreeType backend
    /// makes them for a font that is not scalable.
    pub(super) fn line_metrics(
        &self,
        font: &FontRef,
        selected: Option<&Selected>,
        requested: Au,
    ) -> LineMetrics {
        let strike_metrics = selected.and_then(|selected| {
            self.strike_metrics(font, &selected.strike)
                .map(|metrics| (selected, metrics))
        });
        let Some((selected, metrics)) = strike_metrics else {
            // No size was asked for: FreeType's size is all zeros.
            return LineMetrics {
                max_advance: 0.0,
                max_ascent: 0.0,
                max_descent: 0.0,
                line_height: 0.0,
                em_height: 0.0,
                y_scale: 0.0,
                underline_size: 0.0,
                underline_offset: 0.5,
            };
        };

        let mut max_advance = metrics.max_advance as f64 / 64.0;
        let mut max_ascent = metrics.ascender as f64 / 64.0;
        let mut max_descent = -(metrics.descender as f64) / 64.0;
        let mut line_height = metrics.height as f64 / 64.0;
        let mut em_height = f64::from(selected.strike.y_ppem);
        let mut y_scale = 0.0;
        if let Ok(head) = font.head() {
            // Bug 1267909 of Mozilla: even if the font is not scalable, if it has colour
            // bitmaps it is scaled to the size asked for, and its measurements, which are in
            // the pixels of the strike, with it.
            if self.color {
                em_height = requested.to_f64_px();
                let adjust_scale = em_height / f64::from(selected.strike.y_ppem);
                max_advance *= adjust_scale;
                max_descent *= adjust_scale;
                max_ascent *= adjust_scale;
                line_height *= adjust_scale;
            }
            y_scale = em_height / f64::from(head.units_per_em());
        }

        // FreeType gives the face an underline only if it has outlines.
        let (underline_size, underline_position) = match font.post() {
            Ok(post) if self.has_outlines => {
                let thickness = i32::from(post.underline_thickness().to_i16());
                let position = i32::from(post.underline_position().to_i16()) - thickness / 2;
                (f64::from(thickness), f64::from(position))
            },
            _ => (0.0, 0.0),
        };
        LineMetrics {
            max_advance,
            max_ascent,
            max_descent,
            line_height,
            em_height,
            y_scale,
            underline_size: underline_size * y_scale,
            underline_offset: underline_position * y_scale + 0.5,
        }
    }
}
