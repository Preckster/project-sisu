/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use script::test::held_responses::{HELD_RESPONSE_LIMIT, HeldResponses};

/// A message here is the count of the bytes that it carries.
fn size(message: &usize) -> usize {
    *message
}

#[test]
fn held_messages_come_out_in_order_and_are_counted() {
    let mut held = HeldResponses::default();
    assert!(held.push(1, 10, 10));
    assert!(held.push(1, 20, 20));
    assert_eq!(held.bytes(&1), 30);
    assert_eq!(held.pop(&1, size), Some(10));
    assert_eq!(held.bytes(&1), 20);
    assert_eq!(held.pop(&1, size), Some(20));
    assert_eq!(held.pop(&1, size), None);
    assert_eq!(held.bytes(&1), 0);
}

#[test]
fn past_the_limit_nothing_of_that_document_is_kept() {
    let mut held = HeldResponses::default();
    assert!(held.push(1, HELD_RESPONSE_LIMIT, HELD_RESPONSE_LIMIT));
    assert!(held.push(2, 5, 5));
    assert!(!held.push(1, 1, 1));
    assert_eq!(held.bytes(&1), 0);
    assert_eq!(held.pop(&1, size), None);
    assert_eq!(held.bytes(&2), 5);
}

#[test]
fn a_removed_document_has_nothing() {
    let mut held = HeldResponses::default();
    assert!(held.push(1, 10, 10));
    held.remove(&1);
    assert_eq!(held.bytes(&1), 0);
    assert_eq!(held.pop(&1, size), None);
}
