// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sets what the FreeType backend of `servo-fonts` says about a font beside what the Skrifa
//! backend says about the same bytes, for the fonts that the repository carries for its tests.
//!
//! This is the test of step 1 of `docs/design/fonts-skrifa.md`: the limits are cut from those of
//! `freetype_vs_skrifa.rs`, which sets FreeType beside Skrifa's own figures, to the precision of
//! the numbers themselves. A backend that stays within them returns what FreeType returns, so
//! no line of text changes width and no layout moves.
//!
//! The second test does the same for a variable font, at several places in its design space
//! (issue #103). The two backends take their variations from different places (FreeType sets
//! design coordinates on its face, the Skrifa backend builds an instance of its font), so they
//! could disagree about where a weight or a width puts a glyph; the test shows they do not.
//!
//! The last three tests set the same limits for the fonts of bitmaps in
//! `components/fonts/tests/support/bitmap-strikes` (step 2 of the plan, issue #104): colour
//! emoji, whose size FreeType does not scale but picks from the strikes of the font. Some of
//! them have several strikes whose numbers differ, so that a backend that picks another strike
//! than FreeType returns other advances.
//!
//! Only on Linux, where both backends exist. `cargo test -p preck-fonts-check -- --nocapture`
//! prints the table of the largest differences.

#![cfg(target_os = "linux")]

use app_units::Au;
use fonts::platform::freetype::font::PlatformFont as FreeType;
use fonts::platform::skrifa::font::PlatformFont as Skrifa;
use fonts::{FontData, FontIdentifier, PlatformFontMethods};
use preck_fonts_check::reader::Reader;
use skrifa::Tag;
use skrifa::font::Variation;
use uuid::Uuid;

const FONT_DIRECTORY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../components/fonts/tests/support/dejavu-fonts-ttf-2.37/ttf"
);

/// The variable font: a subset of Open Sans (SIL Open Font Licence 1.1, which sits beside it) with
/// the axes `wght` (300 to 800, default 400) and `wdth` (75 to 100, default 100).
const VARIABLE_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../components/fonts/tests/support/open-sans-variable/OpenSans-VF-subset.ttf"
);

/// The places in the design space of [`VARIABLE_FONT`] that are compared, each as the values of
/// `wght` and `wdth`, or `None` for an axis left at its default. They are the minimum, the
/// default and the maximum of each axis, the corners where both axes move, and two places
/// between the default and an end (where `avar` bends the axis and the outlines are
/// interpolated, rather than taken from a master).
const SETTINGS: &[(&str, Option<f32>, Option<f32>)] = &[
    ("defaults", None, None),
    ("wght min", Some(300.0), None),
    ("wght max", Some(800.0), None),
    ("wdth min", None, Some(75.0)),
    ("wdth max", None, Some(100.0)),
    ("wght min, wdth min", Some(300.0), Some(75.0)),
    ("wght max, wdth min", Some(800.0), Some(75.0)),
    ("wght 650, wdth 85", Some(650.0), Some(85.0)),
    ("wght 350.5, wdth 92.25", Some(350.5), Some(92.25)),
];

/// The sizes the variable font is compared at: fewer than for the five faces, to keep the table
/// short. They cover small text, a size that is not whole, and large text.
const VARIABLE_SIZES: &[f64] = &[12.5, 16.0, 48.0, 100.0];

const FONTS: &[&str] = &[
    "DejaVuSans.ttf",
    "DejaVuSans-Bold.ttf",
    "DejaVuSans-Oblique.ttf",
    "DejaVuSerif.ttf",
    "DejaVuSansMono.ttf",
];

/// Sizes in pixels. All are whole multiples of 1/60 of a pixel, which is what `Au` can hold.
const SIZES: &[f64] = &[10.0, 12.5, 16.0, 24.0, 48.0, 100.0];

const BITMAP_FONT_DIRECTORY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../components/fonts/tests/support/bitmap-strikes"
);

