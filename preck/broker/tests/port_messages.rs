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

/// The queue to the process that receives what was kept for a port.
#[cfg(target_os = "linux")]
mod queue {
    use std::sync::{Arc, Once};
    use std::thread;
    use std::time::{Duration, Instant};

    use ipc_channel::ipc::{self, IpcReceiver, IpcSender};
    use preck_broker::{DESCRIPTORS_OF_A_SENDER, MOST_UNSENT_PORT_BYTES, ProcessRecord};
    use serde::{Deserialize, Serialize, Serializer};
    use servo_base::generic_channel::{
        GenericSharedMemory, note_port_message, proxy_ipc_sender, use_ipc,
    };
    use servo_config::opts::{self, Opts};

    /// What the first process sends into a port router, as the queue sees it.
    #[derive(Debug, Deserialize, Serialize)]
    enum Sent {
        Answer(Vec<u8>),
        /// A message of a port, with its place in the order and a picture.
        Port(
            #[serde(serialize_with = "of_a_port")] usize,
            GenericSharedMemory,
        ),
    }

    /// As `PortMessageTask` says what it is.
    fn of_a_port<S: Serializer>(place: &usize, serializer: S) -> Result<S::Ok, S::Error> {
        note_port_message();
        place.serialize(serializer)
    }

    const MIB: usize = 1024 * 1024;

    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "waited for {what} for 20 seconds"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// A sender that the first process answers into, for a process that has not started to read:
    /// the writer stands in a first answer that is larger than the socket's buffer.
    fn not_reading(record: &Arc<ProcessRecord>) -> (IpcSender<Sent>, IpcReceiver<Sent>) {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            opts::initialize_options(Opts {
                multiprocess: true,
                ..Opts::default()
            });
        });
        assert!(use_ipc(), "the channels are between processes");
        let (theirs, unread) = ipc::channel::<Sent>().expect("a channel");
        let ours = proxy_ipc_sender(&record.answers().scope_of("test"), theirs).expect("admitted");
        ours.send(Sent::Answer(vec![0; 4 * MIB])).expect("sent");
        wait_until("the first answer to be queued", || {
            record.answers().unsent() == 1
        });
        (ours, unread)
    }

    /// A hand-over is one message of up to 512 MiB and others behind it: the 32 MiB of the other
    /// answers must not drop them.
    #[test]
    fn port_messages_wait_beside_the_other_answers() {
        let record = ProcessRecord::quiet("process");
        let answers = record.answers();
        let (ours, unread) = not_reading(&record);
        let picture = GenericSharedMemory::from_byte(1, 12 * MIB);
        for place in 0..4 {
            ours.send(Sent::Port(place, picture.clone())).expect("sent");
        }
        ours.send(Sent::Answer(vec![1; MIB])).expect("sent");
        wait_until("all to be queued or dropped", || {
            answers.unsent() + answers.dropped() == 6
        });
        assert_eq!(answers.dropped(), 0);
        assert!(answers.unsent_port_bytes() >= 48 * MIB);
        assert!(answers.unsent_bytes() < 6 * MIB);
        // Each picture is still a descriptor of the first process.
        assert_eq!(answers.descriptors(), DESCRIPTORS_OF_A_SENDER + 4);

        assert!(matches!(unread.recv(), Ok(Sent::Answer(answer)) if answer.len() == 4 * MIB));
        for place in 0..4 {
            assert!(matches!(unread.recv(), Ok(Sent::Port(at, _)) if at == place));
        }
        assert!(matches!(unread.recv(), Ok(Sent::Answer(answer)) if answer.len() == MIB));
        wait_until("the queue to be empty, and what it held given back", || {
            answers.unsent() == 0 &&
                answers.unsent_port_bytes() == 0 &&
                answers.descriptors() == DESCRIPTORS_OF_A_SENDER
        });
    }

    #[test]
    fn the_port_messages_that_wait_to_be_read_are_bounded() {
        let record = ProcessRecord::quiet("process");
        let answers = record.answers();
        let (ours, _unread) = not_reading(&record);
        let picture = GenericSharedMemory::from_byte(1, 100 * MIB);
        for place in 0..6 {
            ours.send(Sent::Port(place, picture.clone())).expect("sent");
        }
        wait_until("all to be queued or dropped", || {
            answers.unsent() + answers.dropped() == 7
        });
        assert_eq!(answers.dropped(), 1);
        assert!(answers.unsent_port_bytes() <= MOST_UNSENT_PORT_BYTES);
    }
}
