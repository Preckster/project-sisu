// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sets what the FreeType backend of `servo-fonts` says about a font beside what Skrifa says
//! about the same bytes, for the fonts that the repository carries for its tests.
//!
//! This is step 0 of `docs/design/fonts-skrifa.md`. It does not change the engine. It shows,
//! before anything is replaced, how far apart the two readers are and why, so that a replacement
//! that stays within these limits is known not to move text, and one that goes beyond them is
//! known to have changed something on purpose.
//!
//! Only on Linux: that is the platform where `servo-fonts` reads fonts with FreeType. On macOS
//! and Windows the backend is the system's, and this comparison does not apply.
//!
//! `cargo test -p preck-fonts-check -- --nocapture` prints the table of the largest differences.

#![cfg(target_os = "linux")]

use app_units::Au;
use fonts::platform::freetype::font::PlatformFont;
use fonts::{FontData, FontIdentifier, PlatformFontMethods};
use preck_fonts_check::reader::Reader;
use uuid::Uuid;

const FONT_DIRECTORY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../components/fonts/tests/support/dejavu-fonts-ttf-2.37/ttf"
);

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

/// The limits that today's FreeType backend and Skrifa stay within, and what each one means.
/// They are the measured maxima over the fonts and sizes above, rounded up. A step of the plan
/// that makes the engine read fonts with Skrifa has to stay within them, or say in its pull
/// request which one it goes beyond, by how much and why.
mod limits {
    /// Glyph indices: the two give the same answer for every character.
    pub const GLYPH_INDEX_MISMATCHES: usize = 0;

    /// An advance, in pixels, against Skrifa's advance as the font states it. Up to half a
    /// pixel: with the hinting it uses on Linux, FreeType rounds the advance to a whole pixel.
    pub const ADVANCE: f64 = 0.51;

    /// How far FreeType's advance is from a whole number of pixels. This is the explanation of
    /// the limit above: FreeType's own precision is 1/64 of a pixel and the advance is a whole
    /// number to within that. (It is not always Skrifa's advance rounded: where that is within
    /// 1/64 of a pixel of a half, FreeType goes the other way.)
    pub const ADVANCE_FROM_WHOLE_PIXEL: f64 = 0.02;

    /// A side of a glyph's ink box, as a share of the em. FreeType measures the outline. Skrifa
    /// reads the box that the font states in the glyph's header, which is looser in some of
    /// these fonts. The sloped and the serif faces show it: up to 0.0797 of the em.
    pub const BOUNDS_EM: f64 = 0.08;

    /// The same for the regular and the bold sans, whose stated boxes are as tight as the
    /// outline. FreeType's own precision is 1/64 of a pixel, which at 10 pixels is 0.0016 of the
    /// em.
    pub const BOUNDS_EM_TIGHT: f64 = 0.0025;

    /// The font-wide measurements, in pixels. They pass through `Au`, which holds 1/60 of a
    /// pixel, and through FreeType's 16.16 scale.
    pub const METRICS: f64 = 0.02;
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
    /// How far FreeType's advance is from a whole number of pixels.
    advance_from_whole: Worst,
    /// The largest difference of a side of the ink box, as a share of the em.
    bounds_em: Worst,
    /// The same, in pixels.
    bounds_px: Worst,
    metrics: Worst,
    glyphs: usize,
    /// The width of `SENTENCE` with FreeType's advances and with Skrifa's, in pixels, with no
    /// kerning. Only reported: it shows what the difference of the advances comes to in a line.
    sentence: (f64, f64),
}

const SENTENCE: &str = "The quick brown fox jumps over the lazy dog.";

fn compare(file: &str, size: f64) -> Row {
    let bytes = std::fs::read(format!("{FONT_DIRECTORY}/{file}")).expect("a test font");
    let skrifa = Reader::new(bytes.clone(), 0).expect("Skrifa reads the test font");
    let freetype = PlatformFont::new_from_data(
        FontIdentifier::ArrayBuffer(Uuid::new_v4()),
        &FontData::from_vec(bytes),
        Some(Au::from_f64_px(size)),
    )
    .expect("FreeType reads the test font");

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

        let advance = freetype
            .glyph_h_advance(glyph)
            .expect("FreeType loads a glyph that it has");
        row.advance
            .see((advance - skrifa.h_advance(glyph, size)).abs(), at);
        row.advance_from_whole
            .see((advance - advance.round()).abs(), at);

        let from_freetype = freetype.typographic_bounds(glyph);
        let from_skrifa = skrifa
            .bounds(glyph, size)
            .expect("Skrifa measures a glyph that it has");
        for (name, ft, sk) in [
            ("x", from_freetype.origin.x as f64, from_skrifa.x),
            ("y", from_freetype.origin.y as f64, from_skrifa.y),
            ("width", from_freetype.size.width as f64, from_skrifa.width),
            (
                "height",
                from_freetype.size.height as f64,
                from_skrifa.height,
            ),
        ] {
            let at = || format!("U+{:04X} {name}", character as u32);
            row.bounds_px.see((ft - sk).abs(), at);
            row.bounds_em.see((ft - sk).abs() / size, at);
        }
    }

    for character in SENTENCE.chars() {
        let glyph = freetype
            .glyph_index(character)
            .expect("the test fonts have the letters of the sentence");
        row.sentence.0 += freetype
            .glyph_h_advance(glyph)
            .expect("FreeType loads a glyph that it has");
        row.sentence.1 += skrifa.h_advance(glyph, size);
    }

    let metrics = freetype.metrics();
    let expected = skrifa.metrics(size);
    let mut see = |name: &str, ft: f64, sk: Option<f64>| {
        if let Some(sk) = sk {
            row.metrics.see((ft - sk).abs(), || name.to_string());
        }
    };
    see(
        "em_size",
        metrics.em_size.to_f64_px(),
        Some(expected.em_size),
    );
    see("ascent", metrics.ascent.to_f64_px(), Some(expected.ascent));
    see(
        "descent",
        metrics.descent.to_f64_px(),
        Some(expected.descent),
    );
    see(
        "line_height",
        metrics.line_height.to_f64_px(),
        Some(expected.line_height),
    );
    see(
        "max_advance",
        metrics.max_advance.to_f64_px(),
        expected.max_advance,
    );
    see("x_height", metrics.x_height.to_f64_px(), expected.x_height);
    see(
        "underline_size",
        metrics.underline_size.to_f64_px(),
        expected.underline_thickness,
    );
    // The backend adds half a pixel to the position of the underline.
    see(
        "underline_offset",
        metrics.underline_offset.to_f64_px() - 0.5,
        expected.underline_position,
    );
    row
}

