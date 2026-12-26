// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a message port is on its way, and which global was last given what waited for it
//! (docs/design/process-broker/1600-port-returns.md).

use log::warn;
#[cfg(feature = "multiprocess")]
use preck_broker::ProcessRecord;
use servo_base::id::{MessagePortId, MessagePortRouterId, ScriptEventLoopId};

use crate::port_backlog::{PortBacklog, PortSender};

#[derive(Debug)]
/// Info related to a message-port tracked by the constellation.
pub(crate) struct MessagePortInfo {
    /// The current state of the messageport.
    pub(crate) state: TransferState,

    /// The id of the entangled port, if any.
    pub(crate) entangled_with: Option<MessagePortId>,

    /// The event loop that last sent the port off: a port that is never finished ends with it.
    pub(crate) sent_off_by: Option<ScriptEventLoopId>,

    /// While messages are kept for the port: the process that keeps it on its way, which they
    /// are counted against. Held from the sending, since the event loop goes with its last
    /// page and the port may stay on its way for longer.
    pub(crate) keeper: Option<PortSender>,
}

impl MessagePortInfo {
    /// A message of `sent_off_by`, whose process is `keeper`, carries the port. If messages are
    /// kept for it from now on, notes both and says so. A port that already waits is left as its
    /// sending noted it. Also the router whose request is dropped, as in
    /// [`TransferState::shipped`].
    pub(crate) fn carried(
        &mut self,
        sent_off_by: Option<ScriptEventLoopId>,
        keeper: &Option<PortSender>,
    ) -> (bool, Option<MessagePortRouterId>) {
        let (starts_to_wait, dropped) = self.state.carried();
        if starts_to_wait {
            self.sent_off_by = sent_off_by;
            self.keeper = keeper.clone();
        }
        (starts_to_wait, dropped)
    }
}

#[derive(Debug)]
/// The state used by MessagePortInfo to represent the various states the port can be in.
pub(crate) enum TransferState {
    /// The port is currently managed by a given global,
    /// identified by its router id.
    Managed(MessagePortRouterId),
    /// The port is currently in-transfer,
    /// and incoming tasks should be buffered until it becomes managed again.
    TransferInProgress(PortBacklog),
    /// A global has requested the transfer to be completed,
    /// it's pending a confirmation of either failure or success to complete the transfer.
    /// What comes meanwhile is kept until then (#1760): a global that has not confirmed may
    /// have sent the port on, and would get it between the others.
    CompletionInProgress(MessagePortRouterId, PortBacklog),
    /// While a completion of a transfer was in progress, the port was shipped,
    /// hence the transfer failed to complete.
    /// We start buffering incoming messages,
    /// while awaiting the return of the previous buffer from the global
    /// that failed to complete the transfer, whose router this names.
    CompletionFailed(MessagePortRouterId, PortBacklog),
    /// While a completion failed, another global requested to complete the transfer.
    /// We are still buffering messages, and awaiting the return of the buffer from the global who failed.
    /// The first router is that of the global that asks, the second that of the one who failed.
    CompletionRequested(MessagePortRouterId, MessagePortRouterId, PortBacklog),
}

/// Refuse an answer about `port_id` that [`TransferState::may_answer`] does not take. It is
/// counted, but it is not one of the refusals that end a process (check 50): messages that nothing
/// holds to their sender yet (#1600) can change a port's record, so that an honest process's
/// answer is refused through nothing that it did.
#[cfg(feature = "multiprocess")]
pub(crate) fn refuse_answer(record: &ProcessRecord, port_id: MessagePortId) {
    record.refuse_asked(
        preck_broker::constellation::CHANNEL,
        "MessagePortTransferResult",
        format!("it answered for {port_id:?}, which it was not sent"),
    );
}

impl TransferState {
    /// Whether messages are kept for the port.
    #[cfg(feature = "multiprocess")]
    pub(crate) fn is_waiting(&self) -> bool {
        matches!(
            self,
            TransferState::TransferInProgress(_) |
                TransferState::CompletionInProgress(..) |
                TransferState::CompletionFailed(..) |
                TransferState::CompletionRequested(..)
        )
    }

    /// Whether an answer from this router about how a transfer ended is taken.
    pub(crate) fn may_answer(&self, router: MessagePortRouterId) -> bool {
        self.sent_to() == Some(router)
    }

    /// The router that was sent what waited for the port, and has not answered for it: the only
    /// one that may say how that transfer ended.
    fn sent_to(&self) -> Option<MessagePortRouterId> {
        match self {
            TransferState::CompletionInProgress(router, _) |
            TransferState::CompletionFailed(router, _) |
            TransferState::CompletionRequested(_, router, _) => Some(*router),
            TransferState::Managed(_) | TransferState::TransferInProgress(_) => None,
        }
    }

