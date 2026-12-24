// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the constellation knows of its pages, for the first process's checks of what a content
//! process names (`docs/design/process-broker.md`, issue #396, check 17).

use std::rc::Rc;

use layout_api::ScriptThreadFactory;
use preck_broker::constellation::{Message, Pages, rule_named};
use servo_base::id::{BrowsingContextId, PipelineId, WebViewId};
use servo_constellation_traits::ServiceWorkerManagerFactory;

use crate::Constellation;
use crate::ancestors::is_held_or_above;
use crate::event_loop::EventLoop;

impl<STF: ScriptThreadFactory, SWF: ServiceWorkerManagerFactory> Pages for Constellation<STF, SWF> {
    fn pipeline_in_group(&self, source: PipelineId, pipeline: PipelineId) -> Option<bool> {
        let named = self.pipelines.get(&pipeline)?;
        self.same_group(source, named.webview_id)
    }

    fn pipeline_in_process_or_above(
        &self,
        source: PipelineId,
        pipeline: PipelineId,
    ) -> Option<bool> {
        self.pipelines.get(&pipeline)?;
        let process = self.pipelines.get(&source)?.event_loop.id();
        let held = self
            .pipelines
            .iter()
            .filter(|(_, page)| page.event_loop.id() == process)
            .map(|(id, _)| *id);
        // The page that holds the frame, also when it was left and is kept in the history.
        Some(is_held_or_above(pipeline, held, |page| {
            let context = self.pipelines.get(&page)?.browsing_context_id;
            self.browsing_contexts.get(&context)?.parent_pipeline_id
        }))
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

    fn knows_page(&self, pipeline: PipelineId) -> bool {
        self.pipelines.contains_key(&pipeline)
    }

    // `close_browsing_context` takes the context away at once, and those below it. The page stays
    // until its process says that it has exited.
    fn is_being_closed(&self, pipeline: PipelineId) -> bool {
        self.pipelines.get(&pipeline).is_some_and(|page| {
            !self
                .browsing_contexts
                .contains_key(&page.browsing_context_id)
        })
    }
}

impl<STF: ScriptThreadFactory, SWF: ServiceWorkerManagerFactory> Constellation<STF, SWF> {
    /// The constellation puts the page `pipeline` into `event_loop`. If another process made the
    /// number (an iframe of another site that its parent made a number for), the number is that
    /// process's no longer: it may not speak for the page.
    pub(crate) fn pipeline_is_of_one_process(&self, pipeline: PipelineId, event_loop: &EventLoop) {
        for other in self.event_loops() {
            if other.id() != event_loop.id() {
                other.give_away_pipeline(pipeline);
            }
        }
    }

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
    ///
    /// The sender is a page that the constellation knows. If it does not (a page that was closed,
    /// or a number that a process made for an iframe and the constellation never put anywhere),
    /// the message is still of a content process when the number is one that some process made
    /// itself: it is refused if it names other pages (fail closed, check 17).
    ///
    /// The judgement is [`rule_named`].
    pub(crate) fn named_pages_are_the_senders(&self, message: Message) -> Option<Message> {
        let sender = message.1;
        let record = match self.pipelines.get(&sender) {
            Some(pipeline) => pipeline.event_loop.process_record().cloned(),
            None => self.event_loops().iter().find_map(|event_loop| {
                event_loop
                    .process_record()
                    .filter(|record| record.made_and_not_given_away(sender))
                    .cloned()
            }),
        };
        match record {
            Some(record) => rule_named(&record, self, message),
            None => Some(message),
        }
    }
}
