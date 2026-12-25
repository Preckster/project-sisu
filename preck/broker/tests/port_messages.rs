// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 56: what waits for a port is bounded for each content process (#728).

use std::sync::Arc;

use preck_broker::{
    AnswerBounds, DESCRIPTORS_OF_A_PROCESS, DescriptorBudget, MOST_WAITING_PORT_BYTES,
    MOST_WAITING_PORT_MESSAGES, ProcessRecord,
};

fn process(budget: &Arc<DescriptorBudget>) -> Arc<ProcessRecord> {
    ProcessRecord::quiet_with_budget("process", AnswerBounds::default(), Arc::clone(budget))
}

#[test]
fn the_number_of_waiting_messages_is_bounded_for_each_process() {
    let budget = DescriptorBudget::unlimited();
    let (one, other) = (process(&budget), process(&budget));
    let mut held: Vec<_> = (0..MOST_WAITING_PORT_MESSAGES)
        .map(|_| one.hold_port_message(100, 0).expect("within the bound"))
        .collect();
    assert!(one.hold_port_message(100, 0).is_none());
    assert_eq!(one.refusals().len(), 1);
    // The other process has its own.
    assert!(other.hold_port_message(100, 0).is_some());
    // What has arrived makes room.
    held.pop();
    assert!(one.hold_port_message(100, 0).is_some());
}

#[test]
fn the_bytes_of_waiting_messages_are_bounded() {
    let record = process(&DescriptorBudget::unlimited());
    let held = record
        .hold_port_message(MOST_WAITING_PORT_BYTES - 1, 0)
        .expect("within the bound");
    assert!(record.hold_port_message(2, 0).is_none());
    assert!(record.hold_port_message(usize::MAX, 0).is_none());
    assert!(record.hold_port_message(1, 0).is_some());
    drop(held);
    assert!(
        record
            .hold_port_message(MOST_WAITING_PORT_BYTES, 0)
            .is_some()
    );
}

/// Each picture is a descriptor of the first process, out of the budget of #532.
#[test]
fn the_shared_memory_of_waiting_messages_is_in_the_budget() {
    let budget = DescriptorBudget::for_limit(8192);
    let record = process(&budget);
    let before = budget.used();
    assert_eq!(before, DESCRIPTORS_OF_A_PROCESS);
    let held: Vec<_> = std::iter::from_fn(|| record.hold_port_message(10, 1))
        .take(MOST_WAITING_PORT_MESSAGES)
        .collect();
    // One process alone has the shared half, and a part of what is above it.
    assert!(held.len() >= 3000, "{}", held.len());
    assert!(held.len() < budget.most(), "{}", held.len());
    assert_eq!(budget.used(), before + held.len());
    // A message without a picture still waits, and another process has its share.
    assert!(record.hold_port_message(10, 0).is_some());
    assert!(process(&budget).hold_port_message(10, 100).is_some());
    drop(held);
    assert_eq!(budget.used(), DESCRIPTORS_OF_A_PROCESS);
}
