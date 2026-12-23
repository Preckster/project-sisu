// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! For the page tests: with `PRECK_SHELL_TEST_MULTIPROCESS` set, the engine of the test runs its
//! pages in content processes, as `preck-shell --multiprocess` does. A test program cannot be a
//! content process itself, so they are `preck-shell`.

/// Called before the engine is started.
pub fn as_asked() {
    if std::env::var_os("PRECK_SHELL_TEST_MULTIPROCESS").is_some() {
        preck_shell::engine::run_pages_in_content_processes(Some(
            env!("CARGO_BIN_EXE_preck-shell").into(),
        ));
    }
}
