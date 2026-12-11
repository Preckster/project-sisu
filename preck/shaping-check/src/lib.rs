// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Shapes a fixed list of texts with HarfRust and, when the feature `harfbuzz` is on, with
//! HarfBuzz, and writes the result in one plain form so that the two can be compared.
//!
//! The texts, the fonts and the reasons for choosing them are in `docs/design/shaping-harfrust.md`.
//! Every case is shaped at the font's own units per em, so that advances and offsets are whole
//! numbers in font units and no rounding of a scaled size can make two machines disagree.
//! The cluster level is `MonotoneCharacters`, which is what Servo's own shaper asks for.

use std::fmt;
use std::path::{Path, PathBuf};

use harfrust::{
    Buffer, ClusterLevel, Direction, Feature, Font, Language, Script, ShapeOptions, ShaperFont,
};

pub mod bench;
#[cfg(feature = "harfbuzz")]
#[allow(unsafe_code)]
mod harfbuzz;
#[cfg(feature = "harfbuzz")]
pub use harfbuzz::HarfbuzzShaper;

/// The reading direction of a case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Ltr,
    Rtl,
}

/// One text to shape, with everything that decides how it is shaped.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    /// A short name, also the key in the golden file. Letters, digits and `-` only.
    pub name: &'static str,
    /// The font, as a path from the root of the repository.
    pub font: &'static str,
    pub text: &'static str,
    /// The script, as an ISO 15924 code.
    pub script: &'static str,
    pub direction: Dir,
    /// The language, as a BCP 47 tag.
    pub language: Option<&'static str>,
    /// Features in HarfBuzz's syntax, such as `-liga` or `frac`.
    pub features: &'static [&'static str],
}

const DEJAVU: &str = "components/fonts/tests/support/dejavu-fonts-ttf-2.37/ttf/DejaVuSans.ttf";
const NOTO_DEVANAGARI: &str = "tests/wpt/tests/fonts/noto/NotoSansDevanagari-Regular.ttf";

const fn case(
    name: &'static str,
    font: &'static str,
    text: &'static str,
    script: &'static str,
    direction: Dir,
    language: Option<&'static str>,
    features: &'static [&'static str],
) -> Case {
    Case {
        name,
        font,
        text,
        script,
        direction,
        language,
        features,
    }
}

/// The cases. The golden file holds one line for each, by name.
pub const CASES: &[Case] = &[
    // Latin: ligatures, kerning and a feature switched on and off.
    case(
        "latin-ligatures",
        DEJAVU,
        "office affluent fifty flow",
        "Latn",
        Dir::Ltr,
        Some("en"),
        &[],
    ),
    case(
        "latin-ligatures-off",
        DEJAVU,
        "office affluent fifty flow",
        "Latn",
        Dir::Ltr,
        Some("en"),
        &["-liga", "-clig"],
    ),
    case(
        "latin-kerning",
        DEJAVU,
        "AVATAR To Ty Wa Yo",
        "Latn",
        Dir::Ltr,
        Some("en"),
        &[],
    ),
    case(
        "latin-kerning-off",
        DEJAVU,
        "AVATAR To Ty Wa Yo",
        "Latn",
        Dir::Ltr,
        Some("en"),
        &["-kern"],
    ),
    case(
        "latin-fractions",
        DEJAVU,
        "1/2 3/4 5/8",
        "Latn",
        Dir::Ltr,
        Some("en"),
        &["frac"],
    ),
    // Arabic: joining forms, ligatures, marks placed on letters, and right-to-left order.
    case(
        "arabic-greeting",
        DEJAVU,
        "السلام عليكم ورحمة الله",
        "Arab",
        Dir::Rtl,
        Some("ar"),
        &[],
    ),
    case(
        "arabic-joining",
        DEJAVU,
        "ببب بـبـب",
        "Arab",
        Dir::Rtl,
        Some("ar"),
        &[],
    ),
    case(
        "arabic-lam-alef",
        DEJAVU,
        "لا لأ لإ لآ",
        "Arab",
        Dir::Rtl,
        Some("ar"),
        &[],
    ),
    case(
        "arabic-lam-alef-ligatures-off",
        DEJAVU,
        "لا لأ لإ لآ",
        "Arab",
        Dir::Rtl,
        Some("ar"),
        &["-rlig", "-liga"],
    ),
    case(
        "arabic-marks",
        DEJAVU,
        "مُحَمَّدٌ كَتَبَ الدَّرْسَ",
        "Arab",
        Dir::Rtl,
        Some("ar"),
        &[],
    ),
    case(
        "arabic-persian",
        DEJAVU,
        "فارسی گچپژ",
        "Arab",
        Dir::Rtl,
        Some("fa"),
        &[],
    ),
    // Hebrew: right to left, with points.
    case(
        "hebrew-plain",
        DEJAVU,
        "שלום עולם",
        "Hebr",
        Dir::Rtl,
        Some("he"),
        &[],
    ),
    case(
        "hebrew-points",
        DEJAVU,
        "שָׁלוֹם עוֹלָם",
        "Hebr",
        Dir::Rtl,
        Some("he"),
        &[],
    ),
    // Devanagari: conjuncts, reordering of vowel signs, reph, nukta and the effect of language.
    case(
        "devanagari-hindi",
        NOTO_DEVANAGARI,
        "हिन्दी भाषा",
        "Deva",
        Dir::Ltr,
        Some("hi"),
        &[],
    ),
    case(
        "devanagari-conjuncts",
        NOTO_DEVANAGARI,
        "क्षत्रिय ज्ञान श्रीमान द्वार",
        "Deva",
        Dir::Ltr,
        Some("hi"),
        &[],
    ),
    case(
        "devanagari-conjuncts-off",
        NOTO_DEVANAGARI,
        "क्षत्रिय ज्ञान श्रीमान द्वार",
        "Deva",
        Dir::Ltr,
        Some("hi"),
        &["-akhn", "-half", "-rkrf", "-vatu"],
    ),
    case(
        "devanagari-reph",
        NOTO_DEVANAGARI,
        "कर्म धर्म सर्वत्र",
        "Deva",
        Dir::Ltr,
        Some("hi"),
        &[],
    ),
    case(
        "devanagari-vowel-signs",
        NOTO_DEVANAGARI,
        "किताब कुत्ता पूजा कृपा",
        "Deva",
        Dir::Ltr,
        Some("hi"),
        &[],
    ),
    case(
        "devanagari-nukta",
        NOTO_DEVANAGARI,
        "क़िला ख़ास ज़िंदगी फ़ोन",
        "Deva",
        Dir::Ltr,
        Some("hi"),
        &[],
    ),
    case(
        "devanagari-sanskrit",
        NOTO_DEVANAGARI,
        "संस्कृतम् भगवद्गीता",
        "Deva",
        Dir::Ltr,
        Some("sa"),
        &[],
    ),
    case(
        "devanagari-marathi",
        NOTO_DEVANAGARI,
        "मराठी भाषा ळ",
        "Deva",
        Dir::Ltr,
        Some("mr"),
        &[],
    ),
];

