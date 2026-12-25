// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Links whose address a new tab cannot have (issue #1344), with the process split.

use servo_config::opts;

use crate::common::ServoTest;

#[path = "../unopenable_link/scenario.rs"]
mod scenario;

tests![test_links_that_a_new_tab_cannot_have_in_several_processes];

fn test_links_that_a_new_tab_cannot_have_in_several_processes() {
    scenario::links_that_a_new_tab_cannot_have(ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        builder.opts(opts)
    }));
}