/// The fonts of bitmaps, and the characters looked up in each: the characters that the font
/// has, a space (which no strike has an image for), one that the font has no glyph for.
const BITMAP_FONTS: &[(&str, &[char])] = &[
    // A subset of Noto Color Emoji: `CBDT`, one strike of 109 pixels.
    (
        "NotoColorEmoji-subset.ttf",
        &[' ', '\u{2764}', '\u{1F44D}', '\u{1F600}', '\u{1F4A9}'],
    ),
    // `CBDT`, four strikes: 16, 24, 40 and 96 pixels. C is in the range of a strike's index
    // and has no image.
    ("preck-bitmap-cbdt.ttf", &[' ', 'A', 'B', 'C', 'D', 'Z']),
    // `sbix` with outlines, four strikes in the order 64, 20, 128, 32 pixels.
    ("preck-bitmap-sbix.ttf", &[' ', 'A', 'B', 'C', 'D', 'Z']),
];

/// Sizes for the fonts of bitmaps: below, at and between the strikes, and above the largest.
/// All are whole multiples of 1/60 of a pixel.
const BITMAP_SIZES: &[f64] = &[
    8.0, 10.0, 12.5, 16.0, 20.0, 24.0, 25.0, 30.0, 32.0, 40.0, 50.0, 64.0, 70.0, 96.0, 100.0,
    109.0, 128.0, 200.0,
];

/// The characters looked up: printable ASCII, Latin-1, Greek, Cyrillic, one that DejaVu has not
/// (a CJK ideograph), and a private use character that no font has.
fn characters() -> Vec<char> {
    let ranges = [
        0x20..=0x7E,
        0xA0..=0xFF,
        0x391..=0x3C9,
        0x410..=0x44F,
        0x6C34..=0x6C34,
        0xE000..=0xE000,
    ];
    ranges
        .into_iter()
        .flatten()
        .filter_map(char::from_u32)
        .collect()
}

/// What the Skrifa backend may differ by. Each is the largest difference measured, written down
/// so that a change that makes it larger is seen.
mod limits {
    /// Glyph indices: the two give the same answer for every character.
    pub const GLYPH_INDEX_MISMATCHES: usize = 0;

    /// An advance, in pixels, of a font with outlines (step 5 of the plan): FreeType's is the
    /// backend's rounded to a whole pixel, halves up, to the last bit; with synthetic bold, a
    /// multiple of 1/64 is added after the rounding in both. For a font of bitmaps the two are
    /// the same number, to the last bit.
    pub const ADVANCE: f64 = 0.0;

    /// How far apart FreeType's whole-pixel advance and the backend's advance are, in pixels:
    /// half a pixel at most, which is what rounding does (the backend's advance is a whole
    /// number of 1/64 of a pixel, so there is no 1/128 beyond it).
    pub const ADVANCE_APART: f64 = 0.5;

    /// How far the backend's advance is from the font's own figure scaled to the size, with no
    /// rounding of any kind, in pixels: the backend scales as FreeType does, with a 16.16
    /// factor, and keeps 1/64 of a pixel.
    pub const ADVANCE_FROM_FONT: f64 = 1.0 / 64.0;

    /// A font-wide measurement that is the advance of a glyph (the space, the zero, the
    /// ideograph, or the average that falls back to one), for a font with outlines, in pixels:
    /// the rounding's half pixel and what `Au`, which holds 1/60 of a pixel, takes from each.
    pub const METRICS_ADVANCE: f64 = 0.5 + 2.0 / 60.0;

    /// A side of a glyph's ink box, in pixels. FreeType's own precision is 1/64 of a pixel, and
    /// the backend scales the way FreeType does.
    pub const BOUNDS: f64 = 1.0 / 64.0;

    /// A side of a glyph's ink box in a variable font away from its default, in pixels, at the
    /// largest size tested (100 px). Where a font is moved off its default the two backends
    /// place the outline's points with different arithmetic, which has not been traced to a
    /// line of either, and the boxes differ by a few 1/64 of a pixel: 0.0006 em, or 1.3 units
    /// of this font's 2048. Measured: 2/64 at the ends of the axes, 4/64 between them. A
    /// variation that one backend ignored moves a box by whole pixels, so this still catches it.
    pub const VARIABLE_BOUNDS: f64 = 4.0 / 64.0;