    /// The global of `router` asks to take the port. What waits for it, if it is to be sent
    /// now: else a global that was sent it has not answered yet, or nothing is to be done, and
    /// the state stays one in which the port is kept.
    pub(crate) fn asked(&mut self, router: MessagePortRouterId) -> Option<PortBacklog> {
        match self {
            TransferState::TransferInProgress(buffer) => {
                let buffer = std::mem::take(buffer);
                *self = TransferState::CompletionInProgress(router, PortBacklog::default());
                return Some(buffer);
            },
            // Still awaiting the return of the buffer from the global that failed: note who
            // asks now.
            TransferState::CompletionFailed(sent_to, buffer) => {
                *self =
                    TransferState::CompletionRequested(router, *sent_to, std::mem::take(buffer));
            },
            TransferState::CompletionRequested(asker, ..) => *asker = router,
            TransferState::Managed(_) | TransferState::CompletionInProgress(..) => {
                warn!("Unexpected complete port transfer message received");
            },
        }
        None
    }

    /// A message carries the port: whoever sends it has given the port up, whether or not it
    /// has said so ([`Self::shipped`]) and whatever it has asked since. An honest page has said
    /// so, and then nothing is left to do. Whether the port starts to wait with this, and the
    /// router whose request is dropped.
    pub(crate) fn carried(&mut self) -> (bool, Option<MessagePortRouterId>) {
        let starts_to_wait = matches!(
            self,
            TransferState::Managed(_) | TransferState::CompletionInProgress(..)
        );
        let dropped = self.shipped();
        (starts_to_wait, dropped)
    }

