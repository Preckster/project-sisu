// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a content process may say to the WebGL thread (check 34, F6 of
//! `docs/design/process-broker.md`).
//!
//! WebGL runs in **a thread of the first process** that owns every GL context: a page's script sends
//! `WebGLMsg`s, among them `WebGLCommand`, which is 227 commands, and each message that is for one
//! context names it by a number (`WebGLContextId`, a counter that the thread makes). The sender
//! was the same one for every process, and the thread believed the number. A content process that
//! had been taken over could:
//!
//! * **use another page's context**: draw into it, read its pixels back, resize it, remove it;
//! * **end the thread for every page**: it looks a context up with `expect("Should be called with a
//!   valid WebGLContextId")`, so a number that was never made panics it, and so does an unreadable
//!   message (`while let Ok(Ok(msg))` ended the loop);
//! * **end the WebGL thread** with `Exit`, **make it let go of a window's resources**
//!   (`ClearPainterResources`) or **free a context that WebRender is still drawing**
//!   (`FinishedRenderingToContext`): these are the first process's own;
//! * **make contexts for a window that is not its own**, and as many, and as large, as it liked:
//!   each is a GL context and a drawing buffer of the first process's GPU memory;
//! * **name any image key**, of any window's painter (`SetImageKey`);
//! * **use another page's WebXR layer manager and its contexts** (`WebXRCommand`).
//!
//! Now the process's sender is a gate of its own, and a context is the process's only if the
//! WebGL thread made it in answer to the process's own request ([`interpose_context`]). What a
//! `WebGLCommand` does inside a context that the process holds is not checked (F34). Every rule
//! has no wildcard arm.

use std::sync::Arc;

use servo_base::generic_channel::GenericSender;
use servo_base::id::PainterId;
use servo_canvas_traits::webgl::{
    WebGLChan, WebGLCommand, WebGLContextId, WebGLCreateContextResult, WebGLMsg, WebGLMsgSender,
    WebGLPipeline, WebXRCommand, WebXRLayerManagerId, tex_upload_data_len,
};
use webxr_api::Error as WebXRError;

use crate::Refused;
use crate::canvas::{image_key_held, image_key_refused};
use crate::gate::gate_direct_inner;
use crate::gpu::{MOST_WEBGL_AREA, MOST_WEBGL_PIXELS, interpose};
use crate::images::ForCanvas;
use crate::record::ProcessRecord;

pub const CHANNEL: &str = "webgl";

/// **Check 34, what is not a content process's to send.**
fn first_process_only(message: &'static str) -> Result<(), Refused> {
    Err(Refused::new(
        message,
        "only the first process sends this message".to_owned(),
    ))
}

fn context_held(
    record: &ProcessRecord,
    message: &'static str,
    context: WebGLContextId,
) -> Result<(), Refused> {
    if record.holds_context(context.0) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!(
            "it named the WebGL context {}, which the first process did not make for it",
            context.0
        ),
    ))
}

fn manager_held(
    record: &ProcessRecord,
    message: &'static str,
    manager: WebXRLayerManagerId,
) -> Result<(), Refused> {
    if record.holds_layer_manager(manager.get()) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!(
            "it named the WebXR layer manager {}, which the first process did not make for it",
            manager.get()
        ),
    ))
}

fn painter_held(
    record: &ProcessRecord,
    message: &'static str,
    painter: PainterId,
) -> Result<(), Refused> {
    if record.holds_painter(painter) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!("it named {painter}, a window that it holds no page of"),
    ))
}

/// The pixels of a drawing buffer of `width` by `height`, within what a process may ask for.
fn pixels_of(message: &'static str, width: u32, height: u32) -> Result<u64, Refused> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MOST_WEBGL_AREA {
        return Err(Refused::new(
            message,
            format!(
                "it named a drawing buffer of {width} by {height} pixels, and a context may hold \
                 at most {MOST_WEBGL_AREA} pixels"
            ),
        ));
    }
    Ok(pixels)
}