    /// A font-wide measurement, in pixels. They pass through `Au`, which holds 1/60 of a pixel.
    pub const METRICS: f64 = 1.0 / 60.0;
}

#[derive(Default)]
struct Worst {
    value: f64,
    at: String,
}

impl Worst {
    fn see(&mut self, difference: f64, at: impl FnOnce() -> String) {
        if difference > self.value || self.at.is_empty() {
            self.value = difference;
            self.at = at();
        }
    }
}

#[derive(Default)]
struct Row {
    index_mismatches: usize,
    /// The advance: how far FreeType's is from the backend's advance rounded to a whole pixel
    /// (outline fonts), or from the backend's own (fonts of bitmaps).
    advance: Worst,
    advance_bold: Worst,
    /// How far apart the two advances are, unrounded (outline fonts only).
    apart: Worst,
    /// How far the backend's advance is from the font's own figure, from `Reader` (outline
    /// fonts at their default location only).
    from_font: Worst,
    /// How many glyphs have an advance that is not a whole number of pixels in the backend.
    fractional: usize,
    bounds: Worst,
    metrics: Worst,
    /// The font-wide measurements that are the advance of a glyph (the space, the zero, the
    /// ideograph) or fall back to one, for outline fonts, where they differ by what the
    /// rounding of the advance did.
    metrics_advance: Worst,
    glyphs: usize,
}

/// Reads the font with a backend, then moves it to the place in its design space that
/// `variations` name (the way `Font::new` does), if there are any.
fn load<Backend: PlatformFontMethods>(
    bytes: &[u8],
    size: f64,
    variations: &[Variation],
) -> Backend {
    let font = Backend::new_from_data(
        FontIdentifier::ArrayBuffer(Uuid::new_v4()),
        &FontData::from_vec(bytes.to_vec()),
        Some(Au::from_f64_px(size)),
    )
    .expect("a backend reads the test font");
    if variations.is_empty() {
        font
    } else {
        font.copy_with_variations(variations)
            .expect("a backend applies the variations")
    }
}

fn compare(directory: &str, file: &str, characters: &[char], size: f64, outlines: bool) -> Row {
    let bytes = std::fs::read(format!("{directory}/{file}")).expect("a test font");
    compare_bytes(file, &bytes, characters, size, &[], outlines)
}

