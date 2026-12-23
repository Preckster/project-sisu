// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whose turn it is among the requests of a content process (#532).

use std::time::{Duration, Instant};

use net_traits::request::RequestId;
use net_traits::turns::{MOST_WAIT_FOR_AN_ANSWER, Turns};

#[test]
fn requests_over_the_most_wait_in_order() {
    let now = Instant::now();
    let ids: Vec<RequestId> = (0..5).map(|_| RequestId::default()).collect();
    let mut turns = Turns::new(2);
    assert_eq!(turns.arrive(ids[0], 0, now), Some(0));
    assert_eq!(turns.arrive(ids[1], 1, now), Some(1));
    for (index, id) in ids.iter().enumerate().skip(2) {
        assert_eq!(turns.arrive(*id, index, now), None);
    }
    // An end that was not counted frees nothing.
    assert!(turns.end(&[RequestId::default()], now).is_empty());
    assert_eq!(turns.end(&[ids[1]], now), vec![2]);
    // What leaves the queue is not started, and is not counted.
    assert_eq!(turns.leave(&[ids[3], ids[0]]), vec![(ids[3], 3)]);
    assert_eq!(turns.end(&[ids[0], ids[2]], now), vec![4]);
    // A second end of the same request frees nothing more.
    assert!(turns.end(&[ids[0]], now).is_empty());
    assert_eq!(turns.arrive(ids[0], 0, now), Some(0));
    assert_eq!(turns.arrive(ids[1], 1, now), None);
}

#[test]
fn a_request_without_any_answer_stops_counting() {
    let start = Instant::now();
    let second = Duration::from_secs(1);
    let ids: Vec<RequestId> = (0..5).map(|_| RequestId::default()).collect();
    let mut turns = Turns::new(2);
    assert_eq!(turns.arrive(ids[0], 0, start), Some(0));
    assert_eq!(turns.arrive(ids[1], 1, start + second), Some(1));
    // Nothing waits, so there is nothing to wake up for.
    assert_eq!(turns.next_expiry(), None);
    for (index, id) in ids.iter().enumerate().skip(2) {
        assert_eq!(turns.arrive(*id, index, start + second), None);
    }
    // The second has had an answer: only the first can be lost.
    turns.answered(ids[1]);
    let due = start + MOST_WAIT_FOR_AN_ANSWER;
    assert_eq!(turns.next_expiry(), Some(due));
    assert!(turns.expire(due - second).is_empty());
    assert_eq!(turns.expire(due), vec![2]);
    // The one that started now has its full time.
    assert_eq!(turns.next_expiry(), Some(due + MOST_WAIT_FOR_AN_ANSWER));
    // One that has had an answer keeps its turn however long it takes.
    assert_eq!(turns.expire(due + 10 * MOST_WAIT_FOR_AN_ANSWER), vec![3]);
    // The late end of one that no longer counts frees nothing.
    assert!(turns.end(&[ids[0]], due).is_empty());
}
