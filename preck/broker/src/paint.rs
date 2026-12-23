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
use std::thread;
use std::time::Duration;

use crossbeam_channel::Sender;
use embedder_traits::EventLoopWaker;
use paint_api::{CrossProcessPaintApi, PaintMessage};
use servo_base::generic_channel::{GenericReceiver, SendError, TryReceiveError};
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
        // Made here, from a `SendDisplayList`, once its data is read.
        PaintMessage::DisplayListReceived { .. } => first_process_only("DisplayListReceived"),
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

/// How long the data of a display list may take to arrive, each of its two parts. A process that
/// keeps to the rules sends them right after the message; one that does not send them loses the
/// display list, and what it sends afterwards waits, and nothing else does.
const DISPLAY_LIST_WAIT: Duration = Duration::from_secs(5);

/// The way to `Paint` of the process that `record` stands for, and the thread that serves it
/// (`Gate:paint`): each message passes [`rule`] and then goes to `painting`, in the order that
/// the process sent them.
///
/// The thread is the process's own, because what it waits for, the data of a display list, is the
/// process's to hold back. It takes the messages from the router and does not read the channel
/// itself: a thread that did made screenshots time out on a loaded machine
/// (`docs/design/process-broker.md`, 5.7a). So the router's queue in front of it has no end.
pub(crate) fn gate(
    record: &Arc<ProcessRecord>,
    painting: Sender<Result<PaintMessage, SendError>>,
    waker: Box<dyn EventLoopWaker>,
) -> CrossProcessPaintApi {
    let (api, receiver) = CrossProcessPaintApi::new_read_by_the_caller()
        .expect("a channel for the content process's own gate");
    let record = Arc::clone(record);
    thread::Builder::new()
        .name(format!("Gate:{CHANNEL}"))
        .spawn(move || serve(&record, receiver, &painting, &*waker))
        .expect("a thread for the content process's own gate");
    api
}

/// The loop of the thread of [`gate`], until the process or painting has gone.
fn serve(
    record: &Arc<ProcessRecord>,
    receiver: GenericReceiver<PaintMessage>,
    painting: &Sender<Result<PaintMessage, SendError>>,
    waker: &dyn EventLoopWaker,
) {
    // The loop ends when every copy of the sender is gone: the process has ended.
    for received in receiver.route_preserving_errors() {
        let message = match received {
            Ok(message) => message,
            Err(error) => {
                record.refuse(CHANNEL, "(unreadable)", error.to_string());
                continue;
            },
        };
        let Some(message) =
            rule(record, message).and_then(|message| with_its_data(record, message))
        else {
            continue;
        };
        if painting.send(Ok(message)).is_err() {
            // Painting has gone: the first process is shutting down.
            break;
        }
        waker.wake();
    }
}

/// The same message with what it announces read, if it announces anything. `None`, with a
/// refusal, if that does not arrive.
fn with_its_data(record: &ProcessRecord, message: PaintMessage) -> Option<PaintMessage> {
    let PaintMessage::SendDisplayList {
        webview_id,
        display_list_descriptor,
        display_list_info_receiver,
        display_list_data_receiver,
    } = message
    else {
        return Some(message);
    };
    let lost = |part: &str, error: TryReceiveError| {
        let reason = match error {
            TryReceiveError::Empty => format!(
                "the {part} of its display list did not arrive in {DISPLAY_LIST_WAIT:?}; the list is dropped"
            ),
            TryReceiveError::ReceiveError(error) => {
                format!("the {part} of its display list could not be read: {error:?}")
            },
        };
        record.refuse(CHANNEL, "SendDisplayList", reason);
    };
    let display_list_info = display_list_info_receiver
        .try_recv_timeout(DISPLAY_LIST_WAIT)
        .map_err(|error| lost("information", error))
        .ok()?;
    let display_list_data = display_list_data_receiver
        .try_recv_timeout(DISPLAY_LIST_WAIT)
        .map_err(|error| lost("data", error))
        .ok()?;
    Some(PaintMessage::DisplayListReceived {
        webview_id,
        display_list_descriptor,
        display_list_info: Box::new(display_list_info),
        display_list_data,
    })
}

/// Check `message` and pass it on, or refuse it and record the refusal. What has someone waiting
/// for an answer (a blocking request for an image key) has its reply channel dropped with the
/// message, and gets an error, as it does when painting is gone.
///
/// A request for an image key is passed on with a reply of its own: the key that painting answers
/// with is recorded as the process's before the process has it (check 33: a canvas may be given
/// only a key that the process was given).
pub fn rule(record: &std::sync::Arc<ProcessRecord>, message: PaintMessage) -> Option<PaintMessage> {
    match check(record, &message) {
        Ok(()) => {},
        Err(refused) => {
            record.refuse(CHANNEL, refused.message, refused.reason);
            return None;
        },
    }
    match message {
        PaintMessage::GenerateImageKey(view, reply) => {
            match interpose(
                record,
                "GenerateImageKey",
                reply,
                |record, key: ImageKey| {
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
            Some(message)
        },
    }
}