fn compare_bytes(
    file: &str,
    bytes: &[u8],
    characters: &[char],
    size: f64,
    variations: &[Variation],
    outlines: bool,
) -> Row {
    // What the font itself says, with no rounding and no variations, for the check that the
    // backend's advance is the font's.
    let reader = (outlines && variations.is_empty())
        .then(|| Reader::new(bytes.to_vec(), 0).expect("Skrifa reads the test font"));
    let (freetype, skrifa) = (
        load::<FreeType>(bytes, size, variations),
        load::<Skrifa>(bytes, size, variations),
    );
    let (freetype_bold, skrifa_bold) = (
        load::<FreeType>(bytes, size, variations)
            .copy_with_synthetic_bold()
            .unwrap(),
        load::<Skrifa>(bytes, size, variations)
            .copy_with_synthetic_bold()
            .unwrap(),
    );

    let mut row = Row::default();
    for &character in characters {
        let (from_freetype, from_skrifa) = (
            freetype.glyph_index(character),
            skrifa.glyph_index(character),
        );
        if from_freetype != from_skrifa {
            row.index_mismatches += 1;
            println!(
                "{file}: U+{:04X} is glyph {from_freetype:?} in FreeType and {from_skrifa:?} in Skrifa",
                character as u32
            );
            continue;
        }
        let Some(glyph) = from_freetype else {
            continue;
        };
        row.glyphs += 1;
        let at = || format!("U+{:04X}", character as u32);

        let advances = (
            freetype.glyph_h_advance(glyph),
            skrifa.glyph_h_advance(glyph),
            freetype_bold.glyph_h_advance(glyph),
            skrifa_bold.glyph_h_advance(glyph),
        );
        let (Some(ft), Some(sk), Some(ft_bold), Some(sk_bold)) = advances else {
            row.advance.see(f64::INFINITY, at);
            row.advance_bold.see(f64::INFINITY, at);
            continue;
        };
        if outlines {
            // Step 5: the backend returns the font's advance, and FreeType's is that advance
            // rounded to a whole pixel (halves up), with synthetic bold's strength, which is
            // the same in both, added after the rounding. So what is measured is how far
            // FreeType's advance is from the backend's, rounded in that way: it has to be 0.
            row.advance.see((ft - (sk + 0.5).floor()).abs(), at);
            let strength = sk_bold - sk;
            row.advance_bold
                .see((ft_bold - ((sk + 0.5).floor() + strength)).abs(), at);
            // And how far the two are apart, for the table: half a pixel at most.
            row.apart.see((ft - sk).abs(), at);
            row.fractional += usize::from(sk.fract() != 0.0);
            if let Some(reader) = &reader {
                row.from_font
                    .see((sk - reader.h_advance(glyph, size)).abs(), at);
            }
        } else {
            // A font of bitmaps: the strike's own advance, which no hinting rounds.
            row.advance.see((ft - sk).abs(), at);
            row.advance_bold.see((ft_bold - sk_bold).abs(), at);
        }

        let (from_freetype, from_skrifa) = (
            freetype.typographic_bounds(glyph),
            skrifa.typographic_bounds(glyph),
        );
        for (name, ft, sk) in [
            ("x", from_freetype.origin.x, from_skrifa.origin.x),
            ("y", from_freetype.origin.y, from_skrifa.origin.y),
            ("width", from_freetype.size.width, from_skrifa.size.width),
            ("height", from_freetype.size.height, from_skrifa.size.height),
        ] {
            row.bounds.see((ft - sk).abs() as f64, || {
                format!("U+{:04X} {name}", character as u32)
            });
        }
    }

    let (from_freetype, from_skrifa) = (freetype.metrics(), skrifa.metrics());
    let mut see = |name: &str, freetype: Au, skrifa: Au| {
        let advance_based = outlines &&
            matches!(
                name,
                "average_advance" | "space_advance" | "zero_advance" | "ic_advance"
            );
        let worst = if advance_based {
            &mut row.metrics_advance
        } else {
            &mut row.metrics
        };
        worst.see((freetype - skrifa).to_f64_px().abs(), || name.to_string());
    };
    see("em_size", from_freetype.em_size, from_skrifa.em_size);
    see("ascent", from_freetype.ascent, from_skrifa.ascent);
    see("descent", from_freetype.descent, from_skrifa.descent);
    see("leading", from_freetype.leading, from_skrifa.leading);
    see(
        "line_height",
        from_freetype.line_height,
        from_skrifa.line_height,
    );
    see(
        "max_advance",
        from_freetype.max_advance,
        from_skrifa.max_advance,
    );
    see(
        "average_advance",
        from_freetype.average_advance,
        from_skrifa.average_advance,
    );
    see(
        "space_advance",
        from_freetype.space_advance,
        from_skrifa.space_advance,
    );
    see("x_height", from_freetype.x_height, from_skrifa.x_height);
    see(
        "underline_size",
        from_freetype.underline_size,
        from_skrifa.underline_size,
    );
    see(
        "underline_offset",
        from_freetype.underline_offset,
        from_skrifa.underline_offset,
    );
    see(
        "strikeout_size",
        from_freetype.strikeout_size,
        from_skrifa.strikeout_size,
    );
    see(
        "strikeout_offset",
        from_freetype.strikeout_offset,
        from_skrifa.strikeout_offset,
    );
    for (name, ft, sk) in [
        (
            "zero_advance",
            from_freetype.zero_advance,
            from_skrifa.zero_advance,
        ),
        (
            "ic_advance",
            from_freetype.ic_advance,
            from_skrifa.ic_advance,
        ),
    ] {
        match (ft, sk) {
            (Some(ft), Some(sk)) => see(name, ft, sk),
            (None, None) => {},
            // One backend has the figure and the other has not: as far apart as can be.
            _ => see(name, Au::from_px(1_000_000), Au::new(0)),
        }
    }
    row
}

