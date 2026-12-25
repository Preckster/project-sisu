// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the constellation keeps of history states for the pages that history loads again
//! (issue #1454). Such a page did not store them, so it is sent them, and only if its origin is
//! the one of the document that stored them.

use content_security_policy::sandboxing_directive::SandboxingFlagSet;
use rustc_hash::{FxHashMap, FxHashSet};
use servo_base::id::{HistoryStateId, PipelineId};
use servo_url::ImmutableOrigin;

use crate::session_history::JointSessionHistory;

/// The origin to keep with a state that a document stores, if any document may be sent the state
/// later. A sandboxed document's origin is one that no other document has.
pub(crate) fn origin_to_keep(
    flags: SandboxingFlagSet,
    origin: Option<&ImmutableOrigin>,
) -> Option<ImmutableOrigin> {
    if flags.contains(SandboxingFlagSet::SANDBOXED_ORIGIN_BROWSING_CONTEXT_FLAG) {
        return None;
    }
    origin.filter(|origin| origin.is_tuple()).cloned()
}

/// The history states of one web view. It holds no more than the entries of its history name.
#[derive(Debug, Default)]
pub(crate) struct KeptHistoryStates {
    /// The origin of the document that stored each state. A state that is not here is sent to
    /// no document.
    origins: FxHashMap<HistoryStateId, ImmutableOrigin>,
    /// The state that each page which history let go had then.
    of_let_go: FxHashMap<PipelineId, HistoryStateId>,
}

impl KeptHistoryStates {
    pub(crate) fn stored(&mut self, id: HistoryStateId, origin: Option<ImmutableOrigin>) {
        match origin {
            Some(origin) => self.origins.insert(id, origin),
            None => self.origins.remove(&id),
        };
    }

    pub(crate) fn let_go(&mut self, pipeline_id: PipelineId, state: HistoryStateId) {
        self.of_let_go.insert(pipeline_id, state);
    }

    pub(crate) fn of_let_go(&self, pipeline_id: PipelineId) -> Option<HistoryStateId> {
        self.of_let_go.get(&pipeline_id).copied()
    }

    /// The origin that goes with the state `id` to a page with the sandbox flags `flags`, or
    /// `None` if that page is not to have the state.
    pub(crate) fn origin_to_send(
        &self,
        id: HistoryStateId,
        flags: SandboxingFlagSet,
    ) -> Option<&ImmutableOrigin> {
        if flags.contains(SandboxingFlagSet::SANDBOXED_ORIGIN_BROWSING_CONTEXT_FLAG) {
            return None;
        }
        self.origins.get(&id)
    }

    /// Keep only what `history` can still lead to, and the states `shown` of the pages there
    /// are.
    pub(crate) fn retain(&mut self, history: &JointSessionHistory, shown: Vec<HistoryStateId>) {
        if self.origins.is_empty() && self.of_let_go.is_empty() {
            return;
        }
        let (discarded, mut named) = history.names();
        self.of_let_go.retain(|page, _| discarded.contains(page));
        named.extend(shown);
        named.extend(self.of_let_go.values().copied());
        let named: FxHashSet<_> = named;
        self.origins.retain(|state, _| named.contains(state));
    }
}

#[cfg(test)]
mod tests {
    use servo_base::id::{BrowsingContextId, Index, PipelineNamespaceId};
    use servo_constellation_traits::LoadData;
    use servo_url::ServoUrl;

    use super::*;
    use crate::session_history::{NeedsToReload, SessionHistoryDiff};

    fn url() -> ServoUrl {
        ServoUrl::parse("https://example.org/").unwrap()
    }

    fn page(index: u32) -> PipelineId {
        PipelineId {
            namespace_id: PipelineNamespaceId(2),
            index: Index::new(index).expect("an index"),
        }
    }

    fn frame() -> BrowsingContextId {
        BrowsingContextId {
            namespace_id: PipelineNamespaceId(1),
            index: Index::new(1).expect("an index"),
        }
    }