/// Whether the process may resize the context `id` to `pixels` without its contexts holding more
/// than they may, as the record has them.
fn resize_allowed(record: &ProcessRecord, id: WebGLContextId, pixels: u64) -> Result<(), Refused> {
    let before = record.context_pixels_of(id.0).unwrap_or(0);
    let others = record.context_pixels_held().saturating_sub(before);
    if others.saturating_add(pixels) > MOST_WEBGL_PIXELS {
        return Err(Refused::new(
            "ResizeContext",
            format!("its WebGL contexts would hold more than {MOST_WEBGL_PIXELS} pixels"),
        ));
    }
    Ok(())
}

/// What the rule would do with `message`, with nothing changed: [`rule`] is what passes it on.
pub fn check(record: &ProcessRecord, message: &WebGLMsg) -> Result<(), Refused> {
    match message {
        WebGLMsg::CreateContext(painter, _, size, _, _) => {
            painter_held(record, "CreateContext", *painter)?;
            let pixels = pixels_of("CreateContext", size.width, size.height)?;
            record.may_have_context(pixels).map_err(|reason| {
                Refused::new(
                    "CreateContext",
                    format!("it asked for a context, and {reason}"),
                )
            })
        },
        WebGLMsg::SetImageKey(context, key) => {
            context_held(record, "SetImageKey", *context)?;
            image_key_held(record, "SetImageKey", *key)
        },
        WebGLMsg::ResizeContext(context, size, ..) => {
            context_held(record, "ResizeContext", *context)?;
            let pixels = pixels_of("ResizeContext", size.width, size.height)?;
            resize_allowed(record, *context, pixels)
        },
        WebGLMsg::RemoveContext(context) => context_held(record, "RemoveContext", *context),
        WebGLMsg::WebGLCommand(context, command, _) => {
            context_held(record, "WebGLCommand", *context)?;
            check_command(command)
        },
        WebGLMsg::WebXRCommand(command) => check_webxr(record, command),
        WebGLMsg::SwapBuffers(contexts, ..) => {
            for context in contexts {
                context_held(record, "SwapBuffers", *context)?;
            }
            Ok(())
        },
        WebGLMsg::FinishedRenderingToContext(_) => first_process_only("FinishedRenderingToContext"),
        WebGLMsg::ClearPainterResources(..) => first_process_only("ClearPainterResources"),
        WebGLMsg::Exit => first_process_only("Exit"),
    }
}

/// The names of `PixelStorei` that the script sends to the thread: the pack state. The unpack names
/// are not the script's to send to the thread: it lays out what it uploads itself, and
/// `UNPACK_ROW_LENGTH`, `UNPACK_IMAGE_HEIGHT` and the skips make GL read more than the data of an
/// upload holds.
const PACK_ALIGNMENT: u32 = 0x0D05;
const PACK_ROW_LENGTH: u32 = 0x0D02;
const PACK_SKIP_ROWS: u32 = 0x0D03;
const PACK_SKIP_PIXELS: u32 = 0x0D04;

