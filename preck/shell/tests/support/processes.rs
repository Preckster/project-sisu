// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! For the page tests: with `PRECK_SHELL_TEST_MULTIPROCESS` set, the engine of the test runs its
//! pages in content processes, as `preck-shell --multiprocess` does. A test program cannot be a
//! content process itself, so they are `preck-shell`. With `PRECK_SHELL_TEST_SANDBOX` set too,
//! they run under the system's lockdown.

/// Whether the pages run in content processes. A test leaves out what does not yet work that way,
/// and says at that place what it is.
#[allow(dead_code)]
pub fn asked() -> bool {
    std::env::var_os("PRECK_SHELL_TEST_MULTIPROCESS").is_some()
}

/// Called before the engine is started.
pub fn as_asked() {
    if asked() {
        preck_shell::engine::run_pages_in_content_processes(Some(
            env!("CARGO_BIN_EXE_preck-shell").into(),
        ));
        if std::env::var_os("PRECK_SHELL_TEST_SANDBOX").is_some() {
            preck_shell::engine::lock_down_content_processes();
        }
    }
}
