// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use script::test::service_worker::takes_worker_state;
use servo_url::ServoUrl;

/// A page can have been told under the origin that it was at before a redirect.
#[test]
fn a_worker_state_is_for_a_document_of_its_origin() {
    let origin = |url| ServoUrl::parse(url).expect("A URL").origin();
    let worker = origin("https://a.example/");
    assert!(takes_worker_state(Some(&worker), &worker));
    assert!(!takes_worker_state(
        Some(&origin("https://b.example/")),
        &worker
    ));
    assert!(!takes_worker_state(
        Some(&origin("data:text/html,")),
        &worker
    ));
    assert!(!takes_worker_state(None, &worker));
}