/// What step 5 adds to the comparison for fonts with outlines, over all the rows of a test: the
/// advances are no longer rounded, so the two backends are no longer equal and are compared in
/// other ways.
#[derive(Default)]
struct Extra {
    apart: Worst,
    from_font: Worst,
    metrics_advance: Worst,
    fractional: usize,
    glyphs: usize,
}

impl Extra {
    fn see(&mut self, row: &Row, label: &dyn Fn(&str) -> String) {
        self.apart.see(row.apart.value, || label(&row.apart.at));
        self.from_font
            .see(row.from_font.value, || label(&row.from_font.at));
        self.metrics_advance
            .see(row.metrics_advance.value, || label(&row.metrics_advance.at));
        self.fractional += row.fractional;
        self.glyphs += row.glyphs;
    }

    fn print_and_assert(&self, with_reader: bool) {
        println!(
            "\nthe advance of FreeType (whole pixels) from the backend's (the font's): {:.4} px ({})",
            self.apart.value, self.apart.at
        );
        println!(
            "the backend's advance from the font's own figure: {:.4} px ({})",
            self.from_font.value, self.from_font.at
        );
        println!(
            "the font-wide measurements that are an advance, FreeType from the backend: {:.4} px ({})",
            self.metrics_advance.value, self.metrics_advance.at
        );
        println!(
            "glyphs whose advance is not a whole number of pixels: {} of {}",
            self.fractional, self.glyphs
        );
        assert!(
            self.apart.value <= limits::ADVANCE_APART,
            "FreeType's advance is {} px from the backend's at {}",
            self.apart.value,
            self.apart.at
        );
        if with_reader {
            assert!(
                self.from_font.value <= limits::ADVANCE_FROM_FONT,
                "an advance is {} px from the font's figure at {}",
                self.from_font.value,
                self.from_font.at
            );
        }
        assert!(
            self.metrics_advance.value <= limits::METRICS_ADVANCE,
            "a measurement that is an advance differs by {} px at {}",
            self.metrics_advance.value,
            self.metrics_advance.at
        );
        // Without this, a backend that went on rounding would pass every other check here.
        assert!(
            self.fractional * 2 > self.glyphs,
            "only {} of {} advances are not whole pixels: the backend rounds them",
            self.fractional,
            self.glyphs
        );
    }
}

/// Sets the two backends beside each other for each font at each size, prints the table, and
/// fails if any figure is further apart than its limit. Returns the number of glyphs compared
/// (so that a test of a font that found none can say so). `outlines` is false for the fonts of
/// bitmaps, whose advances are the strikes' and never rounded.
fn check(directory: &str, fonts: &[(&str, Vec<char>)], sizes: &[f64], outlines: bool) -> usize {
    let mut compared = 0;
    let mut extra = Extra::default();
    let mut worst_advance = Worst::default();
    let mut worst_advance_bold = Worst::default();
    let mut worst_bounds = Worst::default();
    let mut worst_metrics = Worst::default();
    let mut mismatches = 0;
    println!(
        "{:<22} {:>5} {:>6} {:>9} {:>9} {:>9} {:>9}",
        "font", "px", "glyphs", "advance", "bold", "bounds", "metrics"
    );
    for (file, characters) in fonts {
        for &size in sizes {
            let row = compare(directory, file, characters, size, outlines);
            compared += row.glyphs;
            println!(
                "{file:<22} {size:>5} {:>6} {:>9.4} {:>9.4} {:>9.4} {:>9.4}",
                row.glyphs,
                row.advance.value,
                row.advance_bold.value,
                row.bounds.value,
                row.metrics.value
            );
            mismatches += row.index_mismatches;
            let label = |at: &str| format!("{file} at {size} px, {at}");
            extra.see(&row, &label);
            worst_advance.see(row.advance.value, || label(&row.advance.at));
            worst_advance_bold.see(row.advance_bold.value, || label(&row.advance_bold.at));
            worst_bounds.see(row.bounds.value, || label(&row.bounds.at));
            worst_metrics.see(row.metrics.value, || label(&row.metrics.at));
        }
    }
    println!(
        "\nlargest difference in an advance: {:.4} px ({})",
        worst_advance.value, worst_advance.at
    );
    println!(
        "the same with synthetic bold: {:.4} px ({})",
        worst_advance_bold.value, worst_advance_bold.at
    );
    println!(
        "largest difference in a side of an ink box: {:.4} px ({})",
        worst_bounds.value, worst_bounds.at
    );
    println!(
        "largest difference in a font-wide measurement: {:.4} px ({})",
        worst_metrics.value, worst_metrics.at
    );

    assert_eq!(mismatches, limits::GLYPH_INDEX_MISMATCHES);
    assert!(
        worst_advance.value <= limits::ADVANCE,
        "advances differ by {} px at {}",
        worst_advance.value,
        worst_advance.at
    );
    assert!(
        worst_advance_bold.value <= limits::ADVANCE,
        "advances with synthetic bold differ by {} px at {}",
        worst_advance_bold.value,
        worst_advance_bold.at
    );
    assert!(
        worst_bounds.value <= limits::BOUNDS,
        "ink boxes differ by {} px at {}",
        worst_bounds.value,
        worst_bounds.at
    );
    assert!(
        worst_metrics.value <= limits::METRICS,
        "font measurements differ by {} px at {}",
        worst_metrics.value,
        worst_metrics.at
    );
    if outlines {
        extra.print_and_assert(true);
    }
    compared
}