/// **Check 34, what a command does with the first process's memory.** A command for a context
/// that the process holds is passed on, except the three kinds that make GL in the first process
/// read memory that the process sizes (F34 covers the rest): `PixelStorei` for any name but the
/// four pack names, and an upload (`TexImage2D`, `TexImage3D`, `TexSubImage2D`) whose data is
/// shorter than what it names: GL reads as many bytes as the size, depth, format, type and
/// alignment call for, however long the data is.
///
/// A wildcard arm is right here: 227 commands, and what these do inside a context that the
/// process holds is for F34.
fn check_command(command: &WebGLCommand) -> Result<(), Refused> {
    match command {
        WebGLCommand::PixelStorei(name, _) => {
            if matches!(
                *name,
                PACK_ALIGNMENT | PACK_ROW_LENGTH | PACK_SKIP_ROWS | PACK_SKIP_PIXELS
            ) {
                return Ok(());
            }
            Err(Refused::new(
                "PixelStorei",
                format!(
                    "it set {name:#x}, and only the pack state is the script's to send (the \
                     unpack state makes GL read more than an upload holds)"
                ),
            ))
        },
        WebGLCommand::TexImage2D {
            format,
            size,
            effective_data_type,
            unpacking_alignment,
            pixel_format,
            data,
            ..
        } => upload_held(
            "TexImage2D",
            tex_upload_data_len(
                *format,
                *effective_data_type,
                size.width,
                size.height,
                1,
                *unpacking_alignment,
                *pixel_format,
            ),
            (size.width, size.height, 1),
            data.len(),
        ),
        WebGLCommand::TexSubImage2D {
            format,
            size,
            effective_data_type,
            unpacking_alignment,
            pixel_format,
            data,
            ..
        } => upload_held(
            "TexSubImage2D",
            tex_upload_data_len(
                *format,
                *effective_data_type,
                size.width,
                size.height,
                1,
                *unpacking_alignment,
                *pixel_format,
            ),
            (size.width, size.height, 1),
            data.len(),
        ),
        WebGLCommand::TexImage3D {
            format,
            size,
            depth,
            effective_data_type,
            unpacking_alignment,
            pixel_format,
            data,
            ..
        } => upload_held(
            "TexImage3D",
            tex_upload_data_len(
                *format,
                *effective_data_type,
                size.width,
                size.height,
                *depth,
                *unpacking_alignment,
                *pixel_format,
            ),
            (size.width, size.height, *depth),
            data.len(),
        ),
        _ => Ok(()),
    }
}

/// An upload of `(width, height, depth)` texels, for which GL reads `named` bytes (`None`: it would
/// not take the upload, because of its type, its alignment or its pixel format), is passed on only
/// if its `held` bytes of data are as many.
fn upload_held(
    message: &'static str,
    named: Option<u64>,
    (width, height, depth): (u32, u32, u32),
    held: usize,
) -> Result<(), Refused> {
    let Some(named) = named else {
        return Err(Refused::new(
            message,
            "it named an upload that GL would not take: a type, an alignment or a pixel format \
             that it has no conversion for"
                .to_owned(),
        ));
    };
    if named > held as u64 {
        return Err(Refused::new(
            message,
            format!(
                "its data holds {held} bytes, and an upload of {width} by {height} by {depth} \
                 texels of this format and type names {named}"
            ),
        ));
    }
    Ok(())
}

/// **Check 34, WebXR.** A layer manager and the contexts that its layers draw into must be the
/// process's.
fn check_webxr(record: &ProcessRecord, command: &WebXRCommand) -> Result<(), Refused> {
    match command {
        WebXRCommand::CreateLayerManager(_) => record.may_have_layer_manager().map_err(|reason| {
            Refused::new(
                "CreateLayerManager",
                format!("it asked for a layer manager, and {reason}"),
            )
        }),
        WebXRCommand::DestroyLayerManager(manager) => {
            manager_held(record, "DestroyLayerManager", *manager)
        },
        WebXRCommand::CreateLayer(manager, context, ..) => {
            manager_held(record, "CreateLayer", *manager)?;
            context_held(record, "CreateLayer", WebGLContextId::from(*context))
        },
        WebXRCommand::DestroyLayer(manager, context, _) => {
            manager_held(record, "DestroyLayer", *manager)?;
            context_held(record, "DestroyLayer", WebGLContextId::from(*context))
        },
        WebXRCommand::BeginFrame(manager, layers, _) => {
            manager_held(record, "BeginFrame", *manager)?;
            for (context, _) in layers {
                context_held(record, "BeginFrame", WebGLContextId::from(*context))?;
            }
            Ok(())
        },
        WebXRCommand::EndFrame(manager, layers, _) => {
            manager_held(record, "EndFrame", *manager)?;
            for (context, _) in layers {
                context_held(record, "EndFrame", WebGLContextId::from(*context))?;
            }
            Ok(())
        },
    }
}

