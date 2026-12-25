// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A candidate and the C library get the same input. A crash, a panic, an answer that takes too long and
//! any difference in what is taken or given back is a find.

#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use zstd_trial::{Decoder, Verdict, compare};

static CANDIDATE: LazyLock<Decoder> = LazyLock::new(|| {
    let name = std::env::var("TRIAL_DECODER").expect("TRIAL_DECODER");
    Decoder::named(&name).expect("a decoder of the trial")
});

fuzz_target!(|input: &[u8]| {
    let piece = if input.len() % 2 == 0 { 8192 } else { 5 };
    // A refusal of what the C library takes is no find: the library lets through some frames that the format
    // forbids. `zstd-trial why` counts them.
    let verdict = compare(*CANDIDATE, input, piece);
    assert!(
        matches!(verdict, Verdict::Same | Verdict::TakesLess),
        "{verdict:?}"
    );
});
