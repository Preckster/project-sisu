// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of the system's location service (issue #376, test LT6 of
//! `docs/design/location.md`). It is the run of `preck-shell --check-system-location`
//! (`preck/shell/src/check_system_location.rs`), which the automated checks run on Windows,
//! where it also asks the real service once; here it is a test, so that
//! `cargo test -p preck-shell --test location_system_page` runs it with the others on Linux. It
//! needs no display, and the system's service is a stand-in.
//!
//! The engine starts once in a process, so this is one test.

use std::io::Write;

#[path = "support/processes.rs"]
mod processes;

#[test]
fn the_systems_service_is_asked_only_after_a_site_is_allowed_under_it_and_a_refusal_is_not_hidden()
{
    // A failed check ends the process at once: with a page waiting for an answer, stopping the
    // engine after a panic does not come back. The message goes to the real standard error, which
    // the test harness does not capture, so that it is seen although the process ends here.
    std::panic::set_hook(Box::new(|info| {
        let _ = writeln!(std::io::stderr(), "{info}");
        std::process::exit(1);
    }));
    processes::as_asked();
    let steps = preck_shell::check_system_location::run().unwrap_or_else(|error| panic!("{error}"));
    for step in &steps {
        eprintln!("ok: {step}");
    }
    assert!(steps.len() >= 9, "{steps:?}");
}