/// The root of the repository, found from this crate's manifest.
pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The file with HarfBuzz's recorded output.
pub fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("golden/harfbuzz.txt")
}

impl Case {
    /// The bytes of this case's font.
    pub fn font_data(&self) -> Vec<u8> {
        let path = repository_root().join(self.font);
        std::fs::read(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    }
}

/// One shaped glyph, in font units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub glyph_id: u32,
    /// The byte offset of the first character of the glyph's cluster.
    pub cluster: u32,
    pub x_advance: i32,
    pub y_advance: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

impl fmt::Display for Glyph {
    /// `glyph=cluster@x_advance,y_advance+x_offset,y_offset`, the form of `hb-shape`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}={}@{},{}+{},{}",
            self.glyph_id,
            self.cluster,
            self.x_advance,
            self.y_advance,
            self.x_offset,
            self.y_offset
        )
    }
}

/// The glyphs in the form that the golden file holds: `[glyph|glyph|…]`.
pub fn format_glyphs(glyphs: &[Glyph]) -> String {
    let joined: Vec<String> = glyphs.iter().map(Glyph::to_string).collect();
    format!("[{}]", joined.join("|"))
}

/// Shapes the case with HarfRust.
pub fn shape_with_harfrust(case: &Case) -> Vec<Glyph> {
    let font =
        Font::new(case.font_data(), 0).unwrap_or_else(|| panic!("{}: not a font", case.font));
    let script: Script = case
        .script
        .parse()
        .unwrap_or_else(|_| panic!("{}: bad script", case.name));
    let direction = match case.direction {
        Dir::Ltr => Direction::LeftToRight,
        Dir::Rtl => Direction::RightToLeft,
    };
    let language: Option<Language> = case.language.map(|tag| {
        tag.parse()
            .unwrap_or_else(|_| panic!("{}: bad language", case.name))
    });
    let features: Vec<Feature> = case
        .features
        .iter()
        .map(|feature| {
            feature
                .parse()
                .unwrap_or_else(|_| panic!("{}: bad feature {feature}", case.name))
        })
        .collect();

    let mut buffer = Buffer::new();
    buffer.set_cluster_level(ClusterLevel::MonotoneCharacters);
    buffer.set_direction(direction);
    buffer.set_script(Some(script));
    buffer.set_language(language);
    buffer.push_str(case.text);

    // No scale is set, so the font's own units per em apply.
    let shaper_font = ShaperFont::new(&font);
    harfrust::shape(
        &shaper_font,
        &mut buffer,
        ShapeOptions::new().features(&features),
    )
    .unwrap_or_else(|error| panic!("{}: HarfRust failed: {error:?}", case.name));

    buffer
        .glyph_infos()
        .iter()
        .zip(buffer.glyph_positions())
        .map(|(info, position)| Glyph {
            glyph_id: info.glyph_id,
            cluster: info.cluster,
            x_advance: position.x_advance,
            y_advance: position.y_advance,
            x_offset: position.x_offset,
            y_offset: position.y_offset,
        })
        .collect()
}

/// Shapes the case with the HarfBuzz that `harfbuzz-sys` carries.
#[cfg(feature = "harfbuzz")]
pub fn shape_with_harfbuzz(case: &Case) -> Vec<Glyph> {
    harfbuzz::shape(case)
}

/// The version of the HarfBuzz that `harfbuzz-sys` carries.
#[cfg(feature = "harfbuzz")]
pub fn harfbuzz_version() -> String {
    harfbuzz::version()
}

/// Reads the golden file into `(name, line)` pairs, in file order. Lines that are empty or start
/// with `#` are skipped.
pub fn read_golden(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (name, glyphs) = line
                .split_once('\t')
                .unwrap_or_else(|| panic!("bad golden line: {line}"));
            (name.to_owned(), glyphs.to_owned())
        })
        .collect()
}
