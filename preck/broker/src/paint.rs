// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rules that the first process applies to what a content process says to painting
//! (`PaintMessage`, 23 messages, through `CrossProcessPaintApi`; issue #396, F4).
//!
//! A content process used to hold a copy of the callback that every process shares, and could
//! name any web view and any pipeline in a message that draws, scrolls or throws away what is
//! drawn. Now its callback is its own, and ends in a rule: **a message may name only a web view,
//! a pipeline and a painter of a page that the constellation put into this process**
//! ([`ProcessRecord::hold_pipeline`]), and what only the first process sends is refused.
//!
//! `check` has no wildcard arm: a new kind of message in `PaintMessage` does not compile here
//! until someone has said which of these it is.

use std::sync::Arc;

use paint_api::{ImageUpdate, PaintMessage};
use servo_base::id::{PainterId, WebViewId};
use webrender_api::ImageKey;

use crate::Refused;
use crate::gpu::interpose;
use crate::record::{MOST_FONT_VARIATIONS, ProcessRecord};

/// The channel's name in the log.
pub const CHANNEL: &str = "paint";

/// What only the first process sends: the constellation's and painting's own.
fn first_process_only(message: &'static str) -> Result<(), Refused> {
    Err(Refused::new(
        message,
        "only the first process sends this message".to_owned(),
    ))
}

fn webview(
    record: &ProcessRecord,
    message: &'static str,
    webview: WebViewId,
) -> Result<(), Refused> {
    if record.holds_webview(webview) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!("it named {webview:?}, and the first process put no page of it in it"),
    ))
}

fn pipeline(
    record: &ProcessRecord,
    message: &'static str,
    webview: WebViewId,
    pipeline: servo_base::id::PipelineId,
) -> Result<(), Refused> {
    if record.holds_pipeline_of(pipeline, webview) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!(
            "it named {pipeline:?} of {webview:?}, a page that the first process did not put in it"
        ),
    ))
}

/// The same for a pipeline that painting names as WebRender does: a namespace and an index. A
/// process may name any number, so this compares and does not convert (the conversion to a
/// pipeline of the engine panics for an index of 0).
fn numbered_pipeline(
    record: &ProcessRecord,
    message: &'static str,
    webview: WebViewId,
    namespace: u32,
    index: u32,
) -> Result<(), Refused> {
    if record.holds_numbered_pipeline_of(namespace, index, webview) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!(
            "it named the pipeline {namespace}:{index} of {webview:?}, a page that the first process did not put in it"
        ),
    ))
}

fn painter(
    record: &ProcessRecord,
    message: &'static str,
    painter: PainterId,
) -> Result<(), Refused> {
    if record.holds_painter(painter) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!("it named {painter}, and the first process put no page of its window in it"),
    ))
}

/// Whether the process that `record` stands for may send `message`.
pub fn check(record: &ProcessRecord, message: &PaintMessage) -> Result<(), Refused> {
    match message {
        // The first process's own: the constellation's messages about pipelines and web views, and
        // painting's about itself.
        PaintMessage::ChangeRunningAnimationsState(..) => {
            first_process_only("ChangeRunningAnimationsState")
        },
        PaintMessage::SetFrameTreeForWebView(..) => first_process_only("SetFrameTreeForWebView"),
        PaintMessage::SetThrottled(..) => first_process_only("SetThrottled"),
        PaintMessage::NewWebRenderFrameReady(..) => first_process_only("NewWebRenderFrameReady"),
        PaintMessage::CollectMemoryReport(_) => first_process_only("CollectMemoryReport"),
        PaintMessage::ScreenshotReadinessReponse(..) => {
            first_process_only("ScreenshotReadinessReponse")
        },

        // A pipeline of a web view.
        PaintMessage::PipelineExited(view, named, _) => {
            pipeline(record, "PipelineExited", *view, *named)
        },
        PaintMessage::SendInitialTransaction(view, named) => {
            numbered_pipeline(record, "SendInitialTransaction", *view, named.0, named.1)
        },
        PaintMessage::ScrollNodeByDelta(view, named, ..) => {
            numbered_pipeline(record, "ScrollNodeByDelta", *view, named.0, named.1)
        },
        PaintMessage::UpdateEpoch {
            webview_id,
            pipeline_id,
            ..
        } => pipeline(record, "UpdateEpoch", *webview_id, *pipeline_id),
        PaintMessage::GenerateImageKeysForPipeline(view, named) => {
            pipeline(record, "GenerateImageKeysForPipeline", *view, *named)
        },
        PaintMessage::DelayNewFrameForCanvas(view, named, ..) => {
            pipeline(record, "DelayNewFrameForCanvas", *view, *named)
        },

        // A web view. `SendDisplayList` names the pipeline that it draws in the information that
        // it sends after the message, on a channel that the message carries (section 6, F19).
        PaintMessage::ScrollViewportByDelta(view, _) => {
            webview(record, "ScrollViewportByDelta", *view)
        },
        PaintMessage::SendDisplayList { webview_id, .. } => {
            webview(record, "SendDisplayList", *webview_id)
        },
        PaintMessage::GenerateImageKey(view, _) => webview(record, "GenerateImageKey", *view),
        PaintMessage::Viewport(view, _) => webview(record, "Viewport", *view),

        // A painter (the one of a window, which its web views share).
        PaintMessage::GenerateFrame(painters) => {
            for named in painters {
                painter(record, "GenerateFrame", *named)?;
            }
            Ok(())
        },
        PaintMessage::UpdateImages(named, _) => painter(record, "UpdateImages", *named),
        PaintMessage::GenerateFontKeys(_, _, _, named) => {
            painter(record, "GenerateFontKeys", *named)
        },
        PaintMessage::AddFont(named, ..) => painter(record, "AddFont", *named),
        PaintMessage::AddSystemFont(named, _, _) => painter(record, "AddSystemFont", *named),
        // The variations are read by the glyph rasteriser of the first process: as few as the
        // font service takes (check 32).
        PaintMessage::AddFontInstance(named, .., variations) => {
            painter(record, "AddFontInstance", *named)?;
            if variations.len() > MOST_FONT_VARIATIONS {
                return Err(Refused::new(
                    "AddFontInstance",
                    format!(
                        "it named {} variations of a font, and may name {MOST_FONT_VARIATIONS}",
                        variations.len()
                    ),
                ));
            }
            Ok(())
        },
        PaintMessage::RemoveFonts(named, ..) => painter(record, "RemoveFonts", *named),
    }
}

