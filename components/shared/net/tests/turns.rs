// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whose turn it is among the requests of a content process (#532).

use std::time::{Duration, Instant};

use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Destination, Referrer, RequestBuilder, RequestId, RequestMode};
use net_traits::turns::{MOST_FETCHES_AHEAD, MOST_WAIT_FOR_AN_ANSWER, Turns, goes_ahead};
use servo_url::ServoUrl;

#[test]
fn requests_over_the_most_wait_in_order() {
    let now = Instant::now();
    let ids: Vec<RequestId> = (0..5).map(|_| RequestId::default()).collect();
    let mut turns = Turns::new(2);
    assert_eq!(turns.arrive(ids[0], 0, false, now), Some(0));
    assert_eq!(turns.arrive(ids[1], 1, false, now), Some(1));
    for (index, id) in ids.iter().enumerate().skip(2) {
        assert_eq!(turns.arrive(*id, index, false, now), None);
    }
    // An end that was not counted frees nothing.
    assert!(turns.end(&[RequestId::default()], now).is_empty());
    assert_eq!(turns.end(&[ids[1]], now), vec![2]);
    // What leaves the queue is not started, and is not counted.
    assert_eq!(turns.leave(&[ids[3], ids[0]]), vec![(ids[3], 3)]);
    assert_eq!(turns.end(&[ids[0], ids[2]], now), vec![4]);
    // A second end of the same request frees nothing more.
    assert!(turns.end(&[ids[0]], now).is_empty());
    assert_eq!(turns.arrive(ids[0], 0, false, now), Some(0));
    assert_eq!(turns.arrive(ids[1], 1, false, now), None);
}

#[test]
fn a_request_without_any_answer_stops_counting() {
    let start = Instant::now();
    let second = Duration::from_secs(1);
    let ids: Vec<RequestId> = (0..5).map(|_| RequestId::default()).collect();
    let mut turns = Turns::new(2);
    assert_eq!(turns.arrive(ids[0], 0, false, start), Some(0));
    assert_eq!(turns.arrive(ids[1], 1, false, start + second), Some(1));
    // Nothing waits, so there is nothing to wake up for.
    assert_eq!(turns.next_expiry(), None);
    for (index, id) in ids.iter().enumerate().skip(2) {
        assert_eq!(turns.arrive(*id, index, false, start + second), None);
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

#[test]
fn only_navigations_and_blocked_threads_go_ahead() {
    let request = || {
        let url = ServoUrl::parse("http://own.example/").unwrap();
        RequestBuilder::new(
            None,
            UrlWithBlobClaim::for_url(url).unwrap(),
            Referrer::NoReferrer,
        )
    };
    // A synchronous XMLHttpRequest, and a navigation.
    assert!(goes_ahead(&request().synchronous(true)));
    assert!(goes_ahead(&request().mode(RequestMode::Navigate)));
    // A page's icon (`synchronous`, and no thread waits), a `keepalive` request, any other.
    assert!(!goes_ahead(
        &request()
            .synchronous(true)
            .destination(Destination::Image)
    ));
    assert!(!goes_ahead(&request().keep_alive(true)));
    assert!(!goes_ahead(&request()));
}

#[test]
fn those_that_go_ahead_have_a_few_places_more_and_go_first() {
    let now = Instant::now();
    let ids: Vec<RequestId> = (0..MOST_FETCHES_AHEAD + 4)
        .map(|_| RequestId::default())
        .collect();
    let mut turns = Turns::new(1);
    assert_eq!(turns.arrive(ids[0], 0, false, now), Some(0));
    assert_eq!(turns.arrive(ids[1], 1, false, now), None);
    for index in 2..MOST_FETCHES_AHEAD + 2 {
        assert_eq!(turns.arrive(ids[index], index, true, now), Some(index));
    }
    let (first, second) = (MOST_FETCHES_AHEAD + 2, MOST_FETCHES_AHEAD + 3);
    assert_eq!(turns.arrive(ids[first], first, true, now), None);
    assert_eq!(turns.arrive(ids[second], second, true, now), None);
    // The one that goes ahead starts, not the one that waited longer.
    assert_eq!(turns.end(&[ids[0]], now), vec![first]);
    assert_eq!(turns.leave(&[ids[second]]), vec![(ids[second], second)]);
    // The other starts only when fewer than the most are under way.
    assert!(turns.end(&[ids[2]], now).is_empty());
}
