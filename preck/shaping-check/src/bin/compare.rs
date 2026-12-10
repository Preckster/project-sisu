// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Shapes every case with HarfBuzz and with HarfRust and says where they differ.
//!
//! - `preck-shaping-compare` prints one line for each case, and the two results for each case that
//!   differs. It exits with 1 if any differ.
//! - `preck-shaping-compare --golden` prints the golden file: HarfBuzz's result for each case.
//!   Redirect it into `preck/shaping-check/golden/harfbuzz.txt` to record it again.

use std::process::ExitCode;

use preck_shaping_check::{
    CASES, format_glyphs, harfbuzz_version, shape_with_harfbuzz, shape_with_harfrust,
};

fn main() -> ExitCode {
    let golden = std::env::args()
        .skip(1)
        .any(|argument| argument == "--golden");

    if golden {
        println!(
            "# HarfBuzz's result for each case of preck-shaping-check, recorded with HarfBuzz {}.",
            harfbuzz_version()
        );
        println!(
            "# One line for each case: its name, a tab, then the glyphs as glyph=cluster@x_advance,y_advance+x_offset,y_offset."
        );
        println!(
            "# Do not edit by hand. Record it again with `cargo run -p preck-shaping-check --features harfbuzz -- --golden`."
        );
        for case in CASES {
            println!(
                "{}\t{}",
                case.name,
                format_glyphs(&shape_with_harfbuzz(case))
            );
        }
        return ExitCode::SUCCESS;
    }

    println!("HarfBuzz {} against HarfRust", harfbuzz_version());
    let mut different = 0;
    for case in CASES {
        let harfbuzz = shape_with_harfbuzz(case);
        let harfrust = shape_with_harfrust(case);
        if harfbuzz == harfrust {
            println!("same       {:<34} {} glyphs", case.name, harfbuzz.len());
        } else {
            different += 1;
            println!("DIFFERENT  {}", case.name);
            println!("  HarfBuzz {}", format_glyphs(&harfbuzz));
            println!("  HarfRust {}", format_glyphs(&harfrust));
        }
    }
    println!("{different} of {} cases differ", CASES.len());
    if different == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
