// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the child of the tests does to the descriptors in flight (F37, issue #511): it fills
//! sockets that nobody reads with messages that each carry a descriptor, as a content process that
//! has been taken over could, or it tries to send one descriptor and says what came of it.

use std::fmt::Write as _;

use ipc_channel::ipc::{self, IpcSender};

/// The variable that says what the child is to do: `flood` or `send`. Without it, nothing.
pub const MODE_VARIABLE: &str = "PRECK_TEST_CHILD_DESCRIPTORS";

/// The soft and hard limit on open descriptors that this process runs under, as Linux says.
fn limits() -> String {
    let text = std::fs::read_to_string("/proc/self/limits").unwrap_or_default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Max open files") {
            let mut numbers = rest.split_whitespace();
            let soft = numbers.next().unwrap_or("?");
            let hard = numbers.next().unwrap_or("?");
            return format!("soft={soft} hard={hard}");
        }
    }
    "soft=? hard=?".to_owned()
}

/// Send messages that each carry one descriptor into channels that nobody reads, until the system
/// refuses. The messages stay in flight for as long as the channels are open, which is until this
/// process ends.
fn flood() -> String {
    let (carried, kept) = ipc::channel::<()>().expect("a channel whose sender is carried");
    let mut channels = Vec::new();
    let mut in_flight = 0usize;
    let ended = 'flood: loop {
        let (sender, receiver) = match ipc::channel::<IpcSender<()>>() {
            Ok(channel) => channel,
            Err(error) => break format!("no more channels: {error}"),
        };
        // A socket takes about two hundred small messages before it is full, so a hundred.
        for _ in 0..100 {
            match sender.send(carried.clone()) {
                Ok(()) => in_flight += 1,
                Err(error) => {
                    channels.push((sender, receiver));
                    break 'flood format!("{error:?}");
                },
            }
        }
        // The receiving end stays open: closing it would let the descriptors go.
        channels.push((sender, receiver));
        if in_flight > 100_000 {
            break "the system never refused".to_owned();
        }
    };
    std::mem::forget(channels);
    std::mem::forget(kept);
    format!("in_flight={in_flight} ended={ended}")
}

/// Try to send one descriptor, as the first process does when it answers with a sender.
fn send_one() -> String {
    let (sender, receiver) = ipc::channel::<IpcSender<()>>().expect("a channel");
    let (carried, kept) = ipc::channel::<()>().expect("a channel whose sender is carried");
    let result = match sender.send(carried) {
        Ok(()) => "sent".to_owned(),
        Err(error) => format!("{error:?}"),
    };
    drop((receiver, kept));
    format!("one={result}")
}

/// What the child says of its descriptors, when the variable asks for something.
pub fn report() -> Option<String> {
    let mode = std::env::var(MODE_VARIABLE).ok()?;
    let mut text = String::new();
    let _ = write!(text, " {}", limits());
    match mode.as_str() {
        "flood" => {
            let _ = write!(text, " {}", flood());
        },
        "send" => {
            let _ = write!(text, " {}", send_one());
        },
        _ => return None,
    }
    Some(text)
}
