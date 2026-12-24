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
    for (typed, handed) in [
        (Some("example.org/page"), "https://example.org/page"),
        (None, ""),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_preck-shell"));
        command.arg("--profile").arg(&folder).args(typed);
        // Without a display a window could not open: the program must not get that far.
        command.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
        let mut second = command.stderr(Stdio::piped()).spawn().expect("started");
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
