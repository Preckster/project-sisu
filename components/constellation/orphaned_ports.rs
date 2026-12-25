// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which ports that are on their way are to be given up, and when (check 56, #728,
//! docs/design/process-broker/728-messages-for-a-port.md). The caller says what the time is.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use rustc_hash::{FxHashMap, FxHashSet};
use servo_base::id::{MessagePortId, ScriptEventLoopId};

/// How long after its sender's process has ended a port may still arrive: the message that
/// carries it may be on its way to a page that is busy.
pub(crate) const WAIT_FOR_AN_ORPHANED_PORT: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub(crate) struct OrphanedPorts {
    /// The event loops whose process has ended, of which there is one for each process.
    ended: FxHashSet<ScriptEventLoopId>,
    /// The time of each port that is to be given up.
    due: FxHashMap<MessagePortId, Instant>,
    /// The same, the earliest first. An entry whose time is not the one in `due` is of an
    /// earlier sending of the port and says nothing.
    queue: VecDeque<(Instant, MessagePortId)>,
}

impl OrphanedPorts {
    /// `port` has been sent off, by `owner` if it is known whose the message was. Nobody is left
    /// to see to a port of an unknown owner, or of one that has ended.
    pub(crate) fn shipped(
        &mut self,
        port: MessagePortId,
        owner: Option<ScriptEventLoopId>,
        now: Instant,
    ) {
        // What was to happen to it was about the time before.
        self.due.remove(&port);
        if owner.is_none_or(|owner| self.ended.contains(&owner)) {
            self.give_up_later(port, now);
        }
    }

    /// The process of `owner` has ended. `waiting` are the ports that it sent off and that have
    /// not arrived.
    pub(crate) fn owner_ended(
        &mut self,
        owner: ScriptEventLoopId,
        waiting: impl IntoIterator<Item = MessagePortId>,
        now: Instant,
    ) {
        self.ended.insert(owner);
        for port in waiting {
            self.give_up_later(port, now);
        }
    }

    fn give_up_later(&mut self, port: MessagePortId, now: Instant) {
        let due = now + WAIT_FOR_AN_ORPHANED_PORT;
        self.due.insert(port, due);
        self.queue.push_back((due, port));
    }

    /// When [`take_due`](OrphanedPorts::take_due) has something to look at next.
    pub(crate) fn next_due(&self) -> Option<Instant> {
        self.queue.front().map(|(due, _)| *due)
    }

    /// The ports whose time has passed and that are still `waiting`: one that has arrived
    /// meanwhile is left alone.
    pub(crate) fn take_due(
        &mut self,
        now: Instant,
        waiting: impl Fn(MessagePortId) -> bool,
    ) -> Vec<MessagePortId> {
        let mut ports = Vec::new();
        while let Some(&(due, port)) = self.queue.front() {
            if due > now {
                break;
            }
            self.queue.pop_front();
            if self.due.get(&port) != Some(&due) {
                continue;
            }
            self.due.remove(&port);
            if waiting(port) {
                ports.push(port);
            }
        }
        ports
    }
}

#[cfg(test)]
mod tests {
    use servo_base::id::{PipelineNamespace, PipelineNamespaceId};

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn port() -> MessagePortId {
        PipelineNamespace::install(PipelineNamespaceId(1));
        MessagePortId::new()
    }

    #[test]
    fn the_ports_of_an_ended_owner_are_given_up_after_the_wait() {
        let (mut ports, port, start) = (OrphanedPorts::default(), port(), Instant::now());
        let owner = ScriptEventLoopId::new();
        ports.shipped(port, Some(owner), start);
        // Its owner lives: nothing is to happen.
        assert_eq!(ports.next_due(), None);

        ports.owner_ended(owner, [port], start);
        assert_eq!(ports.next_due(), Some(start + WAIT_FOR_AN_ORPHANED_PORT));
        let early = start + WAIT_FOR_AN_ORPHANED_PORT - SECOND;
        assert!(ports.take_due(early, |_| true).is_empty());
        let due = start + WAIT_FOR_AN_ORPHANED_PORT;
        assert_eq!(ports.take_due(due, |_| true), [port]);
        assert_eq!(ports.next_due(), None);
    }

    #[test]
    fn a_port_of_an_unknown_owner_is_given_up_after_the_wait() {
        let (mut ports, port, start) = (OrphanedPorts::default(), port(), Instant::now());
        ports.shipped(port, None, start);
        let due = start + WAIT_FOR_AN_ORPHANED_PORT;
        assert_eq!(ports.take_due(due, |_| true), [port]);
    }

    #[test]
    fn a_port_shipped_after_its_owner_has_ended_is_given_up_after_the_wait() {
        let (mut ports, port, start) = (OrphanedPorts::default(), port(), Instant::now());
        let owner = ScriptEventLoopId::new();
        ports.owner_ended(owner, [], start);
        ports.shipped(port, Some(owner), start + SECOND);
        let due = start + SECOND + WAIT_FOR_AN_ORPHANED_PORT;
        assert_eq!(ports.take_due(due, |_| true), [port]);
    }

    #[test]
    fn a_port_that_has_arrived_meanwhile_is_left_alone() {
        let (mut ports, port, start) = (OrphanedPorts::default(), port(), Instant::now());
        ports.shipped(port, None, start);
        let due = start + WAIT_FOR_AN_ORPHANED_PORT;
        assert!(ports.take_due(due, |_| false).is_empty());

        // Arrived, and sent off again by one that lives: the first time counts no more.
        ports.shipped(port, None, start);
        ports.shipped(port, Some(ScriptEventLoopId::new()), start + SECOND);
        assert!(ports.take_due(due, |_| true).is_empty());

        // Or by one of an unknown owner: it has the full wait from then.
        ports.shipped(port, None, start);
        ports.shipped(port, None, start + SECOND);
        assert!(ports.take_due(due, |_| true).is_empty());
        assert_eq!(ports.take_due(due + SECOND, |_| true), [port]);
    }
}
