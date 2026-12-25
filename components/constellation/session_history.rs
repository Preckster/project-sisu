/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cmp::PartialEq;
use std::fmt;

use embedder_traits::ViewportDetails;
use log::debug;
use servo_base::id::{BrowsingContextId, HistoryStateId, PipelineId, WebViewId};
use servo_constellation_traits::LoadData;
use servo_url::ServoUrl;

use crate::browsingcontext::NewBrowsingContextInfo;

/// Represents the joint session history
/// <https://html.spec.whatwg.org/multipage/#joint-session-history>
#[derive(Debug)]
pub struct JointSessionHistory {
    /// Diffs used to traverse to past entries. Oldest entries are at the back,
    /// the most recent entries are at the front.
    pub past: Vec<SessionHistoryDiff>,

    /// Diffs used to traverse to future entries. Oldest entries are at the back,
    /// the most recent entries are at the front.
    pub future: Vec<SessionHistoryDiff>,
}

impl JointSessionHistory {
    pub fn new() -> JointSessionHistory {
        JointSessionHistory {
            past: Vec::new(),
            future: Vec::new(),
        }
    }

    pub fn history_length(&self) -> usize {
        self.past.len() + 1 + self.future.len()
    }

    pub fn push_diff(&mut self, diff: SessionHistoryDiff) -> Vec<SessionHistoryDiff> {
        debug!("pushing a past entry; removing future");
        self.past.push(diff);
        std::mem::take(&mut self.future)
    }

    pub fn replace_reloader(&mut self, old_reloader: NeedsToReload, new_reloader: NeedsToReload) {
        for diff in self.past.iter_mut().chain(self.future.iter_mut()) {
            diff.replace_reloader(&old_reloader, &new_reloader);
        }
    }

    /// Another document takes the place of `replaced`, a page of `context_id`, on the current
    /// entry alone. The entries before and after it that `replaced` made stay its own: they
    /// load it again from `load_data`. The two sides get a page of their own each, `ids`,
    /// which lie one behind and one ahead of the new document.
    pub(crate) fn leave_other_entries(
        &mut self,
        context_id: BrowsingContextId,
        replaced: &NeedsToReload,
        load_data: &LoadData,
        ids: (PipelineId, PipelineId),
    ) {
        // Both lists end next to the current entry, so the last difference of the document in
        // each is the one between that entry and its neighbour.
        for (diffs, id, is_past) in [
            (&mut self.past, ids.0, true),
            (&mut self.future, ids.1, false),
        ] {
            let Some((index, url)) = diffs.iter().enumerate().rev().find_map(|(index, diff)| {
                let (old_url, new_url) = diff.urls_of(replaced)?;
                Some((index, if is_past { old_url } else { new_url }.clone()))
            }) else {
                continue;
            };
            let mut load_data = load_data.clone();
            load_data.url = url;
            let left = NeedsToReload::Yes(id, load_data);
            for diff in &mut diffs[..=index] {
                diff.replace_reloader(replaced, &left);
            }
            // Between the neighbour and the current entry, the document changes now.
            let (old_reloader, new_reloader) = if is_past {
                (left, replaced.clone())
            } else {
                (replaced.clone(), left)
            };
            diffs[index] = SessionHistoryDiff::BrowsingContext {
                browsing_context_id: context_id,
                old_reloader,
                new_reloader,
            };
        }
    }

    pub fn replace_history_state(
        &mut self,
        pipeline_id: PipelineId,
        history_state_id: HistoryStateId,
        url: ServoUrl,
    ) {
        if let Some(SessionHistoryDiff::Pipeline {
            new_history_state_id,
            new_url,
            ..
        }) = self.past.iter_mut().find(|diff| match diff {
            SessionHistoryDiff::Pipeline {
                pipeline_reloader: NeedsToReload::No(id),
                ..
            } => pipeline_id == *id,
            _ => false,
        }) {
            *new_history_state_id = history_state_id;
            *new_url = url.clone();
        }

        if let Some(SessionHistoryDiff::Pipeline {
            old_history_state_id,
            old_url,
            ..
        }) = self.future.iter_mut().find(|diff| match diff {
            SessionHistoryDiff::Pipeline {
                pipeline_reloader: NeedsToReload::No(id),
                ..
            } => pipeline_id == *id,
            _ => false,
        }) {
            *old_history_state_id = Some(history_state_id);
            *old_url = url;
        }
    }