#[test]
fn freetype_and_skrifa_agree_on_the_test_fonts() {
    let mut worst_advance = Worst::default();
    let mut worst_advance_from_whole = Worst::default();
    let mut worst_bounds_em = Worst::default();
    let mut worst_tight_bounds_em = Worst::default();
    let mut worst_metrics = Worst::default();
    let mut mismatches = 0;
    let mut sentences = Vec::new();
    println!(
        "{:<22} {:>5} {:>6} {:>9} {:>9} {:>9} {:>9} {:>9}",
        "font", "px", "glyphs", "advance", "whole", "bounds", "bounds/em", "metrics"
    );
    for file in FONTS {
        for &size in SIZES {
            let row = compare(file, size);
            println!(
                "{file:<22} {size:>5} {:>6} {:>9.4} {:>9.4} {:>9.4} {:>9.4} {:>9.4}",
                row.glyphs,
                row.advance.value,
                row.advance_from_whole.value,
                row.bounds_px.value,
                row.bounds_em.value,
                row.metrics.value
            );
            mismatches += row.index_mismatches;
            sentences.push((*file, size, row.sentence));
            let label = |at: &str| format!("{file} at {size} px, {at}");
            worst_advance.see(row.advance.value, || label(&row.advance.at));
            worst_advance_from_whole.see(row.advance_from_whole.value, || {
                label(&row.advance_from_whole.at)
            });
            worst_bounds_em.see(row.bounds_em.value, || label(&row.bounds_em.at));
            if matches!(*file, "DejaVuSans.ttf" | "DejaVuSans-Bold.ttf") {
                worst_tight_bounds_em.see(row.bounds_em.value, || label(&row.bounds_em.at));
            }
            worst_metrics.see(row.metrics.value, || label(&row.metrics.at));
        }
    }
    println!("\nThe width of {SENTENCE:?}, with no kerning, in pixels:");
    println!(
        "{:<22} {:>5} {:>10} {:>10} {:>20}",
        "font", "px", "FreeType", "Skrifa", "Skrifa less FreeType"
    );
    for (file, size, (with_freetype, with_skrifa)) in sentences {
        println!(
            "{file:<22} {size:>5} {with_freetype:>10.3} {with_skrifa:>10.3} {:>+20.3}",
            with_skrifa - with_freetype
        );
    }
    println!(
        "\nlargest difference in an advance: {:.4} px ({})",
        worst_advance.value, worst_advance.at
    );
    println!(
        "largest distance of FreeType's advance from a whole pixel: {:.4} px ({})",
        worst_advance_from_whole.value, worst_advance_from_whole.at
    );
    println!(
        "largest difference in a side of an ink box: {:.4} em ({})",
        worst_bounds_em.value, worst_bounds_em.at
    );
    println!(
        "the same for the regular and bold sans: {:.4} em ({})",
        worst_tight_bounds_em.value, worst_tight_bounds_em.at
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
        worst_advance_from_whole.value <= limits::ADVANCE_FROM_WHOLE_PIXEL,
        "an advance is {} px from a whole pixel at {}",
        worst_advance_from_whole.value,
        worst_advance_from_whole.at
    );
    assert!(
        worst_bounds_em.value <= limits::BOUNDS_EM,
        "ink boxes differ by {} em at {}",
        worst_bounds_em.value,
        worst_bounds_em.at
    );
    assert!(
        worst_tight_bounds_em.value <= limits::BOUNDS_EM_TIGHT,
        "ink boxes differ by {} em at {}",
        worst_tight_bounds_em.value,
        worst_tight_bounds_em.at
    );
    assert!(
        worst_metrics.value <= limits::METRICS,
        "font measurements differ by {} px at {}",
        worst_metrics.value,
        worst_metrics.at
    );
}
