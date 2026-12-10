// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! HarfRust against what HarfBuzz did. See `docs/design/shaping-harfrust.md`.
//!
//! The first group of tests needs only HarfRust and the golden file, so it runs in every build.
//! The second group needs the feature `harfbuzz` and checks the golden file against a live HarfBuzz.

use preck_shaping_check::{
    CASES, Case, Dir, Glyph, format_glyphs, golden_path, read_golden, shape_with_harfrust,
};

fn golden() -> Vec<(String, String)> {
    let path = golden_path();
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    read_golden(&text)
}

fn case(name: &str) -> &'static Case {
    CASES
        .iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case called {name}"))
}

/// Shapes an ad hoc text in the font and script of a named case.
fn shape_like(name: &str, text: &'static str) -> Vec<Glyph> {
    shape_with_harfrust(&Case {
        name: "ad-hoc",
        text,
        ..*case(name)
    })
}

#[test]
fn golden_file_holds_exactly_the_cases() {
    let recorded: Vec<String> = golden().into_iter().map(|(name, _)| name).collect();
    let cases: Vec<String> = CASES.iter().map(|case| case.name.to_owned()).collect();
    assert_eq!(
        recorded, cases,
        "record the golden file again (see the header of the file)"
    );
}

/// The test of the plan: HarfRust gives HarfBuzz's glyphs, clusters, advances and offsets on
/// Latin, Arabic, Hebrew and Devanagari.
#[test]
fn harfrust_matches_the_recorded_harfbuzz_output() {
    let golden = golden();
    let mut differences = Vec::new();
    for case in CASES {
        let expected = &golden.iter().find(|(name, _)| name == case.name).unwrap().1;
        let actual = format_glyphs(&shape_with_harfrust(case));
        if *expected != actual {
            differences.push(format!(
                "{}\n  HarfBuzz {expected}\n  HarfRust {actual}",
                case.name
            ));
        }
    }
    assert!(
        differences.is_empty(),
        "{} of {} cases differ:\n{}",
        differences.len(),
        CASES.len(),
        differences.join("\n")
    );
}

/// A case in which the font lacks a character gives `.notdef` (glyph 0) and tests nothing.
#[test]
fn every_case_is_covered_by_its_font() {
    for case in CASES {
        let glyphs = shape_with_harfrust(case);
        assert!(!glyphs.is_empty(), "{}: no glyphs", case.name);
        assert!(
            glyphs.iter().all(|glyph| glyph.glyph_id != 0),
            "{}: the font has no glyph for a character",
            case.name
        );
    }
}

// The tests below say what the shaping of each script has to do, so that a test that passes does
// so because the complex shaping ran and not only because both sides did the same simple thing.

#[test]
fn arabic_letters_take_their_joining_forms() {
    let isolated = shape_like("arabic-joining", "ب");
    let joined = shape_like("arabic-joining", "ببب");
    assert_eq!(isolated.len(), 1);
    assert_eq!(joined.len(), 3, "three letters, three glyphs");
    let mut forms: Vec<u32> = joined.iter().map(|glyph| glyph.glyph_id).collect();
    // Final, medial and initial are three different glyphs, and none is the isolated one.
    forms.sort_unstable();
    forms.dedup();
    assert_eq!(forms.len(), 3, "final, medial and initial forms differ");
    assert!(!forms.contains(&isolated[0].glyph_id));
    // Right to left: the first glyph is the last letter, so clusters fall.
    assert!(
        joined
            .windows(2)
            .all(|pair| pair[0].cluster > pair[1].cluster)
    );
}

#[test]
fn arabic_lam_alef_is_one_glyph() {
    for text in ["لا", "لأ", "لإ", "لآ"] {
        let glyphs = shape_like("arabic-lam-alef", text);
        assert_eq!(glyphs.len(), 1, "{text}: lam and alef make one ligature");
    }
}

#[test]
fn arabic_marks_sit_on_their_letters() {
    // Meem with damma: the mark has no advance of its own and is moved onto the letter.
    let glyphs = shape_like("arabic-marks", "مُ");
    assert_eq!(glyphs.len(), 2);
    let mark = glyphs
        .iter()
        .find(|glyph| glyph.x_advance == 0)
        .expect("a glyph with no advance");
    assert!(
        mark.x_offset != 0 || mark.y_offset != 0,
        "the mark is moved: {mark}"
    );
}

#[test]
fn devanagari_vowel_sign_i_comes_before_its_consonant() {
    // KA (3 bytes) and the vowel sign I (3 bytes). The sign is drawn on the left, so it is the
    // first glyph, and the two glyphs belong to one cluster that begins at byte 0.
    let glyphs = shape_like("devanagari-vowel-signs", "कि");
    assert_eq!(glyphs.len(), 2);
    assert_eq!((glyphs[0].cluster, glyphs[1].cluster), (0, 0));
    let consonant = shape_like("devanagari-vowel-signs", "क");
    assert_eq!(
        glyphs[1].glyph_id, consonant[0].glyph_id,
        "the consonant is second"
    );
}

#[test]
fn devanagari_conjunct_is_one_glyph() {
    // KA, VIRAMA, SSA: nine bytes, one conjunct glyph.
    let glyphs = shape_like("devanagari-conjuncts", "क्ष");
    assert_eq!(glyphs.len(), 1);
    // With the conjunct features off it falls apart into more glyphs.
    let apart = shape_with_harfrust(&Case {
        name: "ad-hoc",
        text: "क्ष",
        features: &["-akhn", "-half", "-rkrf", "-vatu"],
        ..*case("devanagari-conjuncts")
    });
    assert!(
        apart.len() > 1,
        "without the conjunct features there are {} glyphs",
        apart.len()
    );
}

#[test]
fn devanagari_reph_moves_after_its_base() {
    // RA, VIRAMA, KA, in the order typed. The reph is drawn above the consonant that follows,
    // so the shaped result is the consonant, then the reph, in one cluster.
    let glyphs = shape_like("devanagari-reph", "र्क");
    assert!(glyphs.len() >= 2);
    assert!(
        glyphs.iter().all(|glyph| glyph.cluster == 0),
        "one cluster: {}",
        format_glyphs(&glyphs)
    );
}

#[test]
fn directions_are_what_the_cases_say() {
    for case in CASES {
        let glyphs = shape_with_harfrust(case);
        let clusters: Vec<u32> = glyphs.iter().map(|glyph| glyph.cluster).collect();
        match case.direction {
            Dir::Ltr => assert!(
                clusters.windows(2).all(|pair| pair[0] <= pair[1]),
                "{}: clusters {clusters:?}",
                case.name
            ),
            Dir::Rtl => assert!(
                clusters.windows(2).all(|pair| pair[0] >= pair[1]),
                "{}: clusters {clusters:?}",
                case.name
            ),
        }
    }
}

#[cfg(feature = "harfbuzz")]
mod with_harfbuzz {
    use preck_shaping_check::{harfbuzz_version, shape_with_harfbuzz};

    use super::*;

    /// The golden file is what the HarfBuzz of this build gives, so it can be trusted to be HarfBuzz's.
    #[test]
    fn golden_file_is_what_harfbuzz_gives() {
        let golden = golden();
        for case in CASES {
            let expected = &golden.iter().find(|(name, _)| name == case.name).unwrap().1;
            let actual = format_glyphs(&shape_with_harfbuzz(case));
            assert_eq!(
                *expected,
                actual,
                "{}: HarfBuzz {} no longer gives the recorded result",
                case.name,
                harfbuzz_version()
            );
        }
    }
}
