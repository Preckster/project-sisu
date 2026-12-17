// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the constellation knows of its pages, for the first process's checks of what a content
//! process names (`docs/design/process-broker.md`, issue #396, check 17).

use std::rc::Rc;

use layout_api::ScriptThreadFactory;
use preck_broker::constellation::{CHANNEL, Message, Pages, answer_refusal, check_named};
use servo_base::id::{BrowsingContextId, PipelineId, WebViewId};
use servo_constellation_traits::ServiceWorkerManagerFactory;

use crate::Constellation;

impl<STF: ScriptThreadFactory, SWF: ServiceWorkerManagerFactory> Pages for Constellation<STF, SWF> {
    fn pipeline_in_group(&self, source: PipelineId, pipeline: PipelineId) -> Option<bool> {
        let named = self.pipelines.get(&pipeline)?;
        self.same_group(source, named.webview_id)
    }

    fn browsing_context_in_group(
        &self,
        source: PipelineId,
        context: BrowsingContextId,
    ) -> Option<bool> {
        let named = self.browsing_contexts.get(&context)?;
        self.same_group(source, named.webview_id)
    }

    fn iframe_in_process_of(&self, source: PipelineId, context: BrowsingContextId) -> Option<bool> {
        let parent = self.browsing_contexts.get(&context)?.parent_pipeline_id?;
        let parent = self.pipelines.get(&parent)?;
        let source = self.pipelines.get(&source)?;
        Some(parent.event_loop.id() == source.event_loop.id())
    }

    fn is_top_level_page(&self, source: PipelineId) -> Option<bool> {
        let source = self.pipelines.get(&source)?;
        Some(source.browsing_context_id == BrowsingContextId::from(source.webview_id))
    }
}

impl<STF: ScriptThreadFactory, SWF: ServiceWorkerManagerFactory> Constellation<STF, SWF> {
    /// Whether the web view of the page `source` is in the browsing context group of `other`. The
    /// web view is the constellation's own record of the page, not the one that a message names.
    fn same_group(&self, source: PipelineId, other: WebViewId) -> Option<bool> {
        let source = self.pipelines.get(&source)?.webview_id;
        let one = self.browsing_context_group_for_webview_id(&source)?;
        let other = self.browsing_context_group_for_webview_id(&other)?;
        Some(Rc::ptr_eq(&one, &other))
    }

    /// Check that a message of a content process names only pages that it may name (check 17),
    /// as the constellation sees them, and give it back if so. A message of a thread of the first
    /// process, or one that names a page that is no longer there, is not looked at. A message
    /// that is refused is recorded on the process's record and answered, as the gate's refusals
    /// are, and `None` is returned.
    pub(crate) fn named_pages_are_the_senders(&self, message: Message) -> Option<Message> {
        let Some(record) = self
            .pipelines
            .get(&message.1)
            .and_then(|pipeline| pipeline.event_loop.process_record())
        else {
            return Some(message);
        };
        match check_named(self, &message) {
            Ok(()) => Some(message),
            Err(refused) => {
                record.refuse(CHANNEL, refused.message, refused.reason);
                answer_refusal(message.2);
                None
            },
        }
    }
}
