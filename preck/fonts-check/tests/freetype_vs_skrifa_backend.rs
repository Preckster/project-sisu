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
//! Only on Linux, where both backends exist. `cargo test -p preck-fonts-check -- --nocapture`
//! prints the table of the largest differences.

#![cfg(target_os = "linux")]

use app_units::Au;
use fonts::platform::freetype::font::PlatformFont as FreeType;
use fonts::platform::skrifa::font::PlatformFont as Skrifa;
use fonts::{FontData, FontIdentifier, PlatformFontMethods};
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

    /// An advance, in pixels: the same number, to the last bit. Both backends return a whole
    /// number of pixels (with the hinting of Linux) plus, for synthetic bold, a multiple of
    /// 1/64.
    pub const ADVANCE: f64 = 0.0;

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
    advance: Worst,
    advance_bold: Worst,
    bounds: Worst,
    metrics: Worst,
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

fn compare(file: &str, size: f64) -> Row {
    let bytes = std::fs::read(format!("{FONT_DIRECTORY}/{file}")).expect("a test font");
    compare_bytes(file, &bytes, size, &[])
}

fn compare_bytes(file: &str, bytes: &[u8], size: f64, variations: &[Variation]) -> Row {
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
    for character in characters() {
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

        for (worst, freetype, skrifa) in [
            (&mut row.advance, &freetype, &skrifa),
            (&mut row.advance_bold, &freetype_bold, &skrifa_bold),
        ] {
            let (from_freetype, from_skrifa) = (
                freetype.glyph_h_advance(glyph),
                skrifa.glyph_h_advance(glyph),
            );
            match (from_freetype, from_skrifa) {
                (Some(freetype), Some(skrifa)) => worst.see((freetype - skrifa).abs(), at),
                _ => worst.see(f64::INFINITY, at),
            }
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
        row.metrics
            .see((freetype - skrifa).to_f64_px().abs(), || name.to_string());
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

#[test]
fn freetype_and_the_skrifa_backend_agree_on_the_test_fonts() {
    let mut worst_advance = Worst::default();
    let mut worst_advance_bold = Worst::default();
    let mut worst_bounds = Worst::default();
    let mut worst_metrics = Worst::default();
    let mut mismatches = 0;
    println!(
        "{:<22} {:>5} {:>6} {:>9} {:>9} {:>9} {:>9}",
        "font", "px", "glyphs", "advance", "bold", "bounds", "metrics"
    );
    for file in FONTS {
        for &size in SIZES {
            let row = compare(file, size);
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
            let row = compare_bytes(name, &bytes, size, &variations);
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
