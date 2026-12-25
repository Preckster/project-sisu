// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who may open a local file (issue #1356), with the process split.

use servo_config::opts;

use crate::common::ServoTest;

#[path = "../local_file_loads/scenario.rs"]
mod scenario;

tests![test_only_a_local_file_opens_a_local_file_in_several_processes];

fn test_only_a_local_file_opens_a_local_file_in_several_processes() {
    scenario::only_a_local_file_opens_a_local_file(ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        builder.opts(opts)
    }));
}
