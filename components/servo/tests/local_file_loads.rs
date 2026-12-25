// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who may open a local file (issue #1356), with one process. The same with several is in
//! `multiprocess/local_file_loads.rs`.

mod common;
#[path = "local_file_loads/scenario.rs"]
mod scenario;

#[test]
fn test_only_a_local_file_opens_a_local_file() {
    scenario::only_a_local_file_opens_a_local_file(common::ServoTest::new());
}
