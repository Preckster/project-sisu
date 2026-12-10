// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The texts that the speed measure shapes, and the HarfRust side of it.
//!
//! The measure is `preck-shaping-bench` (`docs/design/shaping-harfrust/speed.md`). Its texts are
//! the 21 cases of the golden check, which are short (one to four words), and three long texts of
//! about 2,000 characters each, in English, Arabic and Hindi, that stand for a paragraph. They are
//! written for this measure; nothing in them is taken from a web page.

use std::hint::black_box;

use harfrust::{
    Buffer, ClusterLevel, Direction, Feature, Font, Language, Script, ShapeOptions, ShapePlan,
    ShaperFont,
};

use crate::{CASES, Case, Dir};

/// What Servo passes to the shaper as the size of the font: a 16 px font in 16.16 fixed point.
pub const SCALE: i32 = 16 * 65536;

/// The length that a long text is built up to, in characters.
const LONG_CHARACTERS: usize = 2000;

const ENGLISH: &str = "Text shaping turns characters into glyphs: it picks the ligature in office and affluent, \
    applies the kerning in AVATAR, To and Wa, and puts every accent where it belongs. A browser shapes \
    the same words again and again while it lays out columns, lists and headlines, so a small \
    difference in speed adds up on a long page. Fifty fjords flow past the staff office, and the \
    fractions 1/2, 3/4 and 5/8 are set in the same run.";

const ARABIC: &str = "اللغة العربية من أكثر اللغات انتشارا في العالم، ويتحدث بها مئات الملايين من الناس. \
    تُكتب من اليمين إلى اليسار، وتتصل حروفها ببعضها في الكلمة الواحدة. \
    السلام عليكم ورحمة الله وبركاته. مُحَمَّدٌ كَتَبَ الدَّرْسَ في الكتاب الجديد. \
    لا لأ لإ لآ هي حروف تتصل بالألف.";

const HINDI: &str = "हिन्दी भारत की सबसे अधिक बोली जाने वाली भाषाओं में से एक है। \
    यह देवनागरी लिपि में बाएँ से दाएँ लिखी जाती है, और इसमें संयुक्ताक्षर जैसे क्षत्रिय, ज्ञान और श्रीमान आम हैं। \
    कर्म और धर्म का सम्बन्ध पुराने ग्रंथों में मिलता है। किताब, कुत्ता, पूजा और कृपा जैसे शब्दों में मात्राएँ व्यंजन के पहले या बाद में आती हैं।";

const DEJAVU: &str = "components/fonts/tests/support/dejavu-fonts-ttf-2.37/ttf/DejaVuSans.ttf";
const NOTO_DEVANAGARI: &str = "tests/wpt/tests/fonts/noto/NotoSansDevanagari-Regular.ttf";

/// One text to time, with what decides how it is shaped.
#[derive(Clone, Debug)]
pub struct Workload {
    /// The name of the case, or `long-english`, `long-arabic`, `long-hindi`.
    pub name: String,
    /// `short` for the cases of the golden check, `long` for the paragraphs.
    pub group: &'static str,
    /// The font, as a path from the root of the repository.
    pub font: &'static str,
    pub text: String,
    pub script: &'static str,
    pub direction: Dir,
    pub language: Option<&'static str>,
    pub features: &'static [&'static str],
}

impl From<&Case> for Workload {
    fn from(case: &Case) -> Self {
        Self {
            name: case.name.to_owned(),
            group: "short",
            font: case.font,
            text: case.text.to_owned(),
            script: case.script,
            direction: case.direction,
            language: case.language,
            features: case.features,
        }
    }
}

impl Workload {
    /// The bytes of the font.
    pub fn font_data(&self) -> Vec<u8> {
        let path = crate::repository_root().join(self.font);
        std::fs::read(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    }
}

/// `seed`, repeated with a space between, until it has at least `characters` characters.
fn build_up(seed: &str, characters: usize) -> String {
    let mut text = String::new();
    while text.chars().count() < characters {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(seed);
    }
    text
}

/// The 21 short cases, then the three long texts.
pub fn workloads() -> Vec<Workload> {
    let mut all: Vec<Workload> = CASES.iter().map(Workload::from).collect();
    let long = |name: &str, font, seed, script, direction, language| Workload {
        name: name.to_owned(),
        group: "long",
        font,
        text: build_up(seed, LONG_CHARACTERS),
        script,
        direction,
        language: Some(language),
        features: &[],
    };
    all.push(long(
        "long-english",
        DEJAVU,
        ENGLISH,
        "Latn",
        Dir::Ltr,
        "en",
    ));
    all.push(long("long-arabic", DEJAVU, ARABIC, "Arab", Dir::Rtl, "ar"));
    all.push(long(
        "long-hindi",
        NOTO_DEVANAGARI,
        HINDI,
        "Deva",
        Dir::Ltr,
        "hi",
    ));
    all
}

/// HarfRust, prepared as Servo's adapter prepares it: the font and the shape plan are made once,
/// and every call makes a buffer and a `ShaperFont` and shapes.
pub struct RustShaper {
    font: Font,
    plan: ShapePlan,
    direction: Direction,
    script: Script,
    language: Option<Language>,
    features: Vec<Feature>,
}

impl RustShaper {
    /// Makes the font from `data` and the plan for `workload`. This is the cost of the first call.
    pub fn new(workload: &Workload, data: &'static [u8]) -> Self {
        let font = Font::new(data, 0).unwrap_or_else(|| panic!("{}: not a font", workload.font));
        let script: Script = workload
            .script
            .parse()
            .unwrap_or_else(|_| panic!("{}: bad script", workload.name));
        let direction = match workload.direction {
            Dir::Ltr => Direction::LeftToRight,
            Dir::Rtl => Direction::RightToLeft,
        };
        let language: Option<Language> = workload.language.map(|tag| {
            tag.parse()
                .unwrap_or_else(|_| panic!("{}: bad language", workload.name))
        });
        let features: Vec<Feature> = workload
            .features
            .iter()
            .map(|feature| {
                feature
                    .parse()
                    .unwrap_or_else(|_| panic!("{}: bad feature {feature}", workload.name))
            })
            .collect();
        let plan = ShapePlan::new(&font, direction, Some(script), language.as_ref(), &features);
        Self {
            font,
            plan,
            direction,
            script,
            language,
            features,
        }
    }

    /// Makes the shape plan again, for the speed of that part alone. Returns 1.
    pub fn make_plan(&self) -> usize {
        let plan = ShapePlan::new(
            &self.font,
            self.direction,
            Some(self.script),
            self.language.as_ref(),
            &self.features,
        );
        usize::from(black_box(plan).script().is_some())
    }

    /// Shapes `text` and returns the number of glyphs. The advances are summed too, so that the
    /// positions are read as Servo reads them.
    pub fn shape(&self, text: &str) -> usize {
        let mut buffer = Buffer::new();
        buffer.set_cluster_level(ClusterLevel::MonotoneCharacters);
        buffer.set_direction(self.direction);
        buffer.set_script(Some(self.script));
        buffer.set_language(self.language.clone());
        buffer.push_str(text);
        let shaper_font = ShaperFont::new(&self.font).with_scale(SCALE);
        harfrust::shape(
            &shaper_font,
            &mut buffer,
            ShapeOptions::new()
                .features(&self.features)
                .plan(Some(&self.plan)),
        )
        .expect("HarfRust failed");
        let advance: i64 = buffer
            .glyph_positions()
            .iter()
            .map(|position| i64::from(position.x_advance))
            .sum();
        black_box(advance);
        buffer.glyph_infos().len()
    }
}
