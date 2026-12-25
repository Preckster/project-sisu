// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What waits for a message port that is on its way, for each content process (check 56, #728).
//!
//! The constellation keeps the messages for such a port until the port arrives, which a process
//! that was taken over need never let happen. So each message that is kept is counted against the
//! process that keeps the port on its way (the one that posted it, if that is not known): one of
//! [`MOST_WAITING_PORT_MESSAGES`], its bytes of [`MOST_WAITING_PORT_BYTES`], and one descriptor
//! of the [`crate::DescriptorBudget`] for each piece of shared memory in it (a picture). A message
//! that does not fit is refused.
//!
//! The messages of an honest page wait too: those to a worker or a frame that has not yet taken
//! its port, for as long as its script takes to load.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::budget::HeldDescriptors;
use crate::constellation::CHANNEL;
use crate::record::ProcessRecord;

/// How many messages may be counted against one process at once while they wait for ports.
pub const MOST_WAITING_PORT_MESSAGES: usize = 16 * 1024;

/// How many bytes the waiting messages counted against one process hold at once, their shared
/// memory included:
/// 16 pictures of 3840 by 2160 pixels, or 2,048 tiles of 256 by 256.
pub const MOST_WAITING_PORT_BYTES: usize = 512 * 1024 * 1024;

/// What one process has waiting.
#[derive(Debug, Default)]
pub(crate) struct WaitingPortMessages {
    messages: AtomicUsize,
    bytes: AtomicUsize,
}

/// One message that waits for a port, counted until this is dropped.
#[derive(Debug)]
pub struct HeldPortMessage {
    waiting: Arc<WaitingPortMessages>,
    bytes: usize,
    _descriptors: Option<HeldDescriptors>,
}

impl Drop for HeldPortMessage {
    fn drop(&mut self) {
        self.waiting.messages.fetch_sub(1, Ordering::Relaxed);
        self.waiting.bytes.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

impl ProcessRecord {
    /// Count against this process one message that is to wait for a port: `bytes` with its shared
    /// memory, of which there are `shared` pieces, a descriptor each. `None` if it does not fit:
    /// the refusal is recorded, and is not one of those that end a process (check 50).
    pub fn hold_port_message(&self, bytes: usize, shared: usize) -> Option<HeldPortMessage> {
        let waiting = self.answers().waiting_port_messages();
        let refuse = |reason: String| {
            self.refuse_asked(CHANNEL, "RerouteMessagePort", reason);
            None
        };
        // The constellation's thread alone takes these, so a check and then an addition is
        // enough; others only give back.
        let messages = waiting.messages.load(Ordering::Relaxed);
        let held = waiting.bytes.load(Ordering::Relaxed);
        if messages >= MOST_WAITING_PORT_MESSAGES ||
            bytes > MOST_WAITING_PORT_BYTES.saturating_sub(held)
        {
            return refuse(format!(
                "{messages} messages of {held} bytes wait for ports already, and one of {bytes} \
                 bytes does not fit"
            ));
        }
        // A message without shared memory takes no descriptor, also when the process has all of
        // its share of them.
        let descriptors = match (shared > 0).then(|| self.answers().hold_descriptors(shared)) {
            None => None,
            Some(Ok(descriptors)) => Some(descriptors),
            Some(Err(reason)) => return refuse(reason),
        };
        waiting.messages.fetch_add(1, Ordering::Relaxed);
        waiting.bytes.fetch_add(bytes, Ordering::Relaxed);
        Some(HeldPortMessage {
            waiting: Arc::clone(waiting),
            bytes,
            _descriptors: descriptors,
        })
    }
}