/// The name of a message's variant, for the log.
pub fn variant_name(message: &PaintMessage) -> &'static str {
    message.into()
}

/// Each region of shared memory is a descriptor of the first process while it is held, and the
/// messages for painting wait in a queue that has no end. So the bytes are copied out of the
/// regions before a message waits there (#532).
fn release_memory(message: PaintMessage) -> PaintMessage {
    match message {
        PaintMessage::UpdateImages(painter, updates) => PaintMessage::UpdateImages(
            painter,
            updates.into_iter().map(ImageUpdate::into_heap).collect(),
        ),
        PaintMessage::AddFont(painter, key, data, index) => {
            PaintMessage::AddFont(painter, key, Arc::new(data.to_heap()), index)
        },
        message => message,
    }
}

/// Check `message` and pass it on, or refuse it and record the refusal. What has someone waiting
/// for an answer (a blocking request for an image key) has its reply channel dropped with the
/// message, and gets an error, as it does when painting is gone.
///
/// A request for an image key is passed on with a reply of its own: the key that painting answers
/// with is recorded as the process's before the process has it (check 33: a canvas may be given
/// only a key that the process was given).
pub fn rule(record: &Arc<ProcessRecord>, message: PaintMessage) -> Option<PaintMessage> {
    match check(record, &message) {
        Ok(()) => {},
        Err(refused) => {
            record.refuse(CHANNEL, refused.message, refused.reason);
            return None;
        },
    }
    match message {
        PaintMessage::GenerateImageKey(view, reply) => {
            // The router read the message, so nothing has counted the sender that it carries,
            // which is held until the answer is there (#532). `interpose` counts its own channel.
            let held = match record.answers().hold_descriptors(1) {
                Ok(held) => held,
                Err(reason) => {
                    record.refuse(CHANNEL, "GenerateImageKey", reason);
                    return None;
                },
            };
            match interpose(
                record,
                "GenerateImageKey",
                reply,
                move |record, key: ImageKey| {
                    let _held = held;
                    record.hold_image_keys([key]);
                    Some(key)
                },
            ) {
                Ok(reply) => Some(PaintMessage::GenerateImageKey(view, reply)),
                Err(refused) => {
                    record.refuse(CHANNEL, refused.message, refused.reason);
                    None
                },
            }
        },
        PaintMessage::GenerateFontKeys(first, second, reply, painter) => {
            // The message was read by the router, not inside the scope: the answer is written
            // by painting, a thread that serves every page, so it goes through the first
            // process's own sender (F31).
            let scope = record.answers().scope_of(CHANNEL);
            match reply.proxied(&scope) {
                Ok(reply) => {
                    record.note_passed(CHANNEL);
                    Some(PaintMessage::GenerateFontKeys(
                        first, second, reply, painter,
                    ))
                },
                Err(reason) => {
                    record.refuse(CHANNEL, "GenerateFontKeys", reason);
                    None
                },
            }
        },
        message => {
            record.note_passed(CHANNEL);
            Some(release_memory(message))
        },
    }
}
