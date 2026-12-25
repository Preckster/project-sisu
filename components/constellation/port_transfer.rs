// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a message port is on its way, and which global was last given what waited for it
//! (docs/design/process-broker/1600-port-returns.md).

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

    /// The router that was sent what waited for the port, and has not answered for it: the only
    /// one that may say how that transfer ended.
    pub(crate) fn sent_to(&self) -> Option<MessagePortRouterId> {
        match self {
            TransferState::CompletionInProgress(router) |
            TransferState::CompletionFailed(router, _) |
            TransferState::CompletionRequested(_, router, _) => Some(*router),
            TransferState::Managed(_) | TransferState::TransferInProgress(_) => None,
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

        let mut state = TransferState::Managed(first);
        assert_eq!(state.sent_to(), None);
        state.shipped();
        assert_eq!(state.sent_to(), None);

        let mut state = TransferState::CompletionInProgress(first);
        assert_eq!(state.sent_to(), Some(first));
        state.shipped();
        assert_eq!(state.sent_to(), Some(first));

        // Another global asks before the first has given the messages back.
        let state = TransferState::CompletionRequested(second, first, PortBacklog::default());
        assert_eq!(state.sent_to(), Some(first));
    }
}
