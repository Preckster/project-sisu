// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A panic of any thread fails a check (issue #1361). A file of its own: the watch is the
//! process's.

use std::process::ExitCode;

use preck_shell::panics;

#[test]
fn a_panic_of_another_thread_fails_the_run() {
    panics::watch();
    let passed = format!("{:?}", panics::verdict(ExitCode::SUCCESS));
    assert_eq!(passed, format!("{:?}", ExitCode::SUCCESS));

    let thread = std::thread::Builder::new()
        .name("WRSceneBuilder#0".into())
        .spawn(|| panic!("on purpose"))
        .expect("a thread");
    assert!(thread.join().is_err());

    let failed = format!("{:?}", panics::verdict(ExitCode::SUCCESS));
    assert_eq!(failed, format!("{:?}", ExitCode::FAILURE));
}