/// What a refused message that waits for an answer is answered with, so that the page goes on
/// where it can. A command's own reply senders are the process's (F9): they are dropped with the
/// message.
fn answer_refusal(message: WebGLMsg) {
    match message {
        WebGLMsg::CreateContext(.., reply) => {
            let _ = reply.send(Err("refused by the broker".to_owned()));
        },
        WebGLMsg::ResizeContext(_, _, reply, size_returner) => {
            let _ = reply.send(Err("refused by the broker".to_owned()));
            let _ = size_returner.send(euclid::default::Size2D::new(0, 0));
        },
        WebGLMsg::WebXRCommand(WebXRCommand::CreateLayerManager(reply)) => {
            let _ = reply.send(Err(WebXRError::CommunicationError));
        },
        WebGLMsg::WebXRCommand(WebXRCommand::CreateLayer(.., reply)) => {
            let _ = reply.send(Err(WebXRError::CommunicationError));
        },
        WebGLMsg::WebXRCommand(WebXRCommand::BeginFrame(.., reply)) => {
            let _ = reply.send(Err(WebXRError::CommunicationError));
        },
        WebGLMsg::WebXRCommand(WebXRCommand::EndFrame(.., reply)) => {
            let _ = reply.send(Err(WebXRError::CommunicationError));
        },
        // Nothing waits for these, or what waits is the process's own sender in a command.
        WebGLMsg::SetImageKey(..) |
        WebGLMsg::RemoveContext(_) |
        WebGLMsg::WebGLCommand(..) |
        WebGLMsg::WebXRCommand(WebXRCommand::DestroyLayerManager(_)) |
        WebGLMsg::WebXRCommand(WebXRCommand::DestroyLayer(..)) |
        WebGLMsg::SwapBuffers(..) |
        WebGLMsg::FinishedRenderingToContext(_) |
        WebGLMsg::ClearPainterResources(..) |
        WebGLMsg::Exit => {},
    }
}

/// Make the answer to a request for a context go through the first process once more: the
/// context's number is then the process's, and the sender in the answer is the process's gate and
/// not the WebGL thread's own.
fn interpose_context(
    record: &Arc<ProcessRecord>,
    reply: GenericSender<Result<WebGLCreateContextResult, String>>,
) -> Result<GenericSender<Result<WebGLCreateContextResult, String>>, Refused> {
    interpose(record, "CreateContext", reply, move |record, answer| {
        let mut result = match answer {
            Ok(result) => result,
            error => return Some(error),
        };
        let id = result.sender.context_id();
        let pixels = u64::from(result.size.width) * u64::from(result.size.height);
        // A context that the process may not have (it is gone, or has more than it may by now) is
        // removed at once.
        match record.webgl_gate() {
            Some(gate) if record.grant_context(id.0, pixels) => {
                result.sender = WebGLMsgSender::new(id, WebGLChan(gate));
                Some(Ok(result))
            },
            _ => {
                let _ = result.sender.send_remove();
                Some(Err("refused by the broker".to_owned()))
            },
        }
    })
}

/// The same for a layer manager of WebXR.
fn interpose_layer_manager(
    record: &Arc<ProcessRecord>,
    reply: GenericSender<Result<WebXRLayerManagerId, WebXRError>>,
) -> Result<GenericSender<Result<WebXRLayerManagerId, WebXRError>>, Refused> {
    interpose(
        record,
        "CreateLayerManager",
        reply,
        move |record, answer| {
            match answer {
                Ok(manager) if !record.grant_layer_manager(manager.get()) => {
                    // The process is gone, or has more than it may by now. The manager is let go of
                    // when the WebGL thread ends (F34): it is not named here, and the first process
                    // does not hold the thread's sender in this closure.
                    Some(Err(WebXRError::CommunicationError))
                },
                answer => Some(answer),
            }
        },
    )
}

