// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a content process may say to the thread of the GL video players (check 35, F6 of
//! `docs/design/process-broker.md`).
//!
//! With GL-accelerated video (`media_glvideo_enabled`, off by default, and a window that gives the
//! engine its GL context) a page's `<video>` registers a player with a thread of the first process,
//! which gives it a number and forwards `Lock` and `Unlock` messages from WebRender to the page
//! that owns the number. The sender was one for every process. A content process that had been
//! taken over could:
//!
//! * **end the thread for every page** with `Exit`;
//! * **unregister another page's player** by its number, which also takes that number out of
//!   the table of WebRender's external images, whichever kind of image it is of (`remove` of an
//!   unknown number, or of a WebGL context's);
//! * **send `Lock` and `Unlock`**, which are WebRender's (the first process's), to another page's
//!   player;
//! * **start as many players as it liked**, each a number of the table.
//!
//! Now the process's sender is a gate of its own, and a player is the process's only if the
//! thread made it in answer to the process's own `RegisterPlayer` ([`interpose_player`]).
//! Every rule has no wildcard arm.

use std::sync::Arc;
use std::thread;

use media::{GLPlayerMsg, GLPlayerMsgForward, WindowGLContext};
use servo_base::generic_channel::{GenericCallback, GenericSender};

use crate::Refused;
use crate::budget::DESCRIPTORS_OF_A_CHANNEL;
use crate::gate::gate_direct_inner;
use crate::record::ProcessRecord;

pub const CHANNEL: &str = "glplayer";

/// **Check 35, what is not a content process's to send.** `Lock` and `Unlock` are what WebRender's
/// handler of external images sends when it draws a frame, and `Exit` ends the thread.
fn first_process_only(message: &'static str) -> Result<(), Refused> {
    Err(Refused::new(
        message,
        "only the first process sends this message".to_owned(),
    ))
}

/// What the rule would do with `message`, with nothing changed: [`rule`] is what passes it on.
pub fn check(record: &ProcessRecord, message: &GLPlayerMsg) -> Result<(), Refused> {
    match message {
        GLPlayerMsg::RegisterPlayer(_) => record.may_have_player().map_err(|reason| {
            Refused::new(
                "RegisterPlayer",
                format!("it asked for a player, and {reason}"),
            )
        }),
        GLPlayerMsg::UnregisterPlayer(id) => {
            if record.holds_player(*id) {
                return Ok(());
            }
            Err(Refused::new(
                "UnregisterPlayer",
                format!("it named the player {id}, which the first process did not make for it"),
            ))
        },
        GLPlayerMsg::Lock(..) => first_process_only("Lock"),
        GLPlayerMsg::Unlock(_) => first_process_only("Unlock"),
        GLPlayerMsg::Exit => first_process_only("Exit"),
    }
}

/// Make the thread's answers to a player go through the first process once more: the number that
/// it makes is then the process's, and what it sends to the player is forwarded.
///
/// **Each of these is a thread of the first process**, which lives as long as the player does
/// (the GL player thread keeps the sender of the callback until the player is unregistered): a
/// process may have [`crate::gpu::MOST_PLAYERS`] of them. It ends when the thread lets go of the
/// player, which it does at an `UnregisterPlayer`, and the gate sends one for each player that
/// the process still held when it ends.
fn interpose_player(
    record: &Arc<ProcessRecord>,
    target: &GenericSender<GLPlayerMsg>,
    callback: GenericCallback<GLPlayerMsgForward>,
) -> Result<GenericCallback<GLPlayerMsgForward>, Refused> {
    let descriptors = record
        .answers()
        .hold_descriptors(DESCRIPTORS_OF_A_CHANNEL)
        .map_err(|reason| Refused::new("RegisterPlayer", reason))?;
    record.begin_player().map_err(|reason| {
        Refused::new(
            "RegisterPlayer",
            format!("it asked for a player, and {reason}"),
        )
    })?;
    let (ours, receiver) = GenericCallback::new_blocking().map_err(|error| {
        record.forget_player_request();
        Refused::new(
            "RegisterPlayer",
            format!("the first process could not make a channel for it: {error:?}"),
        )
    })?;
    let thread_record = Arc::clone(record);
    let target = target.clone();
    let spawned = thread::Builder::new()
        .name("Gate:player".to_owned())
        .spawn(move || {
            let record = thread_record;
            let _descriptors = descriptors;
            let mut numbered = false;
            while let Ok(message) = receiver.recv() {
                if let GLPlayerMsgForward::PlayerId(id) = &message &&
                    !numbered
                {
                    numbered = true;
                    // The process is gone: the player is let go of at once.
                    if !record.grant_player(*id) {
                        let _ = target.send(GLPlayerMsg::UnregisterPlayer(*id));
                        break;
                    }
                }
                if callback.send(message).is_err() {
                    // The process is gone. The thread keeps the player until it is unregistered,
                    // which the gate does when it ends.
                    break;
                }
            }
            if !numbered {
                record.forget_player_request();
            }
        });
    match spawned {
        Ok(_) => Ok(ours),
        Err(error) => {
            record.forget_player_request();
            Err(Refused::new(
                "RegisterPlayer",
                format!("the first process could not start a thread for it: {error}"),
            ))
        },
    }
}

/// **Check 35, the rule of the gate**: the message goes on if [`check`] allows it. A refusal is
/// kept on the record. A `RegisterPlayer` that is refused is dropped with its callback, so that
/// the page's player sees the channel close and has no player id.
pub fn rule(
    record: &Arc<ProcessRecord>,
    target: &GenericSender<GLPlayerMsg>,
    message: GLPlayerMsg,
) -> Option<GLPlayerMsg> {
    let refused = match check(record, &message) {
        Ok(()) => match message {
            GLPlayerMsg::RegisterPlayer(callback) => {
                match interpose_player(record, target, callback) {
                    Ok(callback) => return Some(GLPlayerMsg::RegisterPlayer(callback)),
                    Err(refused) => refused,
                }
            },
            GLPlayerMsg::UnregisterPlayer(id) => {
                record.release_player(id);
                return Some(GLPlayerMsg::UnregisterPlayer(id));
            },
            // `check` refuses these three, so they do not get here; if one did, it is not passed on.
            GLPlayerMsg::Lock(..) | GLPlayerMsg::Unlock(_) | GLPlayerMsg::Exit => Refused::new(
                "Lock, Unlock or Exit",
                "only the first process sends it".to_owned(),
            ),
        },
        Err(refused) => refused,
    };
    record.refuse(CHANNEL, refused.message, refused.reason);
    None
}

/// The process's own channel to the GL player thread: the one that `context` holds, if there is
/// one (there is none unless GL video is on). When the process is gone, the players that it still
/// held are unregistered.
pub fn admit(record: &Arc<ProcessRecord>, context: &WindowGLContext) -> WindowGLContext {
    let mut context = context.clone();
    if let Some(target) = context.glplayer_thread_sender.take() {
        let for_rule = target.clone();
        context.glplayer_thread_sender = Some(
            gate_direct_inner(
                record,
                CHANNEL,
                target,
                move |record, message| rule(record, &for_rule, message),
                |record, target| {
                    for id in record.take_players() {
                        let _ = target.send(GLPlayerMsg::UnregisterPlayer(id));
                    }
                },
                || {},
                None,
                Some(Box::new(|record, message| check(record, message).is_ok())),
            )
            .expect("the content process's own gate"),
        );
    }
    context
}