#[test]
fn freetype_and_the_skrifa_backend_agree_on_the_test_fonts() {
    let fonts: Vec<_> = FONTS.iter().map(|file| (*file, characters())).collect();
    check(FONT_DIRECTORY, &fonts, SIZES, true);
}

fn variations(wght: Option<f32>, wdth: Option<f32>) -> Vec<Variation> {
    [(b"wght", wght), (b"wdth", wdth)]
        .into_iter()
        .filter_map(|(tag, value)| {
            value.map(|value| Variation {
                tag: Tag::new(tag),
                value,
            })
        })
        .collect()
}

/// The width of a line of text in pixels, from the advances the backend gives.
fn text_width<Backend: PlatformFontMethods>(font: &Backend, text: &str) -> f64 {
    text.chars()
        .filter_map(|character| font.glyph_index(character))
        .map(|glyph| font.glyph_h_advance(glyph).expect("an advance"))
        .sum()
}

#[test]
fn freetype_and_the_skrifa_backend_agree_on_a_variable_font_at_several_settings() {
    const TEXT: &str = "Hamburgefonstiv 0123456789";
    let bytes = std::fs::read(VARIABLE_FONT).expect("the variable test font");

    let mut extra = Extra::default();
    let mut worst_advance = Worst::default();
    let mut worst_advance_bold = Worst::default();
    let mut worst_bounds = Worst::default();
    let mut worst_metrics = Worst::default();
    let mut mismatches = 0;
    println!(
        "{:<24} {:>5} {:>6} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9}",
        "setting", "px", "glyphs", "advance", "bold", "bounds", "metrics", "FreeType", "Skrifa"
    );
    // The width of `TEXT` at 100 px for each setting, in FreeType and in Skrifa.
    let mut widths = Vec::new();
    for &(name, wght, wdth) in SETTINGS {
        let variations = variations(wght, wdth);
        for &size in VARIABLE_SIZES {
            let row = compare_bytes(name, &bytes, &characters(), size, &variations, true);
            let (freetype, skrifa) = (
                text_width(&load::<FreeType>(&bytes, size, &variations), TEXT),
                text_width(&load::<Skrifa>(&bytes, size, &variations), TEXT),
            );
            println!(
                "{name:<24} {size:>5} {:>6} {:>9.4} {:>9.4} {:>9.4} {:>9.4} {freetype:>9.2} {skrifa:>9.2}",
                row.glyphs,
                row.advance.value,
                row.advance_bold.value,
                row.bounds.value,
                row.metrics.value
            );
            if size == 100.0 {
                widths.push((name, freetype, skrifa));
            }
            mismatches += row.index_mismatches;
            let label = |at: &str| format!("{name} at {size} px, {at}");
            extra.see(&row, &label);
            worst_advance.see(row.advance.value, || label(&row.advance.at));
            worst_advance_bold.see(row.advance_bold.value, || label(&row.advance_bold.at));
            worst_bounds.see(row.bounds.value, || label(&row.bounds.at));
            worst_metrics.see(row.metrics.value, || label(&row.metrics.at));
        }
    }
    println!(
        "\nlargest difference in an advance: {:.4} px ({})",
        worst_advance.value, worst_advance.at
    );
    println!(
        "the same with synthetic bold: {:.4} px ({})",
        worst_advance_bold.value, worst_advance_bold.at
    );
    println!(
        "largest difference in a side of an ink box: {:.4} px ({})",
        worst_bounds.value, worst_bounds.at
    );
    println!(
        "largest difference in a font-wide measurement: {:.4} px ({})",
        worst_metrics.value, worst_metrics.at
    );

    assert_eq!(mismatches, limits::GLYPH_INDEX_MISMATCHES);
    assert!(
        worst_advance.value <= limits::ADVANCE,
        "advances differ by {} px at {}",
        worst_advance.value,
        worst_advance.at
    );
    assert!(
        worst_advance_bold.value <= limits::ADVANCE,
        "advances with synthetic bold differ by {} px at {}",
        worst_advance_bold.value,
        worst_advance_bold.at
    );
    assert!(
        worst_bounds.value <= limits::VARIABLE_BOUNDS,
        "ink boxes differ by {} px at {}",
        worst_bounds.value,
        worst_bounds.at
    );
    assert!(
        worst_metrics.value <= limits::METRICS,
        "font measurements differ by {} px at {}",
        worst_metrics.value,
        worst_metrics.at
    );
    // The variable font's glyphs are not read by `Reader` (it has no variations), so the
    // check against the font's own figure is left to the test of the five faces.
    extra.print_and_assert(false);

    // The variations must do something, in both backends, or agreeing would prove nothing: a
    // heavier face is wider and a narrower one is narrower than the default, whichever backend
    // reads it.
    let width = |name: &str| {
        let (_, freetype, skrifa) = widths
            .iter()
            .find(|(setting, ..)| *setting == name)
            .expect("a setting");
        (*freetype, *skrifa)
    };
    let default = width("defaults");
    for (heavier, lighter) in [
        ("wght max", "defaults"),
        ("defaults", "wght min"),
        ("wght max, wdth min", "wght min, wdth min"),
    ] {
        let (heavier, lighter) = (width(heavier), width(lighter));
        assert!(
            heavier.0 > lighter.0 + 1.0 && heavier.1 > lighter.1 + 1.0,
            "a heavier weight is wider (FreeType, Skrifa): {heavier:?} against {lighter:?}"
        );
    }
    let narrow = width("wdth min");
    assert!(
        narrow.0 + 1.0 < default.0 && narrow.1 + 1.0 < default.1,
        "a narrower width is narrower (FreeType, Skrifa): {narrow:?} against {default:?}"
    );
    assert_eq!(
        width("wdth max"),
        default,
        "the default of wdth is its maximum"
    );
}

