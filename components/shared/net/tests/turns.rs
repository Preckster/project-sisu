// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whose turn it is among the requests of a content process (#532).

use net_traits::request::RequestId;
use net_traits::turns::Turns;

#[test]
fn requests_over_the_most_wait_in_order() {
    let ids: Vec<RequestId> = (0..5).map(|_| RequestId::default()).collect();
    let mut turns = Turns::new(2);
    assert_eq!(turns.arrive(ids[0], 0), Some(0));
    assert_eq!(turns.arrive(ids[1], 1), Some(1));
    for (index, id) in ids.iter().enumerate().skip(2) {
        assert_eq!(turns.arrive(*id, index), None);
    }
    // An end that was not counted frees nothing.
    assert!(turns.end(&[RequestId::default()]).is_empty());
    assert_eq!(turns.end(&[ids[1]]), vec![2]);
    // What leaves the queue is not started, and is not counted.
    assert_eq!(turns.leave(&[ids[3], ids[0]]), vec![(ids[3], 3)]);
    assert_eq!(turns.end(&[ids[0], ids[2]]), vec![4]);
    // A second end of the same request frees nothing more.
    assert!(turns.end(&[ids[0]]).is_empty());
    assert_eq!(turns.arrive(ids[0], 0), Some(0));
    assert_eq!(turns.arrive(ids[1], 1), None);
}