    pub fn remove_entries_for_browsing_context(&mut self, context_id: BrowsingContextId) {
        debug!("{}: Removing entries for browsing context", context_id);
        self.past.retain(|diff| match diff {
            SessionHistoryDiff::BrowsingContext {
                browsing_context_id,
                ..
            } => *browsing_context_id != context_id,
            _ => true,
        });
        self.future.retain(|diff| match diff {
            SessionHistoryDiff::BrowsingContext {
                browsing_context_id,
                ..
            } => *browsing_context_id != context_id,
            _ => true,
        });
    }
}

/// Represents a pending change in a session history, that will be applied
/// once the new pipeline has loaded and completed initial layout / paint.
#[derive(Debug)]
pub struct SessionHistoryChange {
    /// The browsing context to change.
    pub browsing_context_id: BrowsingContextId,

    /// The top-level browsing context ancestor.
    pub webview_id: WebViewId,

    /// The pipeline for the document being loaded.
    pub new_pipeline_id: PipelineId,

    /// The old pipeline that the new pipeline should replace.
    pub replace: Option<NeedsToReload>,

    /// Holds data for not-yet constructed browsing contexts that are not
    /// easily available when they need to be constructed.
    pub new_browsing_context_info: Option<NewBrowsingContextInfo>,

    /// The size and hidpi scale factor of the viewport for the browsing context.
    pub viewport_details: ViewportDetails,

    /// Set if the tab's history is on another entry than the document that it shows. A traversal
    /// that has to load a document again moves the history before that document is there, and a
    /// change that replaces such a traversal starts from the entry that the history is on.
    pub entry_behind: Option<NeedsToReload>,

    /// How many entries the history is from the one of the document that the tab shows: below
    /// zero after going back, above after going forward. Zero unless a traversal of the top-level
    /// browsing context still waits for its document, or was replaced before it came.
    pub history_distance: isize,

    /// Who asked for this change, which says what may replace it while it is pending.
    pub asked_by: LoadAskedBy,
}

/// Who asks for a load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoadAskedBy {
    /// The person, through the embedder: an address, or Reload.
    Person,
    /// A page, by any of its ways to navigate, with the pipeline that asked if it is known.
    Page(Option<PipelineId>),
    /// A traversal of the history that loads a document again.
    History,
}

impl LoadAskedBy {
    /// Whether a load asked for by `self` may replace a pending one asked for by `pending`. The
    /// person's replaces anything. A page's replaces only what the same page asked for: it could
    /// otherwise cancel what the person asked for.
    pub fn may_replace(self, pending: LoadAskedBy) -> bool {
        match self {
            LoadAskedBy::Person => true,
            LoadAskedBy::Page(asker) => asker.is_some() && pending == LoadAskedBy::Page(asker),
            LoadAskedBy::History => false,
        }
    }
}

impl SessionHistoryChange {
    /// The [`Self::entry_behind`] of a change that replaces this one before it is applied.
    pub fn entry_behind_replacement(&self) -> Option<NeedsToReload> {
        self.entry_behind.clone().or_else(|| {
            self.replace.clone().filter(|reloader| {
                // Not once the shown page has pushed an entry, which the history is then on.
                matches!(reloader, NeedsToReload::Yes(..)) && self.history_distance != 0
            })
        })
    }
}

/// Represents a pipeline or discarded pipeline in a history entry.
// FIXME: https://github.com/servo/servo/issues/34591
#[expect(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum NeedsToReload {
    /// Represents a pipeline that has not been discarded
    No(PipelineId),
    /// Represents a pipeline that has been discarded and must be reloaded with the given `LoadData`
    /// if ever traversed to.
    Yes(PipelineId, LoadData),
}

impl fmt::Display for NeedsToReload {
    fn fmt(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            NeedsToReload::No(pipeline_id) => write!(fmt, "Alive({})", pipeline_id),
            NeedsToReload::Yes(pipeline_id, ..) => write!(fmt, "Dead({})", pipeline_id),
        }
    }
}

impl NeedsToReload {
    pub fn alive_pipeline_id(&self) -> Option<PipelineId> {
        match *self {
            NeedsToReload::No(pipeline_id) => Some(pipeline_id),
            NeedsToReload::Yes(..) => None,
        }
    }
}