/// Step 2 of the plan: fonts of bitmaps, which FreeType does not scale. Both backends must
/// pick the same strike for each size, scale the same way, and measure the same, for a font of
/// `CBDT` with one strike (the real Noto Color Emoji), a font of `CBDT` with four, and a font
/// of `sbix`.
#[test]
fn freetype_and_the_skrifa_backend_agree_on_fonts_of_bitmaps() {
    let fonts: Vec<_> = BITMAP_FONTS
        .iter()
        .map(|(file, characters)| (*file, characters.to_vec()))
        .collect();
    let compared = check(BITMAP_FONT_DIRECTORY, &fonts, BITMAP_SIZES, false);
    // Without this, two backends that both found nothing would agree.
    assert!(
        compared >= 3 * BITMAP_SIZES.len() * 3,
        "only {compared} glyphs compared"
    );
}

/// The advance of a character of a font at a size, in one backend.
fn advance_of<Backend: PlatformFontMethods>(file: &str, size: f64, character: char) -> f64 {
    let bytes = std::fs::read(format!("{BITMAP_FONT_DIRECTORY}/{file}")).expect("a test font");
    let font = load::<Backend>(&bytes, size, &[]);
    let glyph = font
        .glyph_index(character)
        .expect("a glyph for the character");
    font.glyph_h_advance(glyph).expect("an advance")
}