    fn state(index: u32) -> HistoryStateId {
        HistoryStateId {
            namespace_id: PipelineNamespaceId(3),
            index: Index::new(index).expect("an index"),
        }
    }

    fn pushed(reloader: NeedsToReload, id: HistoryStateId) -> SessionHistoryDiff {
        SessionHistoryDiff::Pipeline {
            pipeline_reloader: reloader,
            old_history_state_id: None,
            old_url: url(),
            new_history_state_id: Some(id),
            new_url: url(),
        }
    }

    /// The entry that leads from the let-go page `from` of a frame to another of its pages.
    fn left(from: PipelineId) -> SessionHistoryDiff {
        SessionHistoryDiff::BrowsingContext {
            browsing_context_id: frame(),
            old_reloader: NeedsToReload::Yes(from, LoadData::new_for_new_unrelated_webview(url())),
            new_reloader: NeedsToReload::No(page(9)),
        }
    }

    fn kept(page: PipelineId, id: HistoryStateId) -> KeptHistoryStates {
        let mut states = KeptHistoryStates::default();
        states.stored(id, Some(url().origin()));
        states.let_go(page, id);
        states
    }

    fn holds(states: &KeptHistoryStates, page: PipelineId, id: HistoryStateId) -> (bool, bool) {
        (
            states.of_let_go(page).is_some(),
            states
                .origin_to_send(id, SandboxingFlagSet::empty())
                .is_some(),
        )
    }

    /// Nothing is left of the states of a frame that has been removed.
    #[test]
    fn test_states_of_a_removed_frame_are_dropped() {
        let id = state(1);
        let mut history = JointSessionHistory::new();
        history.push_diff(left(page(1)));
        let mut states = kept(page(1), id);
        states.retain(&history, vec![]);
        assert_eq!(holds(&states, page(1), id), (true, true));

        history.remove_entries_for_browsing_context(frame());
        states.retain(&history, vec![]);
        assert_eq!(holds(&states, page(1), id), (false, false));
    }

    /// Nor of those of a let-go page whose entries a new navigation has cut.
    #[test]
    fn test_states_of_cut_entries_are_dropped() {
        let id = state(1);
        let mut history = JointSessionHistory::new();
        history.future.push(left(page(1)));
        let mut states = kept(page(1), id);
        states.retain(&history, vec![]);
        assert_eq!(holds(&states, page(1), id), (true, true));

        history.push_diff(left(page(2)));
        states.retain(&history, vec![]);
        assert_eq!(holds(&states, page(1), id), (false, false));
    }

    /// An entry keeps its state, and so does a page that shows one.
    #[test]
    fn test_states_that_are_named_stay() {
        let (entry, shown) = (state(1), state(2));
        let mut history = JointSessionHistory::new();
        history.push_diff(pushed(NeedsToReload::No(page(1)), entry));
        let mut states = KeptHistoryStates::default();
        states.stored(entry, Some(url().origin()));
        states.stored(shown, Some(url().origin()));
        states.retain(&history, vec![shown]);
        for id in [entry, shown] {
            assert!(
                states
                    .origin_to_send(id, SandboxingFlagSet::empty())
                    .is_some()
            );
        }
    }

    #[test]
    fn test_no_state_goes_from_or_to_a_sandboxed_document() {
        let sandboxed = SandboxingFlagSet::SANDBOXED_ORIGIN_BROWSING_CONTEXT_FLAG;
        let origin = url().origin();
        assert!(origin_to_keep(sandboxed, Some(&origin)).is_none());
        assert!(origin_to_keep(SandboxingFlagSet::empty(), None).is_none());
        let opaque = ImmutableOrigin::new_opaque();
        assert!(origin_to_keep(SandboxingFlagSet::empty(), Some(&opaque)).is_none());

        let id = state(1);
        let states = kept(page(1), id);
        assert!(states.origin_to_send(id, sandboxed).is_none());
        assert_eq!(
            states.origin_to_send(id, SandboxingFlagSet::empty()),
            Some(&origin)
        );
    }
}
