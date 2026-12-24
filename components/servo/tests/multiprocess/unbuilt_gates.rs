// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! With `--sandbox` the first process says which features are on whose checks are not built
//! (issue #1403).

use std::io::Read;
use std::process::Command;

use servo::PrefValue;
use servo_config::{opts, prefs};

use crate::common::ServoTest;

tests![test_unbuilt_gates_are_said_with_sandbox];

/// Set in the programs that the test starts, to whether they run with `--sandbox`.
const SANDBOX_VARIABLE: &str = "SERVO_TEST_UNBUILT_GATES_SANDBOX";

fn test_unbuilt_gates_are_said_with_sandbox() {
    if let Ok(sandbox) = std::env::var(SANDBOX_VARIABLE) {
        return turn_two_features_on(sandbox == "true");
    }

    let said = standard_error_of_a_run(true);
    let lines = |row: &str| {
        said.lines()
            .filter(|line| line.starts_with("--sandbox: dom_") && line.ends_with(row))
            .count()
    };
    assert_eq!(lines(" F11, F21, F43)"), 1, "on at the start:\n{said}");
    assert_eq!(lines(" F35)"), 1, "turned on later:\n{said}");
    assert_eq!(lines(" F24)") + lines(" F42)"), 0, "off:\n{said}");

    let said = standard_error_of_a_run(false);
    assert!(!said.contains("--sandbox: dom_"), "{said}");
}

/// Servo can be started once in a program, and the standard error of this one cannot be read, so
/// each run is a program of its own whose standard error is a file.
fn standard_error_of_a_run(sandbox: bool) -> String {
    let mut errors = tempfile::NamedTempFile::new().expect("A file for the standard error");
    let program = std::env::current_exe().expect("The test program should know its path");
    let status = Command::new(program)
        .arg("test_unbuilt_gates_are_said_with_sandbox")
        .env(SANDBOX_VARIABLE, sandbox.to_string())
        .stderr(errors.reopen().expect("The file should open again"))
        .status()
        .expect("The test program should be able to start itself");
    let mut written = Vec::new();
    errors
        .read_to_end(&mut written)
        .expect("The standard error should be readable");
    let written = String::from_utf8_lossy(&written).into_owned();
    assert!(status.success(), "The run failed: {status}\n{written}");
    written
}

/// One feature is on when Servo starts and one is turned on afterwards. No page is loaded, so no
/// content process starts.
fn turn_two_features_on(sandbox: bool) {
    let servo_test = ServoTest::new_with_builder(move |builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.sandbox = sandbox;
        let mut preferences = prefs::Preferences::default();
        preferences.dom_serviceworker_enabled = true;
        builder.opts(opts).preferences(preferences)
    });
    servo_test
        .servo()
        .set_preference("dom_webgpu_enabled", PrefValue::Bool(true));
}