/// Which strike each backend picks, written down from the fonts' own tables rather than from
/// FreeType's answer: each row says what a glyph's advance is in the strike that the size
/// should pick (a whole number of pixels of that strike), and the size of that strike. The
/// advance returned has to be that one scaled by the size asked for over the size of the
/// strike. So a backend that picks another strike, or does not scale, fails here, and does not
/// only differ from FreeType.
///
/// The advances of `preck-bitmap-cbdt.ttf` in its strikes of 16, 24, 40 and 96 pixels are,
/// for B, 14, 23, 36 and 87; for A, 10, 15, 24 and 59. Those of `preck-bitmap-sbix.ttf` in
/// its strikes of 64, 20, 128 and 32 are, for A, 38, 12, 76 and 19; for B, 57, 18, 115 and 28.
/// The strikes of the second are not in ascending order, and FreeType's choice depends on the
/// order: for 70 pixels it picks 32 and not 128, the next larger strike. It meets 64 first,
/// which is smaller, then 20 (no better), then 128, which replaces 64 as the next larger, and
/// then 32, which is nearer to 70 (38 away) than 128 is (58 away), and replaces it.
#[test]
fn both_backends_pick_the_strike_that_freetype_picks() {
    // (font, size asked for, character, advance in the strike, size of the strike)
    const PICKS: &[(&str, f64, char, f64, f64)] = &[
        // Below the smallest strike, and at it.
        ("preck-bitmap-cbdt.ttf", 8.0, 'B', 14.0, 16.0),
        ("preck-bitmap-cbdt.ttf", 16.0, 'B', 14.0, 16.0),
        // Between two strikes: the larger one.
        ("preck-bitmap-cbdt.ttf", 20.0, 'B', 23.0, 24.0),
        ("preck-bitmap-cbdt.ttf", 30.0, 'B', 36.0, 40.0),
        ("preck-bitmap-cbdt.ttf", 50.0, 'B', 87.0, 96.0),
        // At a strike.
        ("preck-bitmap-cbdt.ttf", 24.0, 'A', 15.0, 24.0),
        // Above the largest strike: the largest, scaled up.
        ("preck-bitmap-cbdt.ttf", 128.0, 'B', 87.0, 96.0),
        // Strikes that are not in order.
        ("preck-bitmap-sbix.ttf", 20.0, 'A', 12.0, 20.0),
        ("preck-bitmap-sbix.ttf", 25.0, 'B', 28.0, 32.0),
        ("preck-bitmap-sbix.ttf", 70.0, 'B', 28.0, 32.0),
        ("preck-bitmap-sbix.ttf", 100.0, 'A', 76.0, 128.0),
        ("preck-bitmap-sbix.ttf", 150.0, 'B', 115.0, 128.0),
    ];
    for &(file, size, character, advance, strike) in PICKS {
        let expected = advance * (size / strike);
        assert_eq!(
            advance_of::<FreeType>(file, size, character),
            expected,
            "FreeType: {file}, {character:?} at {size} px, in the strike of {strike} px"
        );
        assert_eq!(
            advance_of::<Skrifa>(file, size, character),
            expected,
            "Skrifa: {file}, {character:?} at {size} px, in the strike of {strike} px"
        );
    }
}

/// A colour font of bitmaps is treated as scalable for its measurements: the em is the size
/// asked for, not the size of the strike, in both backends.
#[test]
fn the_em_of_a_font_of_bitmaps_is_the_size_asked_for() {
    for (file, _) in BITMAP_FONTS {
        let bytes = std::fs::read(format!("{BITMAP_FONT_DIRECTORY}/{file}")).expect("a test font");
        for size in [10.0, 20.0, 50.0, 200.0] {
            let expected = Au::from_f64_px(size);
            assert_eq!(
                load::<FreeType>(&bytes, size, &[]).metrics().em_size,
                expected,
                "FreeType: {file} at {size} px"
            );
            assert_eq!(
                load::<Skrifa>(&bytes, size, &[]).metrics().em_size,
                expected,
                "Skrifa: {file} at {size} px"
            );
        }
    }
}
