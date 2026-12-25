// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of the location (issue #372, tests LT2, LT3 and LT5 of
//! `docs/design/location.md`). It is the run of `preck-shell --check-location`
//! (`preck/shell/src/check_location.rs`), which the automated checks run on Linux and on
//! Windows; here it is a test, so that `cargo test -p preck-shell --test location_page` runs it
//! with the others on Linux. It needs no display.
//!
//! The engine starts once in a process, so this is one test.

#[path = "support/processes.rs"]
mod processes;

#[test]
fn a_page_that_is_allowed_is_told_the_place_and_nothing_else_and_the_engines_own_source_is_not_reached()
 {
    processes::as_asked();
    let steps = preck_shell::check_location::run().unwrap_or_else(|error| panic!("{error}"));
    for step in &steps {
        eprintln!("ok: {step}");
    }
    assert!(steps.len() >= 15, "{steps:?}");
}
