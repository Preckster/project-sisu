// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A second start of the program on a folder that a window holds (issue #1126, rule DF5 of
//! `docs/design/ux/data-folder.md`): the program hands its address over and ends, and opens no
//! window. It needs no display, because no window is opened: the test stands for the first one.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use preck_shell::data_folder::{self, Opened};

#[test]
fn a_second_start_gives_its_address_to_the_window_that_has_the_folder_and_ends() {
    let directory = tempfile::tempdir().expect("a folder");
    let folder = directory.path().join("data");
    let Opened::Use(_first) = data_folder::open(&folder, None, Duration::ZERO) else {
        panic!("the folder is free");
    };
    // The window that has the folder has finished the first-run screen.
    std::fs::write(
        folder.join("first-run.json"),
        include_str!("data/first-run.json"),
    )
    .expect("written");
    for (typed, handed) in [
        (Some("example.org/page"), "https://example.org/page"),
        (None, ""),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_preck-shell"));
        command.arg("--profile").arg(&folder).args(typed);
        // Without a display a window could not open: the program must not get that far.
        command.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
        let second = command.stderr(Stdio::piped()).spawn().expect("started");
        let started = Instant::now();
        let mut taken = Vec::new();
        while taken.is_empty() {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "nothing was handed over"
            );
            std::thread::sleep(Duration::from_millis(20));
            taken = data_folder::take_requests(&folder);
        }
        assert_eq!(taken, [handed]);
        let output = second.wait_with_output().expect("ended");
        assert!(output.status.success(), "{output:?}");
    }
}

/// A start on a folder with no record of the first-run screen writes nothing before the screen
/// is finished, not even the folder (rules FR2 and FR5). There is no display here, so the screen
/// cannot open. Linux only, as below.
#[cfg(target_os = "linux")]
#[test]
fn a_start_before_the_first_run_screen_is_finished_writes_nothing() {
    let home = tempfile::tempdir().expect("a folder");
    let folder = home.path().join("data");
    let status = Command::new(env!("CARGO_BIN_EXE_preck-shell"))
        .arg("--profile")
        .arg(&folder)
        .arg("http://127.0.0.1:9/")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("started");
    assert!(!status.success(), "there is no display to open a window on");
    assert!(!folder.exists());
}

/// The account's folder is used by a start that names none, and by no run that ends by itself
/// (rule DF2). Neither run has a display, so each ends where the window would open: the folder
/// has been taken, or not, before that. Linux only: elsewhere a window needs no such variable
/// and would open and stay.
#[cfg(target_os = "linux")]
#[test]
fn a_start_takes_the_folder_of_the_account_and_a_run_for_a_picture_takes_none() {
    for (arguments, taken) in [
        (&["--screenshot", "picture.png"][..], false),
        (&[][..], true),
    ] {
        let home = tempfile::tempdir().expect("a folder");
        // The first-run screen is finished: until it is, nothing is written.
        let folder = home.path().join(data_folder::NAME);
        std::fs::create_dir_all(&folder).expect("made");
        std::fs::write(
            folder.join("first-run.json"),
            include_str!("data/first-run.json"),
        )
        .expect("written");
        let status = Command::new(env!("CARGO_BIN_EXE_preck-shell"))
            .args(arguments)
            .current_dir(home.path())
            .env("HOME", home.path())
            .env("XDG_DATA_HOME", home.path())
            .env("LOCALAPPDATA", home.path())
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("started");
        assert!(!status.success(), "there is no display to open a window on");
        assert_eq!(
            home.path()
                .join(data_folder::NAME)
                .join("version")
                .is_file(),
            taken,
            "{arguments:?}"
        );
    }
}
