/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use script::test::held_responses::{HELD_MESSAGE_COST, HELD_RESPONSE_LIMIT, HeldResponses};

/// A message here is the count of the bytes that it carries.
fn size(message: &usize) -> usize {
    *message
}

#[test]
fn held_messages_come_out_in_order_and_are_counted() {
    let mut held = HeldResponses::default();
    assert!(held.push(1, 10, 10));
    assert!(held.push(1, 20, 20));
    assert_eq!(held.counted(&1), 30 + 2 * HELD_MESSAGE_COST);
    assert_eq!(held.pop(&1, size), Some(10));
    assert_eq!(held.counted(&1), 20 + HELD_MESSAGE_COST);
    assert_eq!(held.pop(&1, size), Some(20));
    assert_eq!(held.pop(&1, size), None);
    assert_eq!(held.counted(&1), 0);
}

#[test]
fn past_the_limit_nothing_of_that_document_is_kept() {
    let mut held = HeldResponses::default();
    let most = HELD_RESPONSE_LIMIT - HELD_MESSAGE_COST;
    assert!(held.push(1, most, most));
    assert!(held.push(2, 5, 5));
    assert!(!held.push(1, 1, 1));
    assert_eq!(held.counted(&1), 0);
    assert_eq!(held.pop(&1, size), None);
    assert_eq!(held.counted(&2), 5 + HELD_MESSAGE_COST);
}

#[test]
fn many_small_messages_reach_the_limit_too() {
    let mut held = HeldResponses::default();
    let kept = (0..HELD_RESPONSE_LIMIT)
        .take_while(|_| held.push(1, 1, 1))
        .count();
    assert!((1..=4096).contains(&kept), "kept {kept} messages");
}

#[test]
fn a_removed_document_has_nothing() {
    let mut held = HeldResponses::default();
    assert!(held.push(1, 10, 10));
    held.remove(&1);
    assert_eq!(held.counted(&1), 0);
    assert_eq!(held.pop(&1, size), None);
}