    /// The port has been sent off. A request to take it that waits is that of the one who sends
    /// it off: it is dropped, and its router, which is to be told, is returned.
    pub(crate) fn shipped(&mut self) -> Option<MessagePortRouterId> {
        match self {
            // If shipped while managed, note the start of a transfer.
            TransferState::Managed(_) => {
                *self = TransferState::TransferInProgress(PortBacklog::default());
            },
            // If shipped while completion of a transfer was in progress,
            // the completion failed.
            // This will be followed by a MessagePortTransferFailed message,
            // containing the buffer we previously sent.
            TransferState::CompletionInProgress(router, buffer) => {
                *self = TransferState::CompletionFailed(*router, std::mem::take(buffer));
            },
            // Sent on again by one that was still to take it: a page may do so in the
            // task in which it got the port. What waits stays.
            TransferState::TransferInProgress(_) | TransferState::CompletionFailed(..) => {},
            TransferState::CompletionRequested(asker, sent_to, buffer) => {
                let asker = *asker;
                *self = TransferState::CompletionFailed(*sent_to, std::mem::take(buffer));
                return Some(asker);
            },
        }
        None
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "multiprocess")]
    use std::sync::Arc;

    use servo_base::id::{PipelineNamespace, PipelineNamespaceId};

    use super::*;

    #[test]
    fn only_the_router_that_was_sent_the_messages_answers_for_them() {
        PipelineNamespace::install(PipelineNamespaceId(1));
        let (first, second) = (MessagePortRouterId::new(), MessagePortRouterId::new());

        // No answer is out: none is taken, from whoever.
        for state in [
            TransferState::Managed(first),
            TransferState::TransferInProgress(PortBacklog::default()),
        ] {
            assert!(!state.may_answer(first), "{state:?}");
            assert!(!state.may_answer(second), "{state:?}");
        }

        // `first` was sent the messages. In the last state another global asks before `first`
        // has given them back.
        for state in [
            TransferState::CompletionInProgress(first, PortBacklog::default()),
            TransferState::CompletionFailed(first, PortBacklog::default()),
            TransferState::CompletionRequested(second, first, PortBacklog::default()),
        ] {
            assert!(state.may_answer(first), "{state:?}");
            assert!(!state.may_answer(second), "{state:?}");
        }

        // Sending the port on does not change who was sent the messages.
        let mut state = TransferState::Managed(first);
        state.shipped();
        assert!(!state.may_answer(first));
        let mut state = TransferState::CompletionInProgress(first, PortBacklog::default());
        state.shipped();
        assert!(state.may_answer(first));
        assert!(!state.may_answer(second));
    }

    #[test]
    fn a_request_to_take_a_port_never_loses_its_state() {
        PipelineNamespace::install(PipelineNamespaceId(3));
        let (first, second) = (MessagePortRouterId::new(), MessagePortRouterId::new());

        // A port that a global has, or is being given, stays with it.
        for mut state in [
            TransferState::Managed(first),
            TransferState::CompletionInProgress(first, PortBacklog::default()),
        ] {
            let before = format!("{state:?}");
            assert!(state.asked(second).is_none());
            assert_eq!(format!("{state:?}"), before);
        }

        let mut state = TransferState::TransferInProgress(PortBacklog::default());
        assert!(state.asked(first).is_some());
        assert!(matches!(state, TransferState::CompletionInProgress(router, _) if router == first));

        let mut state = TransferState::CompletionFailed(first, PortBacklog::default());
        assert!(state.asked(second).is_none());
        assert!(matches!(
            state,
            TransferState::CompletionRequested(asker, sent_to, _)
                if asker == second && sent_to == first
        ));
        assert!(state.asked(first).is_none());
        assert!(matches!(
            state,
            TransferState::CompletionRequested(asker, sent_to, _)
                if asker == first && sent_to == first
        ));
    }

    #[test]
    fn a_port_that_is_carried_is_not_taken_by_who_carries_it() {
        PipelineNamespace::install(PipelineNamespaceId(4));
        let (first, second) = (MessagePortRouterId::new(), MessagePortRouterId::new());

        // Carried without a word, or taken again after the word: it is on its way.
        let mut state = TransferState::Managed(first);
        state.carried();
        assert!(matches!(state, TransferState::TransferInProgress(_)));
        let mut state = TransferState::CompletionInProgress(first, PortBacklog::default());
        state.carried();
        assert!(matches!(state, TransferState::CompletionFailed(sent_to, _) if sent_to == first));

        // A request that waits for another's answer is given up, and its router is named.
        for carried in [false, true] {
            let mut state =
                TransferState::CompletionRequested(second, first, PortBacklog::default());
            let dropped = if carried {
                state.carried().1
            } else {
                state.shipped()
            };
            assert_eq!(dropped, Some(second));
            assert!(
                matches!(state, TransferState::CompletionFailed(sent_to, _) if sent_to == first)
            );
        }
        let mut state = TransferState::CompletionRequested(second, first, PortBacklog::default());
        state.carried();
        assert!(matches!(state, TransferState::CompletionFailed(sent_to, _) if sent_to == first));

        // A port that was sent off as it should be stays as it is.
        for mut state in [
            TransferState::TransferInProgress(PortBacklog::default()),
            TransferState::CompletionFailed(first, PortBacklog::default()),
        ] {
            let before = format!("{state:?}");
            state.carried();
            assert_eq!(format!("{state:?}"), before);
        }
    }

    #[cfg(feature = "multiprocess")]
    #[test]
    fn a_port_that_starts_to_wait_when_it_is_carried_counts_against_who_carries_it() {
        PipelineNamespace::install(PipelineNamespaceId(5));
        let router = MessagePortRouterId::new();
        let (first, second) = (ScriptEventLoopId::new(), ScriptEventLoopId::new());
        let process = |name: &str| ProcessRecord::new(name);
        let (before, carrier) = (process("sent it before"), process("carries it"));
        let is_of = |keeper: &Option<PortSender>, record: &Arc<ProcessRecord>| matches!(keeper, Some(PortSender::Process(kept)) if Arc::ptr_eq(kept, record));
        let info = |state| MessagePortInfo {
            state,
            entangled_with: None,
            sent_off_by: None,
            keeper: None,
        };
        let keeper = Some(PortSender::Process(carrier.clone()));

        for state in [
            TransferState::Managed(router),
            TransferState::CompletionInProgress(router, PortBacklog::default()),
        ] {
            let mut info = info(state);
            assert!(info.carried(Some(first), &keeper).0, "{info:?}");
            assert_eq!(info.sent_off_by, Some(first));
            assert!(is_of(&info.keeper, &carrier));
        }

        // It waits already: it stays with who sent it off.
        let mut info = info(TransferState::TransferInProgress(PortBacklog::default()));
        info.sent_off_by = Some(second);
        info.keeper = Some(PortSender::Process(before.clone()));
        assert!(!info.carried(Some(first), &keeper).0);
        assert_eq!(info.sent_off_by, Some(second));
        assert!(is_of(&info.keeper, &before));
    }

    #[cfg(feature = "multiprocess")]
    #[test]
    fn an_answer_for_a_record_that_others_changed_does_not_end_the_process() {
        PipelineNamespace::install(PipelineNamespaceId(2));
        let (asked, other) = (MessagePortRouterId::new(), MessagePortRouterId::new());
        let port = MessagePortId::new();
        let record = ProcessRecord::new("the one that was asked");

        // `asked` was sent the messages, and the record has since come to name `other`,
        // through no message of `asked`'s process.
        let state = TransferState::CompletionInProgress(other, PortBacklog::default());
        assert!(!state.may_answer(asked));

        // As many refusals as would end a process if they counted towards it.
        for _ in 0..preck_broker::MOST_REFUSALS_IN_WINDOW {
            refuse_answer(&record, port);
        }
        assert_eq!(record.refused(), preck_broker::MOST_REFUSALS_IN_WINDOW);
        assert_eq!(record.why_to_end(std::time::Duration::ZERO), None);
    }
}
