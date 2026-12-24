// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 50: what a page's script can make an honest engine send, however often, is refused and
//! does not end the process.

use std::time::Duration;

use preck_broker::{MOST_REFUSALS_IN_WINDOW, ProcessRecord};

/// Call `ask`, which sends one message that must be refused, twice as often as ends a process
/// for breaking the rules; the process is not to be ended for it.
pub fn never_ends(record: &ProcessRecord, mut ask: impl FnMut()) {
    let before = record.refused();
    let times = 2 * MOST_REFUSALS_IN_WINDOW;
    for _ in 0..times {
        ask();
    }
    assert_eq!(record.refused(), before + times);
    assert_eq!(record.why_to_end(Duration::from_secs(60)), None);
}