// Custom `PartialEq` that only compares the `PipelineId`s of the same variants while ignoring `LoadData`
impl PartialEq for NeedsToReload {
    fn eq(&self, other: &NeedsToReload) -> bool {
        match *self {
            NeedsToReload::No(pipeline_id) => match *other {
                NeedsToReload::No(other_pipeline_id) => pipeline_id == other_pipeline_id,
                _ => false,
            },
            NeedsToReload::Yes(pipeline_id, _) => match *other {
                NeedsToReload::Yes(other_pipeline_id, _) => pipeline_id == other_pipeline_id,
                _ => false,
            },
        }
    }
}

/// Represents a the difference between two adjacent session history entries.
// FIXME: https://github.com/servo/servo/issues/34591
#[expect(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum SessionHistoryDiff {
    /// Represents a diff where the active pipeline of an entry changed.
    BrowsingContext {
        /// The browsing context whose pipeline changed
        browsing_context_id: BrowsingContextId,
        /// The previous pipeline (used when traversing into the past)
        old_reloader: NeedsToReload,
        /// The next pipeline (used when traversing into the future)
        new_reloader: NeedsToReload,
    },
    /// Represents a diff where the active state of a pipeline changed.
    Pipeline {
        /// The pipeline whose history state changed.
        pipeline_reloader: NeedsToReload,
        /// The old history state id.
        old_history_state_id: Option<HistoryStateId>,
        /// The old url
        old_url: ServoUrl,
        /// The new history state id.
        new_history_state_id: HistoryStateId,
        /// The new url
        new_url: ServoUrl,
    },
    Hash {
        pipeline_reloader: NeedsToReload,
        old_url: ServoUrl,
        new_url: ServoUrl,
    },
}

impl SessionHistoryDiff {
    /// Returns the old pipeline id if that pipeline is still alive, otherwise returns `None`
    pub fn alive_old_pipeline(&self) -> Option<PipelineId> {
        match *self {
            SessionHistoryDiff::BrowsingContext {
                ref old_reloader, ..
            } => match *old_reloader {
                NeedsToReload::No(pipeline_id) => Some(pipeline_id),
                NeedsToReload::Yes(..) => None,
            },
            _ => None,
        }
    }

    /// Returns the new pipeline id if that pipeline is still alive, otherwise returns `None`
    pub fn alive_new_pipeline(&self) -> Option<PipelineId> {
        match *self {
            SessionHistoryDiff::BrowsingContext {
                ref new_reloader, ..
            } => match *new_reloader {
                NeedsToReload::No(pipeline_id) => Some(pipeline_id),
                NeedsToReload::Yes(..) => None,
            },
            _ => None,
        }
    }

    /// The old and the new address, if this is a change within the document `reloader`.
    fn urls_of(&self, reloader: &NeedsToReload) -> Option<(&ServoUrl, &ServoUrl)> {
        match self {
            SessionHistoryDiff::Pipeline {
                pipeline_reloader,
                old_url,
                new_url,
                ..
            } |
            SessionHistoryDiff::Hash {
                pipeline_reloader,
                old_url,
                new_url,
                ..
            } if pipeline_reloader == reloader => Some((old_url, new_url)),
            _ => None,
        }
    }

    /// Replaces all occurances of the replaced pipeline with a new pipeline
    pub fn replace_reloader(
        &mut self,
        replaced_reloader: &NeedsToReload,
        reloader: &NeedsToReload,
    ) {
        match *self {
            SessionHistoryDiff::BrowsingContext {
                ref mut old_reloader,
                ref mut new_reloader,
                ..
            } => {
                if *old_reloader == *replaced_reloader {
                    *old_reloader = reloader.clone();
                }
                if *new_reloader == *replaced_reloader {
                    *new_reloader = reloader.clone();
                }
            },
            SessionHistoryDiff::Pipeline {
                ref mut pipeline_reloader,
                ..
            } => {
                if *pipeline_reloader == *replaced_reloader {
                    *pipeline_reloader = reloader.clone();
                }
            },
            SessionHistoryDiff::Hash {
                ref mut pipeline_reloader,
                ..
            } => {
                if *pipeline_reloader == *replaced_reloader {
                    *pipeline_reloader = reloader.clone();
                }
            },
        }
    }
}
