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
#[cfg(feature = "multiprocess")]
use servo_base::id::MessagePortId;
use servo_base::id::MessagePortRouterId;

use crate::port_backlog::PortBacklog;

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
    CompletionInProgress(MessagePortRouterId),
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
            TransferState::CompletionInProgress(router) |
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
                *self = TransferState::CompletionInProgress(router);
                return Some(buffer);
            },
            // Still awaiting the return of the buffer from the global that failed: note who
            // asks now.
            TransferState::CompletionFailed(sent_to, buffer) => {
                *self =
                    TransferState::CompletionRequested(router, *sent_to, std::mem::take(buffer));
            },
            TransferState::CompletionRequested(asker, ..) => *asker = router,
            TransferState::Managed(_) | TransferState::CompletionInProgress(_) => {
                warn!("Unexpected complete port transfer message received");
            },
        }
        None
    }

    /// A message carries the port: whoever sends it has given the port up, whether or not it
    /// has said so ([`Self::shipped`]) and whatever it has asked since. An honest page has said
    /// so, and then only a request of its own to take the port can be left to undo.
    pub(crate) fn carried(&mut self) {
        self.shipped();
        if let TransferState::CompletionRequested(_, sent_to, buffer) = self {
            *self = TransferState::CompletionFailed(*sent_to, std::mem::take(buffer));
        }
    }

    /// The port has been sent off.
    pub(crate) fn shipped(&mut self) {
        match self {
            // If shipped while managed, note the start of a transfer.
            TransferState::Managed(_) => {
                *self = TransferState::TransferInProgress(PortBacklog::default());
            },
            // If shipped while completion of a transfer was in progress,
            // the completion failed.
            // This will be followed by a MessagePortTransferFailed message,
            // containing the buffer we previously sent.
            TransferState::CompletionInProgress(router) => {
                *self = TransferState::CompletionFailed(*router, PortBacklog::default());
            },
            // Sent on again by one that was still to take it: a page may do so in the
            // task in which it got the port. What waits stays.
            TransferState::TransferInProgress(_) |
            TransferState::CompletionFailed(..) |
            TransferState::CompletionRequested(..) => {},
        }
    }
}

#[cfg(test)]
mod tests {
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
            TransferState::CompletionInProgress(first),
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
        let mut state = TransferState::CompletionInProgress(first);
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
            TransferState::CompletionInProgress(first),
        ] {
            let before = format!("{state:?}");
            assert!(state.asked(second).is_none());
            assert_eq!(format!("{state:?}"), before);
        }

        let mut state = TransferState::TransferInProgress(PortBacklog::default());
        assert!(state.asked(first).is_some());
        assert!(matches!(state, TransferState::CompletionInProgress(router) if router == first));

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
        let mut state = TransferState::CompletionInProgress(first);
        state.carried();
        assert!(matches!(state, TransferState::CompletionFailed(sent_to, _) if sent_to == first));

        // A request that waits for another's answer is given up.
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
    fn an_answer_for_a_record_that_others_changed_does_not_end_the_process() {
        PipelineNamespace::install(PipelineNamespaceId(2));
        let (asked, other) = (MessagePortRouterId::new(), MessagePortRouterId::new());
        let port = MessagePortId::new();
        let record = ProcessRecord::new("the one that was asked");

        // `asked` was sent the messages, and the record has since come to name `other`,
        // through no message of `asked`'s process.
        let state = TransferState::CompletionInProgress(other);
        assert!(!state.may_answer(asked));

        // As many refusals as would end a process if they counted towards it.
        for _ in 0..preck_broker::MOST_REFUSALS_IN_WINDOW {
            refuse_answer(&record, port);
        }
        assert_eq!(record.refused(), preck_broker::MOST_REFUSALS_IN_WINDOW);
        assert_eq!(record.why_to_end(std::time::Duration::ZERO), None);
    }
}