/// **Check 34, the rule of the gate**: the message goes on if [`check`] allows it; what is
/// answered by the WebGL thread (a context, a layer manager) is made the process's own. A refusal
/// is kept on the record and a message that waits for an answer gets one.
pub fn rule(record: &Arc<ProcessRecord>, message: WebGLMsg) -> Option<WebGLMsg> {
    // A swap of buffers names the contexts of a page; the contexts that it holds are swapped and
    // the others are refused. The page's script keeps the list, and a context that it removed
    // may still be on it for a moment.
    let message = match message {
        WebGLMsg::SwapBuffers(contexts, epoch, time) => {
            let (held, refused): (Vec<_>, Vec<_>) = contexts
                .into_iter()
                .partition(|context| record.holds_context(context.0));
            for context in refused {
                let refused = context_held(record, "SwapBuffers", context)
                    .expect_err("a context that is not held is refused");
                record.refuse(CHANNEL, refused.message, refused.reason);
            }
            return Some(WebGLMsg::SwapBuffers(held, epoch, time));
        },
        message => message,
    };
    match check(record, &message) {
        Ok(()) => {},
        Err(refused) => {
            record.refuse(CHANNEL, refused.message, refused.reason);
            answer_refusal(message);
            return None;
        },
    }
    let passed = match message {
        WebGLMsg::CreateContext(painter, version, size, attributes, reply) => {
            // The page's `recv().unwrap()` must be answered, with an error.
            let spare = reply.clone();
            match interpose_context(record, reply) {
                Ok(reply) => WebGLMsg::CreateContext(painter, version, size, attributes, reply),
                Err(refused) => {
                    record.refuse(CHANNEL, refused.message, refused.reason);
                    let _ = spare.send(Err("refused by the broker".to_owned()));
                    return None;
                },
            }
        },
        WebGLMsg::SetImageKey(context, key) => {
            match record.give_key_to_context(context.0, key) {
                ForCanvas::Free => WebGLMsg::SetImageKey(context, key),
                // The process has ended, or its window is gone (check 33).
                ForCanvas::Late => return None,
                // Another of the process's gates has used it up since the check.
                ForCanvas::No => {
                    let refused = image_key_refused("SetImageKey", key);
                    record.refuse(CHANNEL, refused.message, refused.reason);
                    return None;
                },
            }
        },
        WebGLMsg::ResizeContext(context, size, reply, size_returner) => {
            let pixels = u64::from(size.width) * u64::from(size.height);
            let _ = record.resize_context(context.0, pixels);
            WebGLMsg::ResizeContext(context, size, reply, size_returner)
        },
        WebGLMsg::RemoveContext(context) => {
            record.release_context(context.0);
            WebGLMsg::RemoveContext(context)
        },
        WebGLMsg::WebXRCommand(WebXRCommand::CreateLayerManager(reply)) => {
            let spare = reply.clone();
            match interpose_layer_manager(record, reply) {
                Ok(reply) => WebGLMsg::WebXRCommand(WebXRCommand::CreateLayerManager(reply)),
                Err(refused) => {
                    record.refuse(CHANNEL, refused.message, refused.reason);
                    let _ = spare.send(Err(WebXRError::CommunicationError));
                    return None;
                },
            }
        },
        WebGLMsg::WebXRCommand(WebXRCommand::DestroyLayerManager(manager)) => {
            record.release_layer_manager(manager.get());
            WebGLMsg::WebXRCommand(WebXRCommand::DestroyLayerManager(manager))
        },
        message => message,
    };
    Some(passed)
}

/// The process's own channel to the WebGL thread. The gate is kept on the record, so that the
/// answer to a request for a context can hold it. When the process is gone, the contexts that it
/// still held are removed (the thread would keep them until it ends).
pub fn admit(record: &Arc<ProcessRecord>, target: &WebGLPipeline) -> WebGLPipeline {
    let gate = gate_direct_inner(
        record,
        CHANNEL,
        target.0.0.clone(),
        rule,
        |record, target| {
            for id in record.take_contexts() {
                let _ = target.send(WebGLMsg::RemoveContext(WebGLContextId(id)));
            }
            for manager in record.take_layer_managers() {
                if let Some(manager) = WebXRLayerManagerId::maybe_new(manager) {
                    let _ = target.send(WebGLMsg::WebXRCommand(WebXRCommand::DestroyLayerManager(
                        manager,
                    )));
                }
            }
        },
        || {},
        None,
        Some(Box::new(|record, message| check(record, message).is_ok())),
    );
    record.set_webgl_gate(gate.clone());
    WebGLPipeline(WebGLChan(gate))
}
