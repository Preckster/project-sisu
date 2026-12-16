// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Checks the golden file of `preck-shaping-check` against a live HarfBuzz.

use preck_shaping_check::{CASES, format_glyphs, golden_path, read_golden};
use preck_shaping_check_harfbuzz::{harfbuzz_version, shape_with_harfbuzz};

/// The golden file is what the HarfBuzz of this build gives, so it can be trusted to be HarfBuzz's.
#[test]
fn golden_file_is_what_harfbuzz_gives() {
    let path = golden_path();
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let golden = read_golden(&text);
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
