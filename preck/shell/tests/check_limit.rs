// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The time limit of a check of the window (issue #646), with a step that hangs on purpose.
//!
//! The limit ends its process, so the test starts itself again and looks at what that process
//! printed and how it ended.

use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use preck_shell::limit;

const HANG: &str = "PRECK_SHELL_TEST_HANG";

/// The program itself, run for a picture (issue #701). Without a display no window opens, so
/// only what comes before the window is looked at. Linux only: elsewhere a window would open.
/// With the window only: without it Cargo builds no program.
#[cfg(all(target_os = "linux", feature = "window"))]
#[test]
fn a_run_for_a_picture_prints_its_steps_from_the_start_on() {
    let output = Command::new(env!("CARGO_BIN_EXE_preck-shell"))
        .args(["about:report", "--screenshot", "never-written.png"])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        // A folder that Cargo makes for tests: the system's temporary folder need not exist.
        .current_dir(env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("the program starts");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        stdout.starts_with("preck-shell: step: reading what was asked for\n"),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_step_that_hangs_ends_the_program_and_is_named() {
    if std::env::var_os(HANG).is_some() {
        limit::step("a step with no limit");
        limit::start(Duration::from_secs(2), "the start");
        limit::step("a step that ends");
        limit::step("a step that ends");
        limit::step("the step that hangs");
        loop {
            thread::park();
        }
    }

    let started = Instant::now();
    let mut child = Command::new(std::env::current_exe().expect("this program"))
        .args([
            "--exact",
            "a_step_that_hangs_ends_the_program_and_is_named",
            "--nocapture",
        ])
        .env(HANG, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts again");
    while child.try_wait().expect("its state").is_none() {
        if started.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("the limit did not end the program");
        }
        thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().expect("its output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "{stdout}{stderr}");
    assert!(
        started.elapsed() >= Duration::from_secs(2),
        "it ended before the limit: {stdout}{stderr}"
    );
    assert!(
        stderr.contains(
            "the check failed: it did not end within 2 s; it was in the step: the step that hangs"
        ),
        "{stderr}"
    );
    let steps: Vec<&str> = stdout
        .split("preck-shell: step: ")
        .skip(1)
        .filter_map(|rest| rest.lines().next())
        .collect();
    assert_eq!(
        steps,
        ["the start", "a step that ends", "the step that hangs"],
        "{stdout}"
    );
}

/// Issue #963: `--version` says what About and the report say, the commit of a build that is no
/// release included. With the window only: without it Cargo builds no program.
#[cfg(feature = "window")]
#[test]
fn the_version_option_says_the_version_of_this_build() {
    let output = Command::new(env!("CARGO_BIN_EXE_preck-shell"))
        .arg("--version")
        .output()
        .expect("preck-shell starts");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim_end(),
        format!("preck-shell {}", preck_shell::version::version())
    );
}
