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
    /// A page that a process has just made an iframe for asks before the constellation has heard
    /// of the iframe (its first message comes before the one that introduces it, on the same
    /// channel). It is judged as a page of the process that the constellation does know, in the
    /// web view that the message is for, which the gate has checked is one of the process's: it may
    /// name what that page may, and no more. If the web view that it names is none that the
    /// process holds, any web view that it holds will do; a process that holds no page is
    /// refused.
    pub(crate) fn named_pages_are_the_senders(&self, mut message: Message) -> Option<Message> {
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
        let Some(record) = record else {
            return Some(message);
        };
        // The page that a number that the constellation does not know is judged as: one of the
        // process's, in the web view that the message names, or, if that is none that it holds,
        // in any web view that it holds: the message may name what a page of the process may.
        let candidates = if self.pipelines.contains_key(&sender) {
            vec![sender]
        } else {
            match record.a_pipeline_of(message.0) {
                Some(held) => vec![held],
                None => record.a_pipeline_of_each_webview(),
            }
        };
        let mut verdict = check_named(self, &message);
        if !self.pipelines.contains_key(&sender) {
            verdict = candidates
                .iter()
                .map(|candidate| {
                    message.1 = *candidate;
                    check_named(self, &message)
                })
                .find(Result::is_ok)
                .unwrap_or(verdict);
        }
        message.1 = sender;
        match verdict {
            Ok(()) => Some(message),
            Err(refused) => {
                record.refuse(CHANNEL, refused.message, refused.reason);
                answer_refusal(message.2);
                None
            },
        }
    }
}
